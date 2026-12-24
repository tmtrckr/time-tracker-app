//! Sidecar stream v1: one JSON object per line, every line carrying `"v":1` and `"type"`. The sidecar writes [`Message`]s on
//! stdout; the host writes [`STOP_LINE`] on its stdin. The host and the sidecar both use these types: there is no second
//! definition of the contract anywhere.

pub mod bridge;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Version of the sidecar stream.
pub const V: u64 = 1;

/// The speech engines a sidecar can load (`--engine`, and the `engine` of a catalog or custom model).
pub const MODEL_ENGINES: [&str; 3] = ["parakeet", "moonshine", "sensevoice"];

/// The files a model directory must hold for `engine`; `None` for an unknown engine.
pub fn engine_files(engine: &str) -> Option<&'static [&'static str]> {
    match engine {
        "parakeet" => Some(&["encoder-model.int8.onnx", "decoder_joint-model.int8.onnx", "nemo128.onnx", "vocab.txt"]),
        "moonshine" => Some(&["encoder_model.onnx", "decoder_model_merged.onnx", "tokenizer.json"]),
        "sensevoice" => Some(&["model.int8.onnx", "tokens.txt"]),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The microphone: "me".
    Mic,
    /// The computer's sound output: "them".
    System,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Mic => "mic",
            Source::System => "system",
        }
    }

    pub fn parse(s: &str) -> Option<Source> {
        match s {
            "mic" => Some(Source::Mic),
            "system" => Some(Source::System),
            _ => None,
        }
    }
}

/// What a segment was made from. `screen` is reserved for v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Speech,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Starting,
    LoadingModel,
    Listening,
    Reopening,
    Stopping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceState {
    Open,
    Reopening,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    pub state: DeviceState,
    /// The device is open but has delivered nothing but exact zeros for a while (muted, or capture not permitted).
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Ready {
        engine: String,
        model_id: String,
    },
    Status {
        state: State,
        mic: Option<DeviceInfo>,
        system: Option<DeviceInfo>,
        lag_ms_p95: Option<u64>,
        dropped_mic_ms: u64,
        dropped_system_ms: u64,
        reason: Option<String>,
    },
    Segment {
        kind: Kind,
        seq: u64,
        source: Source,
        started_at_ms: i64,
        ended_at_ms: i64,
        text: String,
        lang: String,
    },
    /// Somebody is speaking: at most one per second, independent of transcription.
    Activity {
        source: Source,
        at_ms: i64,
    },
    Drop {
        source: Source,
        reason: String,
        ms: u64,
    },
    Error {
        code: String,
        message: String,
        fatal: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    Malformed(String),
    UnknownVersion(u64),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Malformed(e) => write!(f, "malformed line: {e}"),
            DecodeError::UnknownVersion(v) => write!(f, "unsupported protocol version {v} (this build speaks {V})"),
        }
    }
}

impl std::error::Error for DecodeError {}

#[derive(Serialize)]
struct Envelope<'a> {
    v: u64,
    #[serde(flatten)]
    message: &'a Message,
}

/// One line, newline included.
pub fn encode(m: &Message) -> String {
    // A `Message` holds only strings, numbers and booleans, so serialising it cannot fail.
    let mut line = serde_json::to_string(&Envelope { v: V, message: m }).expect("a message serialises");
    line.push('\n');
    line
}

pub fn decode(line: &str) -> Result<Message, DecodeError> {
    let value: Value = serde_json::from_str(line.trim()).map_err(|e| DecodeError::Malformed(e.to_string()))?;
    let v = value.get("v").and_then(Value::as_u64).ok_or_else(|| DecodeError::Malformed("no version".into()))?;
    if v != V {
        return Err(DecodeError::UnknownVersion(v));
    }
    Message::deserialize(value).map_err(|e| DecodeError::Malformed(e.to_string()))
}

/// The host's request to stop, on the sidecar's stdin.
pub const STOP_LINE: &str = "{\"v\":1,\"type\":\"stop\"}\n";

pub fn is_stop(line: &str) -> bool {
    serde_json::from_str::<Value>(line.trim()).is_ok_and(|v| v["v"] == V && v["type"] == "stop")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEntry {
    pub id: String,
    pub name: String,
}

/// The one-shot output of `tt-hear --list-devices`, not a stream message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceList {
    pub inputs: Vec<DeviceEntry>,
    pub outputs: Vec<DeviceEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_message() -> Vec<Message> {
        vec![
            Message::Ready { engine: "parakeet".into(), model_id: "m".into() },
            Message::Status {
                state: State::LoadingModel,
                mic: Some(DeviceInfo { name: "Mic".into(), state: DeviceState::Open, silent: true }),
                system: None,
                lag_ms_p95: Some(1200),
                dropped_mic_ms: 1,
                dropped_system_ms: 2,
                reason: Some("why".into()),
            },
            Message::Segment {
                kind: Kind::Speech,
                seq: 4,
                source: Source::System,
                started_at_ms: 1_796_565_821_120,
                ended_at_ms: 1_796_565_823_900,
                text: "строка\nс переносом \"и кавычками\"".into(),
                lang: "ru".into(),
            },
            Message::Activity { source: Source::Mic, at_ms: 5 },
            Message::Drop { source: Source::Mic, reason: "backlog".into(), ms: 8000 },
            Message::Error { code: "model_missing".into(), message: "no model".into(), fatal: true },
        ]
    }

    #[test]
    fn round_trips_every_message_with_v() {
        for m in every_message() {
            let line = encode(&m);
            assert_eq!(line.matches('\n').count(), 1, "one line per message: {line}");
            assert!(line.ends_with('\n'));
            let value: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(value["v"], 1);
            assert!(value["type"].is_string());
            assert_eq!(decode(&line), Ok(m));
        }
    }

    #[test]
    fn rejects_unknown_version() {
        assert_eq!(decode(r#"{"v":2,"type":"ready"}"#), Err(DecodeError::UnknownVersion(2)));
        for bad in ["", "not json", r#"{"type":"ready"}"#, r#"{"v":1,"type":"frame"}"#, r#"{"v":1,"type":"ready"}"#] {
            assert!(matches!(decode(bad), Err(DecodeError::Malformed(_))), "{bad:?}");
        }
    }

    #[test]
    fn stop_line_is_recognised_only_for_this_version() {
        assert!(is_stop(STOP_LINE));
        assert!(is_stop(r#"  {"type":"stop","v":1}  "#));
        assert!(!is_stop("stop please"));
        assert!(!is_stop(r#"{"v":2,"type":"stop"}"#));
    }
}
