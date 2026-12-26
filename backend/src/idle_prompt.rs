//! The idle prompt window: which absences wait for an answer, and where the window goes.
//! Design: `.tlk/features/2026-12-26-idle-dialog-window/tech-plan.md`.

use crate::database::Database;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WindowBuilder, WindowUrl};

/// Label of the prompt window. There is one label, so there is at most one window.
pub const WINDOW: &str = "idle-prompt";

/// Inner size in logical pixels; the height shrinks on low screens.
pub const WIDTH: f64 = 448.0;
pub const HEIGHT: f64 = 680.0;
const TITLE_BAR: f64 = 32.0;
const MARGIN: f64 = 16.0;

/// How long Skip, close and Esc are ignored after the next absence takes the screen.
pub const ADVANCE_GUARD: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Absence {
    pub started_at: i64,
    pub duration_seconds: u64,
}

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PromptState {
    pub current: Absence,
    /// Absences queued behind `current`.
    pub waiting: usize,
}

/// Unanswered absences, oldest first. Kept in memory only.
#[derive(Debug, Default)]
pub struct PromptQueue {
    items: VecDeque<Absence>,
    advanced_at: Option<Instant>,
}

impl PromptQueue {
    pub fn push(&mut self, absence: Absence) {
        self.items.push_back(absence);
    }

    pub fn state(&self) -> Option<PromptState> {
        self.items.front().map(|&current| PromptState { current, waiting: self.items.len() - 1 })
    }

    /// Takes the absence off the screen after Save or the settings link. `false` if it is not the one shown.
    pub fn resolve(&mut self, started_at: i64, now: Instant) -> bool {
        if self.items.front().is_none_or(|a| a.started_at != started_at) {
            return false;
        }
        self.items.pop_front();
        self.advanced_at = (!self.items.is_empty()).then_some(now);
        true
    }

    /// Skip, close or Esc: like [`Self::resolve`], but ignored within [`ADVANCE_GUARD`] of an advance.
    pub fn dismiss(&mut self, started_at: i64, now: Instant) -> bool {
        let guarded = self.advanced_at.is_some_and(|at| now.duration_since(at) < ADVANCE_GUARD);
        !guarded && self.resolve(started_at, now)
    }
}

/// Writes the answer to its absence, then takes it off the queue. On error the queue is unchanged.
pub fn save(
    queue: &Mutex<PromptQueue>,
    db: &Database,
    started_at: i64,
    category_id: i64,
    comment: Option<&str>,
) -> Result<(), String> {
    db.update_idle_activity(started_at, category_id, comment).map_err(|e| e.to_string())?;
    queue.lock().unwrap().resolve(started_at, Instant::now());
    Ok(())
}

/// What a close request on a window means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    HideToTray,
    Quit,
    SkipPrompt,
}

pub fn close_action(label: &str, minimize_to_tray: bool) -> CloseAction {
    if label == WINDOW {
        CloseAction::SkipPrompt
    } else if minimize_to_tray {
        CloseAction::HideToTray
    } else {
        CloseAction::Quit
    }
}

/// Logical pixels: inner size, and the position of the outer top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
}

/// Centres the prompt window in a monitor's work area.
pub fn placement(work_x: f64, work_y: f64, work_width: f64, work_height: f64) -> Placement {
    let height = HEIGHT.min(work_height - TITLE_BAR - MARGIN);
    Placement {
        width: WIDTH,
        height,
        x: work_x + (work_width - WIDTH) / 2.0,
        y: work_y + (work_height - height - TITLE_BAR) / 2.0,
    }
}

/// Queues an absence and opens the prompt window, or tells the open one about it. Opens a window, so never call it
/// from a synchronous command (those run on the event loop).
pub fn present(app: &AppHandle, absence: Absence) {
    app.state::<Mutex<PromptQueue>>().lock().unwrap().push(absence);
    if app.get_window(WINDOW).is_some() {
        refresh(app);
    } else if let Err(e) = open(app) {
        eprintln!("Failed to open the idle prompt: {e}");
    }
}

/// Shows the head of the queue in the open window, or closes it when nothing is left.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<Mutex<PromptQueue>>().lock().unwrap().state();
    let Some(window) = app.get_window(WINDOW) else { return };
    let result = match state {
        Some(state) => window.emit("idle-prompt-changed", state),
        None => window.close(),
    };
    if let Err(e) = result {
        eprintln!("Failed to update the idle prompt: {e}");
    }
}

/// Skip, close button or Esc on the absence `started_at`.
pub fn skip(app: &AppHandle, started_at: i64) {
    app.state::<Mutex<PromptQueue>>().lock().unwrap().dismiss(started_at, Instant::now());
    refresh(app);
}

/// Skips whatever is on screen.
pub fn skip_shown(app: &AppHandle) {
    let state = app.state::<Mutex<PromptQueue>>().lock().unwrap().state();
    match state {
        Some(state) => skip(app, state.current.started_at),
        None => refresh(app),
    }
}

/// Created hidden and unfocused: the page shows it once painted, without activating it.
fn open(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = WindowBuilder::new(app, WINDOW, WindowUrl::App("idle-prompt.html".into()))
        .title("TimeTracker")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(false)
        .focused(false)
        .visible(false);
    if let Some((x, y, width, height)) = work_area(app) {
        let at = placement(x, y, width, height);
        builder = builder.inner_size(at.width, at.height).position(at.x, at.y);
    }
    builder.build().map(drop)
}

