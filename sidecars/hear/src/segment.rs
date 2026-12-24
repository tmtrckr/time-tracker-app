//! Phrase segments from VAD probabilities . A segment closes after `pause_ms` of silence or when it
//! reaches `max_ms`; a forced cut falls in the quietest 20 ms window of the last second so it lands between words, not in
//! one; under `min_speech_ms` of voiced audio is dropped. The VAD probability is an input, so none of this needs a model.
use std::collections::VecDeque;

const RATE: usize = 16_000;
/// The Silero v4 window at 16 kHz (30 ms).
pub const FRAME: usize = 480;
const PRE_ROLL_FRAMES: usize = 4; // audio kept from before the VAD noticed the speech: onsets are not clipped
const TAIL_FRAMES: usize = 3; // silence kept after the last voiced frame
const SPEECH_ON: f32 = 0.5;
const SPEECH_OFF: f32 = 0.35; // hysteresis: once speaking, a dip under 0.5 does not count as silence
const CUT_WINDOW: usize = RATE / 50; // 20 ms
const CUT_STRIDE: usize = RATE / 200; // 5 ms
const CUT_SEARCH: usize = RATE; // the last second
const SOFT_START_MS: usize = 4000; // a segment this long starts to settle for shorter pauses
const SOFT_PAUSE_MS: usize = 250; // the shortest pause that ends a long segment

#[derive(Debug, Clone, Copy)]
pub struct SegmenterConfig {
    pub pause_ms: usize,
    pub max_ms: usize,
    pub min_speech_ms: usize,
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub samples: Vec<f32>,
    /// Sample index of the first sample, counted from the first one the segmenter was given.
    pub start_sample: u64,
    pub end_sample: u64,
    /// Cut at the maximum length rather than at a pause.
    pub forced: bool,
}

struct Open {
    start: u64,
    samples: Vec<f32>,
    /// One flag per frame appended to `samples` (the pre-roll counts as unvoiced).
    voiced: Vec<bool>,
    silence_frames: usize,
    /// Index in `samples` just after the last voiced frame.
    last_voiced_end: usize,
}

pub struct Segmenter {
    cfg: SegmenterConfig,
    pos: u64,
    pre_roll: VecDeque<Vec<f32>>,
    open: Option<Open>,
    speaking: bool,
}

impl Segmenter {
    pub fn new(cfg: SegmenterConfig) -> Self {
        Segmenter { cfg, pos: 0, pre_roll: VecDeque::new(), open: None, speaking: false }
    }

    /// One `FRAME` of audio and the VAD's speech probability for it. Returns the segments that closed (usually none).
    pub fn push(&mut self, frame: &[f32], probability: f32) -> Vec<Segment> {
        debug_assert_eq!(frame.len(), FRAME);
        let voiced = probability >= if self.speaking { SPEECH_OFF } else { SPEECH_ON };
        self.speaking = voiced;
        let frame_start = self.pos;
        self.pos += FRAME as u64;
        match &mut self.open {
            None => {
                if voiced {
                    let rolled = self.pre_roll.len();
                    let mut samples: Vec<f32> = self.pre_roll.drain(..).flatten().collect();
                    samples.extend_from_slice(frame);
                    let mut flags = vec![false; rolled];
                    flags.push(true);
                    let last = samples.len();
                    self.open = Some(Open { start: frame_start - (rolled * FRAME) as u64, samples, voiced: flags, silence_frames: 0, last_voiced_end: last });
                } else {
                    self.pre_roll.push_back(frame.to_vec());
                    if self.pre_roll.len() > PRE_ROLL_FRAMES {
                        self.pre_roll.pop_front();
                    }
                }
                return Vec::new();
            }
            Some(o) => {
                o.samples.extend_from_slice(frame);
                o.voiced.push(voiced);
                if voiced {
                    o.silence_frames = 0;
                    o.last_voiced_end = o.samples.len();
                } else {
                    o.silence_frames += 1;
                }
            }
        }
        let mut closed = Vec::new();
        if let Some(o) = &self.open {
            if o.silence_frames * FRAME >= self.pause_for(o.last_voiced_end) * RATE / 1000 {
                closed.extend(self.finish(false));
                return closed;
            }
            if o.samples.len() >= self.cfg.max_ms * RATE / 1000 {
                closed.extend(self.cut());
            }
        }
        closed
    }

