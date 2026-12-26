// The whole pipeline on replayed files: two sources in, separate phrases out, and nothing but text.
mod common;

use common::*;
use std::path::Path;
use tt_capture_proto::{Message, Source};

fn tone(bursts: &'static [(f32, f32)], freq: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        let on = bursts.iter().any(|(a, b)| t >= *a && t < *b);
        if on {
            (t * freq * std::f32::consts::TAU).sin() * 0.4
        } else {
            0.0
        }
    }
}

/// Two short phrases on each source, further apart than the default pause, at different rates and layouts.
fn two_sources(dir: &TempDir) -> String {
    let (mic, system) = (dir.path("mic.wav"), dir.path("system.wav"));
    write_wav(&mic, 16_000, 1, 9.0, tone(&[(0.5, 2.0), (4.5, 6.0)], 220.0));
    write_wav(&system, 48_000, 2, 9.0, tone(&[(1.0, 2.5), (5.0, 6.5)], 330.0));
    format!("mic={},system={}", mic.display(), system.display())
}

fn files_under(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        if entry.path().is_dir() {
            files_under(&entry.path(), out);
        } else {
            out.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
}

#[test]
fn segments_keep_their_source() {
    let dir = TempDir::new("sources");
    let inputs = two_sources(&dir);
    let before = now_ms();
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--input-wav", &inputs]);
    let messages = run.collect_to_exit();
    let mut per_source = [0, 0];
    let mut activity = 0;
    for m in &messages {
        match m {
            Message::Segment { source, started_at_ms, ended_at_ms, text, lang, .. } => {
                per_source[usize::from(*source == Source::System)] += 1;
                assert!(*started_at_ms >= before && ended_at_ms > started_at_ms, "{m:?}");
                // Each source's two short phrases arrive as one, spanning both.
                assert!((5000..6500).contains(&(*ended_at_ms - *started_at_ms)), "{m:?}");
                assert!(text.starts_with("[speech "), "{text}");
                assert_eq!(lang, "und");
            }
            Message::Activity { .. } => activity += 1,
            _ => {}
        }
    }
    assert_eq!(per_source, [1, 1], "{messages:?}");
    assert!(activity >= 1);
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// AC4. Run with `--release` too: there the dump flag does not exist at all.
#[test]
fn release_pipeline_writes_no_audio_file() {
    let dir = TempDir::new("noaudio");
    let inputs = two_sources(&dir);
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--input-wav", &inputs]);
    let messages = run.collect_to_exit();
    assert_eq!(messages.iter().filter(|m| matches!(m, Message::Segment { .. })).count(), 2);
    let mut written = Vec::new();
    files_under(&dir.path("cwd"), &mut written);
    assert!(written.is_empty(), "the sidecar wrote {written:?}");

    let dump = dir.path("dump").display().to_string();
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--input-wav", &inputs, "--dump-dir", &dump]);
    let messages = run.collect_to_exit();
    if cfg!(debug_assertions) {
        let mut dumped = Vec::new();
        files_under(&dir.path("dump"), &mut dumped);
        assert_eq!(dumped.len(), 2, "one file per stream: {dumped:?}");
    } else {
        assert!(matches!(&messages[..], [Message::Error { fatal: true, message, .. }] if message.contains("--dump-dir")), "{messages:?}");
        assert!(!dir.path("dump").exists());
    }
}

/// AC18, with the real voice detector: neither silence nor noise is speech.
#[test]
fn silence_and_noise_emit_no_activity() {
    let dir = TempDir::new("noise");
    let (mic, system) = (dir.path("mic.wav"), dir.path("system.wav"));
    write_wav(&mic, 16_000, 1, 5.0, |_| 0.0);
    // White noise at a level a fan or an open window reaches (deterministic).
    let seed = std::cell::Cell::new(0x2545_f491u32);
    write_wav(&system, 16_000, 1, 5.0, |_| {
        let mut x = seed.get();
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        seed.set(x);
        (x as f32 / u32::MAX as f32 - 0.5) * 0.1
    });
    let inputs = format!("mic={},system={}", mic.display(), system.display());
    let model = dir.path("silero.onnx").display().to_string();
    let mut run = Run::start(&dir, &["--engine", "null", "--vad-model", &model, "--input-wav", &inputs]);
    let messages = run.collect_to_exit();
    assert!(messages.iter().any(|m| matches!(m, Message::Ready { .. })), "{messages:?}");
    assert!(
        !messages.iter().any(|m| matches!(m, Message::Activity { .. } | Message::Segment { .. } | Message::Error { .. })),
        "{messages:?}"
    );
}

/// With `--audio-dir`, each phrase is kept under the start time of its segment.
#[test]
fn saved_audio_matches_its_segments() {
    let dir = TempDir::new("audio");
    let inputs = two_sources(&dir);
    let audio = dir.path("audio").display().to_string();
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--input-wav", &inputs, "--audio-dir", &audio]);
    let messages = run.collect_to_exit();
    let mut expected: Vec<String> = messages
        .iter()
        .filter_map(|m| match m {
            Message::Segment { source, started_at_ms, .. } => Some(format!("{started_at_ms}-{}.wav", source.as_str())),
            _ => None,
        })
        .collect();
    let mut written = Vec::new();
    files_under(&dir.path("audio"), &mut written);
    expected.sort();
    written.sort();
    assert_eq!(written.len(), 2);
    assert_eq!(written, expected);
}