/// The primary monitor and its scale factor.
fn primary_monitor(app: &AppHandle) -> Option<tauri::Monitor> {
    app.get_window("main")?.primary_monitor().ok()?
}

/// The primary monitor's work area (x, y, width, height) in logical pixels.
#[cfg(windows)]
fn work_area(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    use winapi::um::winuser::{SystemParametersInfoW, SPI_GETWORKAREA};

    let scale = primary_monitor(app)?.scale_factor();
    // SAFETY: SPI_GETWORKAREA writes one RECT to the pointer, which outlives the call.
    let area = unsafe {
        let mut area: winapi::shared::windef::RECT = std::mem::zeroed();
        (SystemParametersInfoW(SPI_GETWORKAREA, 0, std::ptr::addr_of_mut!(area).cast(), 0) != 0).then_some(area)?
    };
    let logical = |v: i32| f64::from(v) / scale;
    Some((logical(area.left), logical(area.top), logical(area.right - area.left), logical(area.bottom - area.top)))
}

/// Tauri 1.5 knows no work area: the whole primary monitor, in logical pixels.
#[cfg(not(windows))]
fn work_area(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let monitor = primary_monitor(app)?;
    let scale = monitor.scale_factor();
    let position = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);
    Some((position.x, position.y, size.width, size.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    const FIRST: Absence = Absence { started_at: 1_000, duration_seconds: 400 };
    const SECOND: Absence = Absence { started_at: 5_000, duration_seconds: 900 };

    fn two_waiting() -> PromptQueue {
        let mut queue = PromptQueue::default();
        queue.push(FIRST);
        queue.push(SECOND);
        queue
    }

    fn database() -> Database {
        let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
        db.init().unwrap();
        db
    }

    fn answer(db: &Database, started_at: i64) -> (i64, Option<String>) {
        db.conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT category_id, window_title FROM activities WHERE app_name = 'Idle' AND started_at = ?",
                [started_at],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }

    #[test]
    fn asks_one_absence_at_a_time_oldest_first() {
        let mut queue = PromptQueue::default();
        assert_eq!(queue.state(), None);
        queue.push(FIRST);
        assert_eq!(queue.state(), Some(PromptState { current: FIRST, waiting: 0 }));
        queue.push(SECOND);
        assert_eq!(queue.state(), Some(PromptState { current: FIRST, waiting: 1 }));
    }

    #[test]
    fn an_answer_removes_only_the_absence_on_screen() {
        let mut queue = two_waiting();
        let now = Instant::now();
        assert!(!queue.resolve(SECOND.started_at, now));
        assert!(queue.resolve(FIRST.started_at, now));
        assert!(!queue.resolve(FIRST.started_at, now));
        assert_eq!(queue.state(), Some(PromptState { current: SECOND, waiting: 0 }));
    }

    #[test]
    fn skip_is_ignored_for_half_a_second_after_advancing() {
        let mut queue = two_waiting();
        let now = Instant::now();
        assert!(queue.dismiss(FIRST.started_at, now));
        assert!(!queue.dismiss(SECOND.started_at, now + ADVANCE_GUARD - Duration::from_millis(1)));
        assert!(queue.dismiss(SECOND.started_at, now + ADVANCE_GUARD));
        assert_eq!(queue.state(), None);
        // A prompt that did not replace another one can be skipped at once.
        queue.push(FIRST);
        assert!(queue.dismiss(FIRST.started_at, now + ADVANCE_GUARD));
    }

    #[test]
    fn save_stores_category_and_comment_on_its_absence_only() {
        let db = database();
        db.record_idle_start(FIRST.started_at).unwrap();
        db.record_idle_start(SECOND.started_at).unwrap();
        let untouched = answer(&db, SECOND.started_at);
        let queue = Mutex::new(two_waiting());

        save(&queue, &db, FIRST.started_at, -2, Some("lunch")).unwrap();

        assert_eq!(answer(&db, FIRST.started_at), (-2, Some("lunch".into())));
        assert_eq!(answer(&db, SECOND.started_at), untouched);
        assert_eq!(queue.lock().unwrap().state(), Some(PromptState { current: SECOND, waiting: 0 }));
    }

    #[test]
    fn a_failed_save_keeps_the_prompt() {
        let db = database();
        db.conn.lock().unwrap().execute_batch("DROP TABLE activities").unwrap();
        let queue = Mutex::new(two_waiting());

        assert!(save(&queue, &db, FIRST.started_at, -2, None).is_err());

        assert_eq!(queue.lock().unwrap().state(), Some(PromptState { current: FIRST, waiting: 1 }));
    }

    #[test]
    fn closing_the_prompt_never_quits_the_app() {
        assert_eq!(close_action(WINDOW, false), CloseAction::SkipPrompt);
        assert_eq!(close_action(WINDOW, true), CloseAction::SkipPrompt);
        assert_eq!(close_action("main", true), CloseAction::HideToTray);
        assert_eq!(close_action("main", false), CloseAction::Quit);
    }

    #[test]
    fn window_is_centred_in_the_work_area() {
        assert_eq!(placement(0.0, 0.0, 1920.0, 1040.0), Placement { width: 448.0, height: 680.0, x: 736.0, y: 164.0 });
        // A taskbar on the left shifts the work area.
        assert_eq!(placement(48.0, 0.0, 1872.0, 1080.0).x, 760.0);
    }

    #[test]
    fn window_shrinks_to_fit_a_low_screen() {
        let low = placement(0.0, 0.0, 1366.0, 600.0);
        assert_eq!((low.height, low.y), (552.0, 8.0));
    }
}
