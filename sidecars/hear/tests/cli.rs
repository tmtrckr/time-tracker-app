// The built binary, with no device and no model: `--engine null` (text "[speech N ms]"), `--vad energy` (a level
// threshold: Silero is not trained on test tones) and `--input-wav` replaying WAV files instead of the devices.
mod common;

use common::*;
use std::io::Write;
use std::process::{Command, Stdio};
use tt_capture_proto::{Message, State};

fn listening(m: &Message) -> bool {
    matches!(m, Message::Status { state: State::Listening, .. })
}

/// Two minutes of silence played at real speed: the sidecar does not run out of input during a test.
fn endless(dir: &TempDir) -> Run {
    let mic = dir.path("mic.wav");
    write_wav(&mic, 16_000, 1, 120.0, |_| 0.0);
    let inputs = format!("mic={}", mic.display());
    Run::start(dir, &["--engine", "null", "--vad", "energy", "--realtime", "--input-wav", &inputs])
}

#[test]
fn stop_line_exits_within_2s() {
    let dir = TempDir::new("stop");
    let mut run = endless(&dir);
    run.collect_until(|m| m.iter().any(listening));
    run.child.stdin.as_mut().unwrap().write_all(tt_capture_proto::STOP_LINE.as_bytes()).unwrap();
    assert!(run.exits_within(2000), "still running 2 s after stop");
}

/// A stop in the middle of a phrase: what was heard is transcribed before the process leaves.
#[test]
fn stop_line_transcribes_what_was_heard() {
    let dir = TempDir::new("drain");
    let mic = dir.path("mic.wav");
    write_wav(&mic, 16_000, 1, 120.0, |t| (t * 220.0 * std::f32::consts::TAU).sin() * 0.4);
    let inputs = format!("mic={}", mic.display());
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--realtime", "--input-wav", &inputs]);
    // The second report is a second into the phrase: long enough not to be dropped as noise.
    run.collect_until(|m| m.iter().filter(|m| matches!(m, Message::Activity { .. })).count() == 2);
    run.child.stdin.as_mut().unwrap().write_all(tt_capture_proto::STOP_LINE.as_bytes()).unwrap();
    let after = run.collect_to_exit();
    assert!(after.iter().any(|m| matches!(m, Message::Segment { .. })), "{after:?}");
}

#[test]
fn exits_on_stdin_eof_and_parent_exit() {
    let dir = TempDir::new("eof");
    let mut run = endless(&dir);
    run.collect_until(|m| m.iter().any(listening));
    drop(run.child.stdin.take());
    assert!(run.exits_within(2000), "still running 2 s after stdin closed: an orphan");

    // A parent that is already gone; stdin stays open.
    let mut parent = Command::new(BIN).arg("--help").stdout(Stdio::null()).spawn().unwrap();
    parent.wait().unwrap();
    let mic = dir.path("mic.wav");
    let inputs = format!("mic={}", mic.display());
    let pid = parent.id().to_string();
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--realtime", "--input-wav", &inputs, "--parent-pid", &pid]);
    assert!(run.exits_within(5000), "still running although its parent is gone");
}

#[test]
fn output_is_ordered_and_ends_when_the_input_does() {
    let dir = TempDir::new("order");
    let mic = dir.path("mic.wav");
    write_wav(&mic, 16_000, 1, 2.0, |_| 0.0);
    let inputs = format!("mic={}", mic.display());
    let mut run = Run::start(&dir, &["--engine", "null", "--vad", "energy", "--model-id", "nil", "--input-wav", &inputs]);
    let messages = run.collect_to_exit();
    assert!(matches!(messages[0], Message::Status { state: State::Starting, .. }), "{messages:?}");
    assert!(matches!(messages[1], Message::Status { state: State::LoadingModel, .. }), "{messages:?}");
    assert_eq!(messages[2], Message::Ready { engine: "null".into(), model_id: "nil".into() });
    assert!(listening(&messages[3]), "{messages:?}");
}

#[test]
fn missing_model_is_fatal_and_names_the_file() {
    let dir = TempDir::new("nomodel");
    let model_dir = dir.path("empty");
    std::fs::create_dir_all(&model_dir).unwrap();
    let model_dir = model_dir.display().to_string();
    let mut run = Run::start(&dir, &["--engine", "moonshine", "--vad", "energy", "--model-dir", &model_dir]);
    let messages = run.collect_to_exit();
    let Some(Message::Error { code, message, fatal }) = messages.last() else { panic!("{messages:?}") };
    assert_eq!((code.as_str(), *fatal), ("model_missing", true));
    assert!(message.contains("encoder_model.onnx"), "{message}");
    assert!(!messages.iter().any(|m| matches!(m, Message::Ready { .. })));
}
