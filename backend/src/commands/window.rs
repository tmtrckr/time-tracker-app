//! Window management commands

use super::AppState;
use crate::idle_prompt::{self, PromptQueue, PromptState};
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

/// Show main window
#[tauri::command]
pub fn show_main_window(app: AppHandle) -> Result<(), String> {
    crate::tray::show_window(&app);
    Ok(())
}

/// Hide main window
#[tauri::command]
pub fn hide_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_window("main") {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// What the prompt window shows now
#[tauri::command]
pub fn idle_prompt_state(queue: State<'_, Mutex<PromptQueue>>) -> Option<PromptState> {
    queue.lock().unwrap().state()
}

/// Save the answer; an error keeps the prompt
#[tauri::command]
pub fn idle_prompt_save(
    app: AppHandle,
    state: State<'_, AppState>,
    queue: State<'_, Mutex<PromptQueue>>,
    started_at: i64,
    category_id: i64,
    comment: Option<String>,
) -> Result<(), String> {
    idle_prompt::save(&queue, &state.db, started_at, category_id, comment.as_deref())?;
    if let Some(window) = app.get_window("main") {
        window.emit("activity-updated", ()).ok();
    }
    idle_prompt::refresh(&app);
    Ok(())
}

/// Skip or Esc
#[tauri::command]
pub fn idle_prompt_skip(app: AppHandle, started_at: i64) {
    idle_prompt::skip(&app, started_at);
}

/// The settings link: skips this absence and opens the threshold setting. Queued prompts wait for the next return.
#[tauri::command]
pub fn idle_prompt_open_settings(app: AppHandle, queue: State<'_, Mutex<PromptQueue>>, started_at: i64) {
    queue.lock().unwrap().resolve(started_at, Instant::now());
    if let Some(window) = crate::tray::show_window(&app) {
        window.emit("open-idle-threshold", ()).ok();
    }
    if let Some(window) = app.get_window(idle_prompt::WINDOW) {
        window.close().ok();
    }
}
