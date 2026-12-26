//! Tracker module - Core tracking loop for monitoring active windows

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use crate::database::Database;
use crate::idle::IdleMonitor;
use crate::plugin_system::ExtensionRegistry;
use crate::speech::SpeechSignal;
use crate::window::{WindowInfo, WindowTracker};

// Who paused. A user pause also stops capture; an agent's pause does not, and an agent cannot lift the user's.
const NOT_PAUSED: u8 = 0;
const PAUSED_BY_USER: u8 = 1;
const PAUSED_BY_AGENT: u8 = 2;

/// The user paused tracking; only the user resumes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PausedByUser;

/// The idle period in progress, if any.
#[derive(Debug, Default)]
pub(crate) struct IdleState {
    idle_since: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdleAction {
    Enter { start: i64 },
    Update { start: i64, duration: i64 },
    Exit { start: i64, prompt: bool },
    Track,
}

impl IdleState {
    /// One tracking step at `now`. `speech` is `(last, first since idle began)`: speaking counts as input, but a return
    /// caused by speech alone ends the idle period where the speech began and asks nothing.
    pub(crate) fn step(&mut self, now: i64, os_idle: u64, threshold: u64, speech: Option<(i64, i64)>) -> Vec<IdleAction> {
        let effective = speech.map_or(os_idle, |(last, _)| os_idle.min(u64::try_from(now - last).unwrap_or(0)));
        if effective > threshold {
            return vec![match self.idle_since {
                Some(start) => IdleAction::Update { start, duration: now - start },
                None => {
                    self.idle_since = Some(now);
                    IdleAction::Enter { start: now }
                }
            }];
        }
        match (self.idle_since.take(), speech) {
            (Some(start), Some((_, first))) if os_idle > threshold => vec![
                IdleAction::Update { start, duration: (first - start).max(0) },
                IdleAction::Exit { start, prompt: false },
                IdleAction::Track,
            ],
            (Some(start), _) => vec![IdleAction::Exit { start, prompt: true }, IdleAction::Track],
            (None, _) => vec![IdleAction::Track],
        }
    }
}

/// Extract domain from browser window title
fn extract_domain(app_name: &str, window_title: Option<&str>) -> Option<String> {
    // Only process browser windows
    let browser_apps = ["chrome", "firefox", "edge", "safari", "opera", "brave", "vivaldi"];
    if !browser_apps.iter().any(|&browser| app_name.to_lowercase().contains(browser)) {
        return None;
    }

    let title = window_title?;
    
    // Pattern 1: URL in title like "https://example.com/page - Browser"
    for protocol in ["http://", "https://"] {
        if let Some(url_start) = title.find(protocol) {
            let url_part = &title[url_start..];
            if let Some(url_end) = url_part.find(|c: char| c == ' ' || c == '-' || c == '|') {
                let url = &url_part[..url_end];
                if let Some(domain) = extract_domain_from_url(url) {
                    return Some(domain);
                }
            } else {
                if let Some(domain) = extract_domain_from_url(url_part) {
                    return Some(domain);
                }
            }
        }
    }

    // Pattern 2: "example.com - Page Title" or "Page Title - example.com"
    if let Some(_dash_pos) = title.find(" - ") {
        let parts: Vec<&str> = title.split(" - ").collect();
        for part in parts {
            let trimmed = part.trim();
            if trimmed.contains('.') && !trimmed.starts_with("http") {
                // Check if it looks like a domain
                if trimmed.matches('.').count() >= 1 {
                    let domain = trimmed.split(' ').next().unwrap_or(trimmed);
                    if is_valid_domain(domain) {
                        return Some(domain.to_lowercase());
                    }
                }
            }
        }
    }

    // Pattern 3: Direct domain match in title
    let words: Vec<&str> = title.split_whitespace().collect();
    for word in words {
        if word.contains('.') && !word.starts_with("http") {
            let cleaned = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '-');
            if is_valid_domain(cleaned) {
                return Some(cleaned.to_lowercase());
            }
        }
    }

    None
}

