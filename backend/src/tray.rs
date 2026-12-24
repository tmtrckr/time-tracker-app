//! System tray module - Manages the system tray icon and menu

use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, CustomMenuItem, Icon, Manager, SystemTray, SystemTrayEvent, SystemTrayMenu,
    SystemTrayMenuItem,
};

const APP_NAME: &str = "TimeTracker";

// Icon layers, all the same size. The slot rules are in `icons/tray/README.md`.
const ICON_TRACKING: &[u8] = include_bytes!("../icons/tray/tracking.png");
const ICON_PAUSED: &[u8] = include_bytes!("../icons/tray/paused.png");
const BADGE_LISTENING: &[u8] = include_bytes!("../icons/tray/badge-listening.png");
const BADGE_ATTENTION: &[u8] = include_bytes!("../icons/tray/badge-attention.png");

/// What the tray shows. Every re-render starts from here, so the clock cannot wipe the listening items.
pub struct TrayState {
    today: Mutex<String>,
    paused: Mutex<bool>,
    capture: Mutex<Capture>,
}

/// What the tray shows about capture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Capture {
    /// What capture is listening to, while it runs.
    listening: Option<&'static str>,
    failed: bool,
}

impl Capture {
    /// Reads a `capture-state` payload.
    pub fn from_payload(state: &serde_json::Value) -> Self {
        Capture { listening: listening_label(state), failed: state["phase"] == "error" }
    }
}

