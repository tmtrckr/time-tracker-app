// AC3: every source becomes 16 kHz mono before VAD, duration kept within ±1 % .
use tt_hear::resample::Normalizer;

fn run(rate: u32, channels: usize, seconds: f64, value: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let frames = (rate as f64 * seconds) as usize;
    let mut input = Vec::with_capacity(frames * channels);
    for f in 0..frames {
        for c in 0..channels {
            input.push(value(f, c));
        }
    }
    let mut n = Normalizer::new(rate, channels).expect("supported format");
    let mut out = Vec::new();
    // Device callbacks deliver odd-sized chunks; the normaliser must not care.
    for chunk in input.chunks(441 * channels) {
        out.extend(n.process(chunk));
    }
    out.extend(n.flush());
    out
}

fn within_one_percent(got: usize, seconds: f64) {
    let want = 16_000.0 * seconds;
    assert!((got as f64 - want).abs() <= want * 0.01, "{got} samples for {seconds} s, want {want} ±1 %");
}

#[test]
fn stereo_48k_becomes_mono_16k_with_duration_kept() {
    let out = run(48_000, 2, 3.0, |_, _| 0.5);
    within_one_percent(out.len(), 3.0);
    let mid = &out[out.len() / 4..out.len() * 3 / 4];
    assert!(mid.iter().all(|x| (x - 0.5).abs() < 0.05), "both channels 0.5 downmix to 0.5");
}

#[test]
fn opposite_channels_downmix_to_silence() {
    let out = run(48_000, 2, 1.0, |_, c| if c == 0 { 0.4 } else { -0.4 });
    let mid = &out[out.len() / 4..out.len() * 3 / 4];
    assert!(mid.iter().all(|x| x.abs() < 0.05), "mono is the average, not the sum or one channel");
}

#[test]
fn mono_44k1_becomes_16k_with_duration_kept() {
    let out = run(44_100, 1, 2.5, |f, _| (f as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin() * 0.3);
    within_one_percent(out.len(), 2.5);
}

#[test]
fn already_16k_mono_passes_through() {
    let out = run(16_000, 1, 1.0, |f, _| (f % 100) as f32 / 100.0);
    within_one_percent(out.len(), 1.0);
}