/// Extract domain from URL string
fn extract_domain_from_url(url: &str) -> Option<String> {
    // Remove protocol
    let without_protocol = url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("www.");

    // Extract domain (everything before first / or ?)
    let domain_part = without_protocol
        .split('/')
        .next()?
        .split('?')
        .next()?
        .split('#')
        .next()?;

    if is_valid_domain(domain_part) {
        Some(domain_part.to_lowercase())
    } else {
        None
    }
}

/// Check if string looks like a valid domain
fn is_valid_domain(s: &str) -> bool {
    if s.is_empty() || s.len() > 253 {
        return false;
    }

    // Skip localhost, IP addresses, file:// URLs
    if s.starts_with("localhost") || s.starts_with("127.") || s.starts_with("192.168.") || s.starts_with("file://") {
        return false;
    }

    // Must contain at least one dot
    if !s.contains('.') {
        return false;
    }

    // Basic validation: alphanumeric, dots, hyphens
    s.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')
}

/// Tracker service that runs the main tracking loop
pub struct Tracker {
    db: Arc<Database>,
    extension_registry: Option<Arc<ExtensionRegistry>>,
    window_tracker: WindowTracker,
    idle_monitor: Arc<IdleMonitor>,
    running: Arc<AtomicBool>,
    paused: Arc<AtomicU8>,
    idle: Arc<AtomicBool>,
    speech: Arc<SpeechSignal>,
    idle_threshold_secs: Arc<Mutex<u64>>,
    prompt_threshold_secs: Arc<Mutex<u64>>,
    pause_listener: OnceLock<Box<dyn Fn(bool) + Send + Sync>>,
}