impl Default for TrayState {
    fn default() -> Self {
        TrayState {
            today: Mutex::new("0h 0m".into()),
            paused: Mutex::new(false),
            capture: Mutex::default(),
        }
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
    pub fn set_paused(&self, paused: bool) -> bool {
        std::mem::replace(&mut *self.paused.lock().unwrap(), paused) != paused
    }

    /// Returns whether it changed.
    pub fn set_capture(&self, capture: Capture) -> bool {
        std::mem::replace(&mut *self.capture.lock().unwrap(), capture) != capture
    }

    /// Bottom to top: the tracking base, then at most one capture badge.
    fn icon_layers(&self) -> (&'static [u8], Option<&'static [u8]>) {
        let base = if *self.paused.lock().unwrap() { ICON_PAUSED } else { ICON_TRACKING };
        let capture = *self.capture.lock().unwrap();
        let badge = if capture.failed {
            Some(BADGE_ATTENTION)
        } else {
            capture.listening.map(|_| BADGE_LISTENING)
        };
        (base, badge)
    }

    /// Names every state the icon draws.
    pub fn tooltip(&self) -> String {
        let mut states = Vec::new();
        if *self.paused.lock().unwrap() {
            states.push("Paused");
        }
        let capture = *self.capture.lock().unwrap();
        if capture.failed {
            states.push("Transcription problem");
        } else if capture.listening.is_some() {
            states.push("Listening");
        }
        if states.is_empty() {
            APP_NAME.to_string()
        } else {
            format!("{APP_NAME} — {}", states.join(" · "))
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        if let Some(what) = self.capture.lock().unwrap().listening {
            entries.push(label("listening", format!("● Listening: {what}")));
            entries.push(item("capture_stop", "Stop listening"));
            entries.push(Entry::Separator);
        }
        entries.extend([
            label("today", format!("Today: {}", self.today.lock().unwrap())),
            Entry::Separator,
            item("start_activity", "▶️  Start Activity"),
            item("thinking_mode", "🧠 Thinking Mode"),
            if *self.paused.lock().unwrap() {
                item("pause", "▶️  Resume Tracking")
            } else {
                item("pause", "⏸️  Pause Tracking")
            },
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
    // While paused or stopping, the devices are closed or closing: what is left is transcribing the last phrases.
    if state["running"] != true || matches!(state["phase"].as_str(), Some("paused" | "stopping")) {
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

/// Draws `top` over `base`; both are straight-alpha RGBA of the same size.
fn overlay(base: &mut [u8], top: &[u8]) {
    for (under, over) in base.chunks_exact_mut(4).zip(top.chunks_exact(4)) {
        let over_alpha = u32::from(over[3]);
        if over_alpha == 0 {
            continue;
        }
        let under_alpha = u32::from(under[3]) * (255 - over_alpha) / 255;
        let alpha = over_alpha + under_alpha;
        for c in 0..3 {
            under[c] = ((u32::from(over[c]) * over_alpha + u32::from(under[c]) * under_alpha) / alpha) as u8;
        }
        under[3] = alpha as u8;
    }
}

/// Decodes one of the embedded 8-bit RGBA layers.
fn decode(layer: &[u8]) -> (Vec<u8>, u32, u32) {
    let mut reader = png::Decoder::new(layer).read_info().expect("embedded tray icon");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("embedded tray icon");
    assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
    (pixels, info.width, info.height)
}

fn compose((base, badge): (&[u8], Option<&[u8]>)) -> Icon {
    let (mut rgba, width, height) = decode(base);
    if let Some(badge) = badge {
        overlay(&mut rgba, &decode(badge).0);
    }
    Icon::Rgba { rgba, width, height }
}

fn render_menu(app: &AppHandle, state: &TrayState) {
    if let Err(e) = app.tray_handle().set_menu(create_tray_menu(state)) {
        eprintln!("Failed to update tray menu: {}", e);
    }
}

/// Redraws everything that depends on tracking or capture state.
fn render(app: &AppHandle, state: &TrayState) {
    render_menu(app, state);
    if let Err(e) = app.tray_handle().set_icon(compose(state.icon_layers())) {
        eprintln!("Failed to update tray icon: {}", e);
    }
    // Unsupported on Linux, where the icon and menu are the indicators.
    let _ = app.tray_handle().set_tooltip(&state.tooltip());
}

/// Update tray menu with new time
pub fn update_tray_time(app: &AppHandle, total_seconds: i64) {
    let state = app.state::<Arc<TrayState>>();
    state.set_today(total_seconds);
    render_menu(app, &state);
}

pub fn set_paused(app: &AppHandle, paused: bool) {
    let state = app.state::<Arc<TrayState>>();
    if state.set_paused(paused) {
        render(app, &state);
    }
}

/// Applies a `capture-state` payload.
pub fn set_capture(app: &AppHandle, payload: &serde_json::Value) {
    let state = app.state::<Arc<TrayState>>();
    if state.set_capture(Capture::from_payload(payload)) {
        render(app, &state);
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
        assert!(state.set_capture(Capture { listening: Some("mic only"), failed: false }));
        state.set_today(3 * 3600 + 120);
        assert_eq!(&ids(&state)[..3], ["listening", "capture_stop", "today"]);
        assert!(state.entries().contains(&label("today", "Today: 3h 2m".into())));
        state.set_capture(Capture::default());
        assert_eq!(ids(&state)[0], "today");
    }

    #[test]
    fn listening_label_follows_the_open_sources() {
        let open = json!({ "state": "open" });
        let state = |system| json!({ "running": true, "mic": open.clone(), "system": system });
        assert_eq!(listening_label(&state(open.clone())), Some("mic + system"));
        assert_eq!(listening_label(&state(json!({ "state": "unavailable" }))), Some("mic only"));
        assert_eq!(listening_label(&json!({ "running": false, "mic": null, "system": null })), None);
        assert_eq!(listening_label(&json!({ "running": true, "phase": "stopping", "mic": open.clone(), "system": open })), None);
    }

    #[test]
    fn icon_and_tooltip_add_up_the_states() {
        let state = TrayState::default();
        assert_eq!(state.icon_layers(), (ICON_TRACKING, None));
        assert_eq!(state.tooltip(), "TimeTracker");

        assert!(state.set_paused(true));
        assert!(!state.set_paused(true));
        state.set_capture(Capture::from_payload(&json!({ "running": true, "phase": "listening" })));
        assert_eq!(state.icon_layers(), (ICON_PAUSED, Some(BADGE_LISTENING)));
        assert_eq!(state.tooltip(), "TimeTracker — Paused · Listening");
        assert!(state.entries().contains(&item("pause", "▶️  Resume Tracking")));

        state.set_capture(Capture::from_payload(&json!({ "running": false, "phase": "error" })));
        assert_eq!(state.icon_layers(), (ICON_PAUSED, Some(BADGE_ATTENTION)));
    }

    #[test]
    fn every_layer_composes_at_one_size() {
        let size = |layer| {
            let (_, width, height) = decode(layer);
            (width, height)
        };
        for layer in [ICON_PAUSED, BADGE_LISTENING, BADGE_ATTENTION] {
            assert_eq!(size(layer), size(ICON_TRACKING));
        }
    }

    #[test]
    fn overlay_keeps_the_base_where_the_badge_is_clear() {
        let mut base = [10, 20, 30, 255, 10, 20, 30, 255];
        overlay(&mut base, &[200, 0, 0, 0, 200, 0, 0, 255]);
        assert_eq!(base, [10, 20, 30, 255, 200, 0, 0, 255]);
    }
}