    /// The pause (ms) that ends a segment holding `speech_samples` of speech so far. Real talk pauses mid-sentence, so a short
    /// segment waits the full `pause_ms`; but fluent speech has no such pause, and a segment that grows long would be cut at
    /// `max_ms` in the middle of a word or phrase. So from `SOFT_START_MS` on the pause that counts shrinks, down to
    /// `SOFT_PAUSE_MS`, and a long segment ends at the first small gap between phrases instead.
    fn pause_for(&self, speech_samples: usize) -> usize {
        let (pause, max) = (self.cfg.pause_ms, self.cfg.max_ms);
        if pause <= SOFT_PAUSE_MS || max <= SOFT_START_MS {
            return pause;
        }
        let span = ((max - SOFT_START_MS) / 2).max(1);
        let into = (speech_samples * 1000 / RATE).saturating_sub(SOFT_START_MS).min(span);
        pause - (pause - SOFT_PAUSE_MS) * into / span
    }

    /// Whether the last frame was voiced (with the hysteresis above).
    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    /// Audio given to the segmenter so far, in milliseconds: where a new segment's sample index counts from.
    pub fn position_ms(&self) -> u64 {
        self.pos * 1000 / RATE as u64
    }

    /// The open segment at the end of the audio, if it holds enough speech.
    pub fn flush(&mut self) -> Option<Segment> {
        self.pre_roll.clear();
        self.speaking = false;
        self.finish(false)
    }

    // Closes the open segment at its last voiced frame plus a short tail.
    fn finish(&mut self, forced: bool) -> Option<Segment> {
        let o = self.open.take()?;
        self.pre_roll.clear();
        let voiced_ms = o.voiced.iter().filter(|v| **v).count() * FRAME * 1000 / RATE;
        if voiced_ms < self.cfg.min_speech_ms {
            return None;
        }
        let end = (o.last_voiced_end + TAIL_FRAMES * FRAME).min(o.samples.len());
        Some(Segment { samples: o.samples[..end].to_vec(), start_sample: o.start, end_sample: o.start + end as u64, forced })
    }

    // The segment reached its maximum: cut where the last second is quietest and carry the rest into the next segment.
    fn cut(&mut self) -> Option<Segment> {
        let o = self.open.as_mut()?;
        let len = o.samples.len();
        let from = len.saturating_sub(CUT_SEARCH);
        let mut best = (f32::MAX, len);
        let mut at = from;
        while at + CUT_WINDOW <= len {
            let energy: f32 = o.samples[at..at + CUT_WINDOW].iter().map(|x| x * x).sum();
            if energy <= best.0 {
                best = (energy, at + CUT_WINDOW / 2);
            }
            at += CUT_STRIDE;
        }
        let cut = best.1.clamp(1, len);
        let head = Segment { samples: o.samples[..cut].to_vec(), start_sample: o.start, end_sample: o.start + cut as u64, forced: true };
        let head_voiced = o.voiced.iter().take(cut.div_ceil(FRAME)).filter(|v| **v).count() * FRAME * 1000 / RATE;
        // The remainder starts a new segment right where this one ends.
        o.samples.drain(..cut);
        let dropped_frames = cut / FRAME;
        o.voiced.drain(..dropped_frames.min(o.voiced.len()));
        o.start += cut as u64;
        o.last_voiced_end = o.last_voiced_end.saturating_sub(cut);
        if head_voiced < self.cfg.min_speech_ms {
            return None;
        }
        Some(head)
    }
}
