// AC5: phrase segments. A segment closes after a pause or at the maximum length, a forced cut falls in the quietest 20 ms
// window of the last second, and under 0.4 s of speech is dropped. The VAD probability is fed directly: no model needed.
use tt_hear::segment::{Segment, Segmenter, SegmenterConfig, FRAME};

const RATE: usize = 16_000;
const SPEECH: f32 = 0.9;
const QUIET: f32 = 0.05;

fn cfg() -> SegmenterConfig {
    SegmenterConfig { pause_ms: 600, max_ms: 8000, min_speech_ms: 400 }
}

fn tone(n: usize, amp: f32, offset: usize) -> Vec<f32> {
    (0..n).map(|i| ((offset + i) as f32 * 220.0 * std::f32::consts::TAU / RATE as f32).sin() * amp).collect()
}

/// Feeds `audio` frame by frame with a VAD probability chosen per frame; returns segments and the sample at which each closed.
fn feed(s: &mut Segmenter, audio: &[f32], prob: impl Fn(usize) -> f32, start: usize) -> Vec<(Segment, usize)> {
    let mut out = Vec::new();
    for (k, frame) in audio.chunks_exact(FRAME).enumerate() {
        let at = start + (k + 1) * FRAME;
        for seg in s.push(frame, prob(start + k * FRAME)) {
            out.push((seg, at));
        }
    }
    out
}

#[test]
fn frame_is_silero_window_at_16k() {
    assert_eq!(FRAME, 480);
}

#[test]
fn pause_closes_segment() {
    let mut s = Segmenter::new(cfg());
    let speech = 2 * RATE;
    let mut audio = tone(speech, 0.3, 0);
    audio.extend(vec![0.0; RATE]); // 1 s of silence
    let segs = feed(&mut s, &audio, |i| if i < speech { SPEECH } else { QUIET }, 0);
    assert_eq!(segs.len(), 1);
    let (seg, closed_at) = &segs[0];
    assert!(!seg.forced);
    assert!(*closed_at >= speech + RATE * 600 / 1000, "closed only after 0.6 s of silence (at {closed_at})");
    assert!(*closed_at <= speech + RATE * 600 / 1000 + 2 * FRAME, "and promptly");
    let len = seg.end_sample - seg.start_sample;
    assert!(len as usize >= speech - FRAME && len as usize <= speech + RATE * 600 / 1000, "length {len}");
    assert_eq!(seg.samples.len() as u64, len);
}

#[test]
fn max_length_cuts_at_quietest_frame_of_last_second() {
    let mut s = Segmenter::new(cfg());
    let total = 10 * RATE;
    let dip = RATE * 7500 / 1000; // a 20 ms near-silence at 7.5 s, inside the last second before 8 s
    let mut audio = tone(total, 0.3, 0);
    for x in &mut audio[dip..dip + RATE / 50] {
        *x *= 0.003;
    }
    let segs = feed(&mut s, &audio, |_| SPEECH, 0);
    let (first, _) = &segs[0];
    assert!(first.forced, "a forced cut");
    let cut = first.end_sample as usize;
    assert!(cut >= dip.saturating_sub(RATE / 50) && cut <= dip + 2 * RATE / 50, "cut at {cut}, dip at {dip}");
    assert!(cut <= 8 * RATE, "never longer than 8 s");
    let rest = s.flush().expect("the remainder is the next segment");
    assert_eq!(rest.start_sample as usize, cut, "nothing lost between the two");
}

#[test]
fn short_speech_is_dropped() {
    let mut s = Segmenter::new(cfg());
    let speech = RATE * 300 / 1000;
    let mut audio = tone(speech, 0.3, 0);
    audio.extend(vec![0.0; RATE]);
    let segs = feed(&mut s, &audio, |i| if i < speech { SPEECH } else { QUIET }, 0);
    assert!(segs.is_empty(), "0.3 s of speech is under the 0.4 s minimum");
    assert!(s.flush().is_none());
}

#[test]
fn pause_is_configurable() {
    let mut s = Segmenter::new(SegmenterConfig { pause_ms: 300, ..cfg() });
    let speech = RATE;
    let mut audio = tone(speech, 0.3, 0);
    audio.extend(vec![0.0; RATE / 2]);
    let segs = feed(&mut s, &audio, |i| if i < speech { SPEECH } else { QUIET }, 0);
    assert_eq!(segs.len(), 1);
    assert!(segs[0].1 < speech + RATE * 600 / 1000, "closed before 0.6 s with a 0.3 s pause");
}

// Real talk: pauses inside a sentence are common, fluent runs have none. The pause that ends a segment is the full
// `pause_ms` for a short one and settles towards 250 ms as it grows long, so the 12 s cut falls between phrases, not in them.
fn talk() -> SegmenterConfig {
    SegmenterConfig { pause_ms: 800, max_ms: 12_000, min_speech_ms: 400 }
}

#[test]
fn pause_inside_a_short_phrase_does_not_split_it() {
    let mut s = Segmenter::new(talk());
    let (a, gap) = (2 * RATE, RATE * 500 / 1000);
    let mut audio = tone(a, 0.3, 0);
    audio.extend(vec![0.0; gap]); // a 0.5 s hesitation
    audio.extend(tone(a, 0.3, 0));
    audio.extend(vec![0.0; RATE]);
    let segs = feed(&mut s, &audio, |i| if i < a || (i >= a + gap && i < 2 * a + gap) { SPEECH } else { QUIET }, 0);
    assert_eq!(segs.len(), 1, "one phrase, not two halves");
    assert!(!segs[0].0.forced);
    assert!(segs[0].0.samples.len() >= 2 * a + gap, "both halves and the pause between them");
}

#[test]
fn long_segment_ends_at_a_short_pause_instead_of_a_forced_cut() {
    let mut s = Segmenter::new(talk());
    let speech = 8 * RATE;
    let mut audio = tone(speech, 0.3, 0);
    audio.extend(vec![0.0; RATE * 300 / 1000]); // a 0.3 s breath between two phrases
    audio.extend(tone(RATE, 0.3, 0));
    let segs = feed(&mut s, &audio, |i| if i < speech || i >= speech + RATE * 300 / 1000 { SPEECH } else { QUIET }, 0);
    assert_eq!(segs.len(), 1, "closed at the breath");
    assert!(!segs[0].0.forced);
    assert!((segs[0].0.end_sample as usize) <= speech + RATE * 300 / 1000);
}
