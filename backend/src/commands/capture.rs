//! Transcription commands. Events: `capture-state`, `capture-transcript`, `capture-model-progress`.

use crate::capture::config::CaptureConfig;
use crate::capture::models::ModelStatus;
use crate::capture::{self, CaptureState, Manager};
use crate::database::transcripts::TranscriptSegment;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;
use tt_capture_proto::DeviceList;

type Capture<'a> = State<'a, Arc<Manager>>;

/// Runs blocking work off the main thread.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn capture_get_state(capture: Capture) -> CaptureState {
    capture.snapshot()
}

#[tauri::command]
pub fn capture_accept_consent(capture: Capture) -> Result<CaptureState, String> {
    capture.accept_consent()?;
    Ok(capture.snapshot())
}

#[tauri::command]
pub fn capture_set_enabled(capture: Capture, enabled: bool) -> Result<CaptureState, String> {
    capture.set_enabled(enabled)?;
    Ok(capture.snapshot())
}

#[tauri::command]
pub fn capture_get_config(capture: Capture) -> CaptureConfig {
    capture.config()
}

#[tauri::command]
pub fn capture_set_config(capture: Capture, config: CaptureConfig) -> Result<(), String> {
    capture.apply_config(config)
}

#[tauri::command]
pub async fn capture_list_devices() -> Result<DeviceList, String> {
    blocking(capture::list_devices).await
}

#[tauri::command]
pub fn capture_list_models(capture: Capture) -> Result<Vec<ModelStatus>, String> {
    capture.list_models()
}

#[tauri::command]
pub fn capture_select_model(capture: Capture, id: String) -> Result<(), String> {
    capture.select_model(&id)
}

#[tauri::command]
pub async fn capture_download_model(capture: Capture<'_>, id: String) -> Result<(), String> {
    capture.download_model(&id).await
}

#[tauri::command]
pub fn capture_cancel_download(capture: Capture, id: String) {
    capture.cancel_download(&id);
}

#[tauri::command]
pub async fn capture_delete_model(capture: Capture<'_>, id: String) -> Result<(), String> {
    let capture = Arc::clone(&capture);
    blocking(move || capture.delete_model(&id)).await
}

#[tauri::command]
pub fn capture_add_custom_model(capture: Capture, name: String, engine: String, path: PathBuf) -> Result<String, String> {
    capture.add_custom_model(&name, &engine, &path)
}

#[tauri::command]
pub fn capture_get_transcripts(
    capture: Capture,
    start_ms: i64,
    end_ms: i64,
    activity_id: Option<i64>,
) -> Result<Vec<TranscriptSegment>, String> {
    capture.transcripts(start_ms, end_ms, activity_id)
}

#[tauri::command]
pub fn capture_transcript_counts(capture: Capture, start_ms: i64, end_ms: i64) -> Result<HashMap<i64, i64>, String> {
    capture.transcript_counts(start_ms, end_ms)
}

#[tauri::command]
pub fn capture_delete_session(capture: Capture, id: i64) -> Result<(), String> {
    capture.delete_session(id)
}

#[tauri::command]
pub fn capture_delete_all(capture: Capture) -> Result<(), String> {
    capture.delete_all()
}