impl Tracker {
    /// Create a new tracker instance.
    /// If `extension_registry` is provided, plugin data hooks will be applied after each activity upsert.
    pub fn new(db: Arc<Database>, extension_registry: Option<Arc<ExtensionRegistry>>, speech: Arc<SpeechSignal>) -> Self {
        Self {
            db,
            extension_registry,
            window_tracker: WindowTracker::new(),
            idle_monitor: Arc::new(IdleMonitor::new()),
            running: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicU8::new(NOT_PAUSED)),
            idle: Arc::new(AtomicBool::new(false)),
            speech,
            pause_listener: OnceLock::new(),
            idle_threshold_secs: Arc::new(Mutex::new(120)), // 2 minutes default
            prompt_threshold_secs: Arc::new(Mutex::new(300)), // 5 minutes default
        }
    }

    /// Set idle threshold in seconds
    pub fn set_idle_threshold(&self, secs: u64) {
        *self.idle_threshold_secs.lock().unwrap() = secs;
    }

    /// Set prompt threshold in seconds
    pub fn set_prompt_threshold(&self, secs: u64) {
        *self.prompt_threshold_secs.lock().unwrap() = secs;
    }

    /// Whether a return after this long asks what the user was doing
    pub fn prompts_for(&self, duration_seconds: u64) -> bool {
        duration_seconds >= *self.prompt_threshold_secs.lock().unwrap()
    }

    /// Check if tracker is running
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Calls `listener` whenever tracking becomes paused or running again, whoever did it.
    pub fn on_pause_change(&self, listener: impl Fn(bool) + Send + Sync + 'static) {
        let _ = self.pause_listener.set(Box::new(listener));
    }

    fn pause_changed(&self, paused: bool) {
        if let Some(listener) = self.pause_listener.get() {
            listener(paused);
        }
    }

    /// Pause tracking (the user)
    pub fn pause(&self) {
        if self.paused.swap(PAUSED_BY_USER, Ordering::SeqCst) == NOT_PAUSED {
            self.pause_changed(true);
        }
    }

    /// Resume tracking (the user)
    pub fn resume(&self) {
        if self.paused.swap(NOT_PAUSED, Ordering::SeqCst) != NOT_PAUSED {
            self.pause_changed(false);
        }
    }

    /// An agent's pause; a pause already in force stays as it is.
    pub fn pause_by_agent(&self) {
        if self.paused.compare_exchange(NOT_PAUSED, PAUSED_BY_AGENT, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            self.pause_changed(true);
        }
    }

    pub fn resume_by_agent(&self) -> Result<(), PausedByUser> {
        match self.paused.compare_exchange(PAUSED_BY_AGENT, NOT_PAUSED, Ordering::SeqCst, Ordering::SeqCst) {
            Err(PAUSED_BY_USER) => Err(PausedByUser),
            Ok(_) => {
                self.pause_changed(false);
                Ok(())
            }
            Err(_) => Ok(()),
        }
    }

    /// Check if tracking is paused
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst) != NOT_PAUSED
    }

    pub fn is_user_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst) == PAUSED_BY_USER
    }

    /// Whether an idle period is in progress
    pub fn is_idle(&self) -> bool {
        self.idle.load(Ordering::SeqCst)
    }

    /// The window in the foreground, unless tracking is paused
    pub fn current_window(&self) -> Option<WindowInfo> {
        if self.is_paused() {
            return None;
        }
        self.window_tracker.get_active_window()
    }

    /// Get current active app name
    pub fn get_current_app(&self) -> Option<String> {
        self.current_window().map(|info| info.app_name)
    }

    /// Stop the tracker
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// Start the tracking loop
    /// `on_idle_return` runs on the tracking thread at each return from an idle period
    /// Callback receives: (idle_duration_seconds, started_at_timestamp)
    pub fn start<F>(&self, on_idle_return: F)
    where
        F: Fn(u64, i64) + Send + 'static,
    {
        self.running.store(true, Ordering::SeqCst);

        let running = Arc::clone(&self.running);
        let paused = Arc::clone(&self.paused);
        let db = Arc::clone(&self.db);
        let extension_registry = self.extension_registry.clone();
        let idle_threshold = Arc::clone(&self.idle_threshold_secs);
        let idle_monitor = Arc::clone(&self.idle_monitor);
        let speech = Arc::clone(&self.speech);
        let idle = Arc::clone(&self.idle);

        thread::spawn(move || {
            let window_tracker = WindowTracker::new();
            
            let mut state = IdleState::default();

            while running.load(Ordering::SeqCst) {
                // Sleep for 5 seconds between checks
                thread::sleep(Duration::from_secs(5));

                // Skip if paused
                if paused.load(Ordering::SeqCst) != NOT_PAUSED {
                    continue;
                }

                let idle_time = idle_monitor.get_idle_time();
                let now = chrono::Utc::now().timestamp();
                let threshold = *idle_threshold.lock().unwrap();

                let mut track = false;
                for action in state.step(now, idle_time, threshold, speech.read()) {
                    match action {
                        IdleAction::Enter { start } => {
                            speech.rearm();
                            idle.store(true, Ordering::SeqCst);
                            if let Err(e) = db.record_idle_start(start) {
                                eprintln!("Failed to record idle start: {}", e);
                            }
                        }
                        IdleAction::Update { start, duration } => {
                            if let Err(e) = db.update_idle_duration(start, duration) {
                                eprintln!("Failed to update idle duration: {}", e);
                            }
                        }
                        IdleAction::Exit { start, prompt } => {
                            idle.store(false, Ordering::SeqCst);
                            // The callback applies the prompt threshold (`prompts_for`).
                            if prompt {
                                on_idle_return((now - start) as u64, start);
                            }
                        }
                        IdleAction::Track => track = true,
                    }
                }
                if !track {
                    continue;
                }

                // Get active window info
                if let Some(window_info) = window_tracker.get_active_window() {
                    let domain = extract_domain(&window_info.app_name, window_info.title.as_deref());
                    match db.upsert_activity(
                        &window_info.app_name,
                        window_info.title.as_deref(),
                        domain.as_deref(),
                        now,
                    ) {
                        Ok(activity_id) => {
                            // Apply plugin data hooks if extension registry is available
                            if let Some(reg) = &extension_registry {
                                if let Ok(Some(mut activity)) = db.get_activity_by_id(activity_id) {
                                    if let Err(e) = reg.apply_activity_hooks(&mut activity, &db) {
                                        eprintln!("Warning: Failed to apply activity hooks: {}", e);
                                    } else if let Err(e) = db.update_activity_row(&activity) {
                                        eprintln!("Warning: Failed to persist activity after hooks: {}", e);
                                    }
                                }
                            }
                        }
                        Err(e) => eprintln!("Failed to record activity: {}", e),
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use IdleAction::{Enter, Exit, Track, Update};

    const THRESHOLD: u64 = 120;

    fn tracker() -> Tracker {
        let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
        db.init().unwrap();
        Tracker::new(Arc::new(db), None, Arc::default())
    }

    #[test]
    fn pause_listener_hears_every_change_once() {
        let tracker = tracker();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&heard);
        tracker.on_pause_change(move |paused| log.lock().unwrap().push(paused));
        tracker.pause_by_agent();
        tracker.pause(); // already paused: nothing new to draw
        assert!(tracker.resume_by_agent().is_err());
        tracker.resume();
        tracker.resume();
        assert_eq!(*heard.lock().unwrap(), [true, false]);
    }

    #[test]
    fn prompts_only_for_absences_of_at_least_the_prompt_threshold() {
        let tracker = tracker();
        assert!(!tracker.prompts_for(299));
        assert!(tracker.prompts_for(300));
    }

    #[test]
    fn a_changed_prompt_threshold_applies_to_the_next_return() {
        let tracker = tracker();
        tracker.set_prompt_threshold(600);
        assert!(!tracker.prompts_for(400));
        tracker.set_prompt_threshold(90);
        assert!(tracker.prompts_for(90));
    }

    #[test]
    fn without_speech_behaves_as_before() {
        let mut state = IdleState::default();
        assert_eq!(state.step(1000, 0, THRESHOLD, None), [Track]);
        assert_eq!(state.step(1200, 121, THRESHOLD, None), [Enter { start: 1200 }]);
        assert_eq!(state.step(1205, 126, THRESHOLD, None), [Update { start: 1200, duration: 5 }]);
        assert_eq!(state.step(1210, 1, THRESHOLD, None), [Exit { start: 1200, prompt: true }, Track]);
    }

    #[test]
    fn recent_speech_prevents_idle() {
        let mut state = IdleState::default();
        assert_eq!(state.step(1000, 600, THRESHOLD, Some((990, 990))), [Track]);
    }

    #[test]
    fn speech_ends_idle_at_first_message_without_prompt() {
        let signal = SpeechSignal::default();
        let mut state = IdleState::default();
        signal.note(500_000);
        assert_eq!(state.step(1000, 500, THRESHOLD, signal.read()), [Enter { start: 1000 }]);
        signal.rearm();
        signal.note(1_032_000);
        signal.note(1_034_000);
        assert_eq!(
            state.step(1035, 535, THRESHOLD, signal.read()),
            [Update { start: 1000, duration: 32 }, Exit { start: 1000, prompt: false }, Track]
        );
    }

    #[test]
    fn input_return_during_speech_still_prompts() {
        let mut state = IdleState::default();
        state.step(1000, 500, THRESHOLD, None);
        assert_eq!(state.step(1005, 1, THRESHOLD, Some((1004, 1004))), [Exit { start: 1000, prompt: true }, Track]);
    }

    #[test]
    fn setting_off_ignores_speech() {
        let signal = SpeechSignal::default();
        signal.set_counted(false);
        signal.note(995_000);
        assert_eq!(IdleState::default().step(1000, 600, THRESHOLD, signal.read()), [Enter { start: 1000 }]);
    }

    #[test]
    fn no_activity_goes_idle() {
        let signal = SpeechSignal::default();
        signal.note(800_000);
        assert_eq!(IdleState::default().step(1000, 600, THRESHOLD, signal.read()), [Enter { start: 1000 }]);
    }

    #[test]
    fn agent_resume_cannot_override_user_pause() {
        let tracker = tracker();
        tracker.pause();
        tracker.pause_by_agent();
        assert_eq!(tracker.resume_by_agent(), Err(PausedByUser));
        assert!(tracker.is_user_paused());
        tracker.resume();
        tracker.pause_by_agent();
        assert!(tracker.is_paused() && !tracker.is_user_paused());
        assert_eq!(tracker.resume_by_agent(), Ok(()));
        assert!(!tracker.is_paused());
    }
}
