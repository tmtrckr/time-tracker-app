//! Capture and MCP settings, stored as rows of `settings`. Only the typed functions here change them, so the consent rule
//! cannot be bypassed.

use crate::database::Database;
use serde::{Deserialize, Serialize};

const ENABLED: &str = "capture_enabled";
const CONSENT_AT: &str = "capture_consent_at";
const RESUME_ON_LAUNCH: &str = "capture_resume_on_launch";
const RETENTION_DAYS: &str = "capture_retention_days";
const MODEL: &str = "capture_model";
const LANGUAGE: &str = "capture_language";
const MIC_DEVICE: &str = "capture_mic_device";
const SYSTEM_DEVICE: &str = "capture_system_device";
const SPEECH_IS_ACTIVITY: &str = "capture_speech_is_activity";
const SAVE_AUDIO: &str = "capture_save_audio";
pub(super) const CUSTOM_MODELS: &str = "capture_custom_models";
const MCP_ENABLED: &str = "mcp_enabled";
const MCP_TRANSCRIPTS: &str = "mcp_transcripts";
const MCP_WRITE: &str = "mcp_write";

pub const DEFAULT_MODEL: &str = "parakeet-ultra-int8";
/// Transcripts hold other people's speech: they do not stay for ever unless the user says so.
pub const DEFAULT_RETENTION_DAYS: u32 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureConfig {
    pub resume_on_launch: bool,
    /// 0 keeps transcripts for ever.
    pub retention_days: u32,
    pub model: String,
    /// `auto` or a language code.
    pub language: String,
    /// Empty: the system default.
    pub mic_device: String,
    pub system_device: String,
    pub speech_is_activity: bool,
    /// Keep the audio of each phrase on disk, for as long as its transcript.
    pub save_audio: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConfig {
    pub enabled: bool,
    pub transcripts: bool,
    pub write: bool,
}

/// Segments older than this are purged; `None` when nothing is.
pub fn retention_cutoff_ms(retention_days: u32, now_ms: i64) -> Option<i64> {
    (retention_days > 0).then(|| now_ms - i64::from(retention_days) * 86_400_000)
}

fn get(db: &Database, key: &str) -> Result<Option<String>, String> {
    db.get_setting(key).map_err(|e| e.to_string())
}

fn set(db: &Database, key: &str, value: &str) -> Result<(), String> {
    db.set_setting(key, value).map_err(|e| e.to_string())
}

fn flag(db: &Database, key: &str, default: bool) -> Result<bool, String> {
    Ok(get(db, key)?.map_or(default, |v| v == "true"))
}

fn text(db: &Database, key: &str, default: &str) -> Result<String, String> {
    Ok(get(db, key)?.unwrap_or_else(|| default.to_string()))
}

pub fn load_capture(db: &Database) -> Result<CaptureConfig, String> {
    Ok(CaptureConfig {
        resume_on_launch: flag(db, RESUME_ON_LAUNCH, false)?,
        // An unreadable value falls back to the default, never to "keep for ever".
        retention_days: get(db, RETENTION_DAYS)?.and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_RETENTION_DAYS),
        model: text(db, MODEL, DEFAULT_MODEL)?,
        language: text(db, LANGUAGE, "auto")?,
        mic_device: text(db, MIC_DEVICE, "")?,
        system_device: text(db, SYSTEM_DEVICE, "")?,
        speech_is_activity: flag(db, SPEECH_IS_ACTIVITY, true)?,
        save_audio: flag(db, SAVE_AUDIO, false)?,
    })
}

pub fn save_capture(db: &Database, config: &CaptureConfig) -> Result<(), String> {
    let rows = [
        (RESUME_ON_LAUNCH, config.resume_on_launch.to_string()),
        (RETENTION_DAYS, config.retention_days.to_string()),
        (MODEL, config.model.clone()),
        (LANGUAGE, config.language.clone()),
        (MIC_DEVICE, config.mic_device.clone()),
        (SYSTEM_DEVICE, config.system_device.clone()),
        (SPEECH_IS_ACTIVITY, config.speech_is_activity.to_string()),
        (SAVE_AUDIO, config.save_audio.to_string()),
    ];
    db.set_settings(&rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect()).map_err(|e| e.to_string())
}

pub fn is_enabled(db: &Database) -> Result<bool, String> {
    flag(db, ENABLED, false)
}

/// When the user accepted the recording disclosure, if ever.
pub fn consent_at(db: &Database) -> Result<Option<String>, String> {
    Ok(get(db, CONSENT_AT)?.filter(|v| !v.is_empty()))
}

pub fn accept_consent(db: &Database, at_rfc3339: &str) -> Result<(), String> {
    set(db, CONSENT_AT, at_rfc3339)
}

/// Turning capture on needs the consent; `Err("consent_required")` otherwise.
pub fn set_enabled(db: &Database, enabled: bool) -> Result<(), String> {
    if enabled && consent_at(db)?.is_none() {
        return Err("consent_required".into());
    }
    set(db, ENABLED, &enabled.to_string())
}

pub fn load_mcp(db: &Database) -> Result<McpConfig, String> {
    Ok(McpConfig {
        enabled: flag(db, MCP_ENABLED, false)?,
        transcripts: flag(db, MCP_TRANSCRIPTS, false)?,
        write: flag(db, MCP_WRITE, false)?,
    })
}

pub fn save_mcp(db: &Database, config: McpConfig) -> Result<(), String> {
    set(db, MCP_ENABLED, &config.enabled.to_string())?;
    set(db, MCP_TRANSCRIPTS, &config.transcripts.to_string())?;
    set(db, MCP_WRITE, &config.write.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::sync::Mutex;

    fn database() -> Database {
        let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
        db.init().unwrap();
        db
    }

    #[test]
    fn everything_sensitive_is_off_until_set() {
        let db = database();
        assert!(!is_enabled(&db).unwrap());
        assert_eq!(consent_at(&db).unwrap(), None);
        assert_eq!(load_mcp(&db).unwrap(), McpConfig::default());
        let config = load_capture(&db).unwrap();
        assert!(!config.resume_on_launch);
        assert_eq!(config.retention_days, 30);
        assert_eq!(config.model, DEFAULT_MODEL);
    }

    #[test]
    fn enabling_needs_consent() {
        let db = database();
        assert_eq!(set_enabled(&db, true), Err("consent_required".into()));
        assert!(!is_enabled(&db).unwrap());
        accept_consent(&db, "2026-12-24T10:00:00+01:00").unwrap();
        set_enabled(&db, true).unwrap();
        assert!(is_enabled(&db).unwrap());
        set_enabled(&db, false).unwrap();
        assert!(!is_enabled(&db).unwrap());
    }

    #[test]
    fn config_round_trips() {
        let db = database();
        let config = CaptureConfig {
            resume_on_launch: true,
            retention_days: 0,
            model: "moonshine-base-en".into(),
            language: "en".into(),
            mic_device: "wasapi:a".into(),
            system_device: "wasapi:b".into(),
            speech_is_activity: false,
            save_audio: true,
        };
        save_capture(&db, &config).unwrap();
        assert_eq!(load_capture(&db).unwrap(), config);
        let mcp = McpConfig { enabled: true, transcripts: false, write: true };
        save_mcp(&db, mcp).unwrap();
        assert_eq!(load_mcp(&db).unwrap(), mcp);
    }
}
