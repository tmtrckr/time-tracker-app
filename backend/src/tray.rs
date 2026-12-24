//! System tray module - Manages the system tray icon and menu

use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, CustomMenuItem, Manager, SystemTray, SystemTrayEvent, SystemTrayMenu,
    SystemTrayMenuItem,
};

const APP_NAME: &str = "TimeTracker";

/// What the menu shows. Every re-render starts from here, so the clock cannot wipe the listening items.
pub struct TrayState {
    today: Mutex<String>,
    /// What capture is listening to, while it runs.
    listening: Mutex<Option<&'static str>>,
}

impl Default for TrayState {
    fn default() -> Self {
        TrayState { today: Mutex::new("0h 0m".into()), listening: Mutex::new(None) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item { id: &'static str, title: String, enabled: bool },
    Separator,
}

fn item(id: &'static str, title: impl Into<String>) -> Entry {
    Entry::Item { id, title: title.into(), enabled: true }
}

fn label(id: &'static str, title: String) -> Entry {
    Entry::Item { id, title, enabled: false }
}

impl TrayState {
    pub fn set_today(&self, total_seconds: i64) {
        *self.today.lock().unwrap() = format!("{}h {}m", total_seconds / 3600, (total_seconds % 3600) / 60);
    }

    /// Returns whether it changed.
    pub fn set_listening(&self, what: Option<&'static str>) -> bool {
        std::mem::replace(&mut *self.listening.lock().unwrap(), what) != what
    }

    pub fn is_listening(&self) -> bool {
        self.listening.lock().unwrap().is_some()
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        if let Some(what) = *self.listening.lock().unwrap() {
            entries.push(label("listening", format!("● Listening: {what}")));
            entries.push(item("capture_stop", "Stop listening"));
            entries.push(Entry::Separator);
        }
        entries.extend([
            label("today", format!("Today: {}", self.today.lock().unwrap())),
            Entry::Separator,
            item("start_activity", "▶️  Start Activity"),
            item("thinking_mode", "🧠 Thinking Mode"),
            item("pause", "⏸️  Pause Tracking"),
            Entry::Separator,
            item("dashboard", "📊 Open Dashboard"),
            item("reports", "📄 Reports"),
            item("settings", "⚙️  Settings"),
            Entry::Separator,
            item("quit", "❌ Quit"),
        ]);
        entries
    }
}

/// The tray's wording for a `capture-state` payload; `None` while nothing is listening.
pub fn listening_label(state: &serde_json::Value) -> Option<&'static str> {
    if state["running"] != true {
        return None;
    }
    let off = |source: &str| state[source].is_null() || state[source]["state"] == "unavailable";
    Some(match (off("mic"), off("system")) {
        (false, true) => "mic only",
        (true, false) => "system only",
        // Both open, or still starting and about to open them.
        _ => "mic + system",
    })
}

fn create_tray_menu(state: &TrayState) -> SystemTrayMenu {
    state.entries().into_iter().fold(SystemTrayMenu::new(), |menu, entry| match entry {
        Entry::Separator => menu.add_native_item(SystemTrayMenuItem::Separator),
        Entry::Item { id, title, enabled } => {
            let item = CustomMenuItem::new(id, title);
            menu.add_item(if enabled { item } else { item.disabled() })
        }
    })
}

/// Create the system tray
pub fn create_tray() -> SystemTray {
    SystemTray::new().with_menu(create_tray_menu(&TrayState::default()))
}

fn render(app: &AppHandle, state: &TrayState) {
    if let Err(e) = app.tray_handle().set_menu(create_tray_menu(state)) {
        eprintln!("Failed to update tray menu: {}", e);
    }
}

/// Update tray menu with new time
pub fn update_tray_time(app: &AppHandle, total_seconds: i64) {
    let state = app.state::<Arc<TrayState>>();
    state.set_today(total_seconds);
    render(app, &state);
}

/// Shows or hides the listening state.
pub fn set_listening(app: &AppHandle, what: Option<&'static str>) {
    let state = app.state::<Arc<TrayState>>();
    if state.set_listening(what) {
        render(app, &state);
        let tooltip = if state.is_listening() { format!("{APP_NAME} — Listening") } else { APP_NAME.to_string() };
        // Unsupported on Linux, where the menu is the indicator.
        let _ = app.tray_handle().set_tooltip(&tooltip);
    }
}

/// Handle tray events
pub fn handle_tray_event(app: &AppHandle, event: SystemTrayEvent) {
    match event {
        SystemTrayEvent::LeftClick { .. } => {
            // Show/focus main window on left click
            if let Some(window) = app.get_window("main") {
                window.show().ok();
                window.set_focus().ok();
            }
        }
        SystemTrayEvent::MenuItemClick { id, .. } => {
            handle_menu_click(app, &id);
        }
        _ => {}
    }
}

/// Handle menu item clicks
fn handle_menu_click(app: &AppHandle, id: &str) {
    match id {
        "capture_stop" => {
            if let Some(capture) = app.try_state::<Arc<crate::capture::Manager>>() {
                if let Err(e) = capture.set_enabled(false) {
                    eprintln!("Failed to stop listening: {}", e);
                }
            }
        }
        "quit" => {
            if let Some(capture) = app.try_state::<Arc<crate::capture::Manager>>() {
                capture.shutdown();
            }
            // Stop tracker before exit so last activity is flushed
            if let Some(state) = app.try_state::<crate::commands::AppState>() {
                if let Ok(guard) = state.tracker.lock() {
                    if let Some(t) = guard.as_ref() {
                        t.stop();
                    }
                }
            }
            app.exit(0);
        }
        "dashboard" => {
            if let Some(window) = app.get_window("main") {
                window.show().ok();
                window.set_focus().ok();
                // Emit event to switch to dashboard view
                window.emit("navigate", "dashboard").ok();
            }
        }
        "reports" => {
            if let Some(window) = app.get_window("main") {
                window.show().ok();
                window.set_focus().ok();
                // Emit event to switch to reports view
                window.emit("navigate", "reports").ok();
            }
        }
        "settings" => {
            if let Some(window) = app.get_window("main") {
                window.show().ok();
                window.set_focus().ok();
                // Emit event to switch to settings view
                window.emit("navigate", "settings").ok();
            }
        }
        "start_activity" => {
            if let Some(window) = app.get_window("main") {
                window.show().ok();
                window.set_focus().ok();
                // Emit event to open manual entry dialog
                window.emit("open-manual-entry", ()).ok();
            }
        }
        "thinking_mode" => {
            // Emit event to start thinking mode
            if let Some(window) = app.get_window("main") {
                window.emit("start-thinking-mode", ()).ok();
            }
        }
        "pause" => {
            // Toggle pause state
            if let Some(window) = app.get_window("main") {
                window.emit("toggle-pause", ()).ok();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(state: &TrayState) -> Vec<&'static str> {
        state.entries().iter().filter_map(|e| if let Entry::Item { id, .. } = e { Some(*id) } else { None }).collect()
    }

    #[test]
    fn menu_keeps_listening_items_after_time_update() {
        let state = TrayState::default();
        assert!(state.set_listening(Some("mic only")));
        state.set_today(3 * 3600 + 120);
        assert_eq!(&ids(&state)[..3], ["listening", "capture_stop", "today"]);
        assert!(state.entries().contains(&label("today", "Today: 3h 2m".into())));
        state.set_listening(None);
        assert_eq!(ids(&state)[0], "today");
    }

    #[test]
    fn listening_label_follows_the_open_sources() {
        let open = json!({ "state": "open" });
        let state = |system| json!({ "running": true, "mic": open.clone(), "system": system });
        assert_eq!(listening_label(&state(open.clone())), Some("mic + system"));
        assert_eq!(listening_label(&state(json!({ "state": "unavailable" }))), Some("mic only"));
        assert_eq!(listening_label(&json!({ "running": false, "mic": null, "system": null })), None);
    }
}
