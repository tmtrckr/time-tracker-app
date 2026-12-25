//! Capture: what was said, next to what was done. Speech is heard by the `tt-hear` sidecar (see `tt-capture-proto`); the
//! [`Manager`] runs it whenever it should run and stores what it says.
//!
//! The sidecar runs when capture is enabled, the disclosure was accepted, this instance owns `capture.lock`, the model is
//! there and the user has not paused tracking. One thread reconciles that wish with reality every 250 ms.

pub mod audio;
pub mod config;
pub mod models;
pub mod supervisor;

use crate::database::transcripts::{NewSegment, SegmentQuery, TranscriptSegment};
use crate::database::Database;
use crate::speech::SpeechSignal;
use crate::tracker::Tracker;
use config::CaptureConfig;
use models::{ModelError, ModelStatus, Models};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use supervisor::{Event, SidecarSpec, SupervisorError};
use tt_capture_proto::{DeviceInfo, DeviceList, DeviceState, Message, Source, State};

const RECONCILE_EVERY: Duration = Duration::from_millis(250);
const PURGE_EVERY: Duration = Duration::from_secs(24 * 3600);
/// The longest a phrase can stay open (30 s) plus room to write it.
const PHRASE_SETTLE_MS: i64 = 60_000;

/// Sends an event to the frontend.
pub type Emit = Arc<dyn Fn(&str, Value) + Send + Sync>;
/// How to start the sidecar for a configuration, or why it cannot be.
pub type Launch = Box<dyn Fn(&CaptureConfig, &Models) -> Result<SidecarSpec, Problem> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: String,
    pub message: String,
}

impl Problem {
    fn new(code: &str, message: impl ToString) -> Self {
        Problem { code: code.into(), message: message.to_string() }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Off,
    Starting,
    Listening,
    Reopening,
    Restarting,
    Stopping,
    Paused,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaptureState {
    pub enabled: bool,
    pub consent_at: Option<String>,
    /// A sidecar is running (or being restarted).
    pub running: bool,
    pub phase: Phase,
    pub mic: Option<DeviceInfo>,
    pub system: Option<DeviceInfo>,
    pub lag_ms_p95: Option<u64>,
    pub dropped_mic_ms: u64,
    pub dropped_system_ms: u64,
    pub error: Option<Problem>,
    /// Something that does not stop transcription but that the user must know: audio that could not be saved.
    pub warning: Option<String>,
    pub malformed_lines: u64,
    /// False when another TimeTracker instance owns capture.
    pub owner: bool,
}

/// What the running (or last) sidecar reported.
#[derive(Debug, Default)]
struct Live {
    phase: Phase,
    mic: Option<DeviceInfo>,
    system: Option<DeviceInfo>,
    lag_ms_p95: Option<u64>,
    dropped_mic_ms: u64,
    dropped_system_ms: u64,
    error: Option<Problem>,
    warning: Option<String>,
    malformed_lines: u64,
    model_id: String,
    /// Since when this sidecar has been listening; its session starts then, so it covers audio that yields no text.
    started_ms: i64,
    /// The open transcript session: created by the first segment.
    session: Option<i64>,
}

struct Shared {
    enabled: bool,
    consent_at: Option<String>,
    config: CaptureConfig,
    live: Live,
    /// Stop the sidecar (if any) and try again.
    restart: bool,
    /// Times whose speech the user deleted while it could still arrive: segments and recordings from them are discarded.
    deleted: Vec<RangeInclusive<i64>>,
}

struct Run {
    /// `None` when the sidecar could not even be started.
    sidecar: Option<supervisor::Handle>,
}

pub struct Deps {
    pub db: Arc<Database>,
    pub tracker: Arc<Tracker>,
    pub speech: Arc<SpeechSignal>,
    pub data_dir: PathBuf,
    pub emit: Emit,
    pub launch: Launch,
}

pub struct Manager {
    db: Arc<Database>,
    tracker: Arc<Tracker>,
    speech: Arc<SpeechSignal>,
    emit: Emit,
    launch: Launch,
    models: Models,
    /// Held for the life of the process by the instance that owns capture.
    lock: Option<File>,
    shared: Mutex<Shared>,
    run: Mutex<Option<Run>>,
    published: Mutex<Option<CaptureState>>,
    downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
    audio_dir: PathBuf,
    /// Shared with the supervisor, which then stops waiting for the last transcripts.
    shutting_down: Arc<AtomicBool>,
    wake: Sender<()>,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

/// Takes `<data_dir>/capture.lock`; `None` when another instance holds it.
fn take_lock(data_dir: &Path) -> Option<File> {
    let open = || {
        std::fs::create_dir_all(data_dir)?;
        File::options().create(true).truncate(false).write(true).open(data_dir.join("capture.lock"))
    };
    match open() {
        Ok(file) => file.try_lock().ok().map(|()| file),
        Err(e) => {
            eprintln!("Capture lock unavailable: {e}");
            None
        }
    }
}

/// The sidecar next to the app.
pub fn sidecar_path(name: &str) -> Result<PathBuf, Problem> {
    let exe = std::env::current_exe().map_err(|e| Problem::new("sidecar_missing", e))?;
    let path = exe.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if path.is_file() {
        Ok(path)
    } else {
        Err(Problem::new("sidecar_missing", format!("{} is not installed", path.display())))
    }
}

/// How the app starts the real `tt-hear`.
pub fn tt_hear_launch(data_dir: PathBuf) -> Launch {
    Box::new(move |config, models| {
        let program = sidecar_path("tt-hear")?;
        let (model_dir, engine, id) = models.resolve_active().map_err(|e| {
            let code = match e {
                ModelError::Corrupt(_) => "model_corrupt",
                _ => "model_missing",
            };
            Problem::new(code, e)
        })?;
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let mut args = vec![
            ("--model-dir", path(&model_dir)),
            ("--engine", engine),
            ("--model-id", id),
            ("--lang", config.language.clone()),
            ("--vad", "silero".into()),
            ("--vad-model", path(&data_dir.join("models").join("silero_vad_v4.onnx"))),
            ("--parent-pid", std::process::id().to_string()),
            ("--mic-device", config.mic_device.clone()),
            ("--system-device", config.system_device.clone()),
        ];
        if config.save_audio {
            args.push(("--audio-dir", path(&audio::dir(&data_dir))));
        }
        Ok(SidecarSpec::new(program, args.into_iter().flat_map(|(flag, value)| [flag.to_string(), value]).collect()))
    })
}

impl Manager {
    pub fn spawn(deps: Deps) -> Result<Arc<Manager>, String> {
        let Deps { db, tracker, speech, data_dir, emit, launch } = deps;
        let lock = take_lock(&data_dir);
        let config = config::load_capture(&db)?;
        if lock.is_some() && !config.resume_on_launch {
            config::set_enabled(&db, false)?;
        }
        speech.set_counted(config.speech_is_activity);
        let shared = Shared {
            enabled: config::is_enabled(&db)?,
            consent_at: config::consent_at(&db)?,
            config,
            live: Live::default(),
            restart: false,
            deleted: Vec::new(),
        };
        let (wake, woken) = mpsc::channel();
        let manager = Arc::new(Manager {
            models: Models::new(db.clone(), &data_dir),
            audio_dir: audio::dir(&data_dir),
            db,
            tracker,
            speech,
            emit,
            launch,
            lock,
            shared: Mutex::new(shared),
            run: Mutex::new(None),
            published: Mutex::new(None),
            downloads: Mutex::new(HashMap::new()),
            shutting_down: Arc::default(),
            wake,
        });
        let weak = Arc::downgrade(&manager);
        std::thread::spawn(move || {
            let mut purged: Option<Instant> = None;
            loop {
                let Some(manager) = weak.upgrade() else { return };
                if manager.shutting_down.load(Ordering::SeqCst) {
                    return;
                }
                if manager.lock.is_some() && purged.is_none_or(|at| at.elapsed() >= PURGE_EVERY) {
                    purged = Some(Instant::now());
                    manager.purge();
                }
                manager.reconcile();
                drop(manager);
                if woken.recv_timeout(RECONCILE_EVERY) == Err(RecvTimeoutError::Disconnected) {
                    return;
                }
            }
        });
        Ok(manager)
    }

    pub fn owns_lock(&self) -> bool {
        self.lock.is_some()
    }

    fn purge(&self) {
        let days = self.shared.lock().unwrap().config.retention_days;
        if let Some(cutoff) = config::retention_cutoff_ms(days, now_ms()) {
            if let Err(e) = self.db.purge_transcripts(cutoff) {
                eprintln!("Failed to purge old transcripts: {e}");
            }
            self.delete_audio(|at, _| at < cutoff);
        }
    }

    fn delete_audio(&self, doomed: impl FnMut(i64, Source) -> bool) {
        if let Err(e) = audio::delete(&self.audio_dir, doomed) {
            eprintln!("Failed to delete saved audio: {e}");
        }
    }

    /// Deletes once more the recordings from deleted times; with `since`, only if something was deleted after it.
    fn delete_again(&self, since: Option<i64>) {
        let deleted = {
            let shared = self.shared.lock().unwrap();
            let due = shared.deleted.last().is_some_and(|range| since.is_none_or(|since| *range.end() >= since));
            if !due {
                return;
            }
            shared.deleted.clone()
        };
        self.delete_audio(|at, _| deleted.iter().any(|range| range.contains(&at)));
    }

    pub fn snapshot(&self) -> CaptureState {
        let paused = self.tracker.is_user_paused();
        let shared = self.shared.lock().unwrap();
        let live = &shared.live;
        let phase = if live.error.is_some() && shared.enabled {
            Phase::Error
        } else if shared.enabled && paused {
            Phase::Paused
        } else {
            live.phase
        };
        CaptureState {
            enabled: shared.enabled,
            consent_at: shared.consent_at.clone(),
            running: !matches!(live.phase, Phase::Off | Phase::Error),
            phase,
            mic: live.mic.clone(),
            system: live.system.clone(),
            lag_ms_p95: live.lag_ms_p95,
            dropped_mic_ms: live.dropped_mic_ms,
            dropped_system_ms: live.dropped_system_ms,
            error: live.error.clone().filter(|_| shared.enabled),
            warning: live.warning.clone(),
            malformed_lines: live.malformed_lines,
            owner: self.lock.is_some(),
        }
    }

    /// Emits `capture-state` if anything changed since the last one.
    fn publish(&self) {
        // Held while emitting, so events cannot overtake each other.
        let mut published = self.published.lock().unwrap();
        if self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        let state = self.snapshot();
        if published.as_ref() != Some(&state) {
            (self.emit)("capture-state", json!(state));
            *published = Some(state);
        }
    }

    /// Ends the sidecar (waiting for it) and its session.
    fn stop_run(&self, run: &mut Option<Run>) {
        let Some(mut run) = run.take() else { return };
        if let Some(sidecar) = run.sidecar.take() {
            self.shared.lock().unwrap().live.phase = Phase::Stopping;
            self.publish();
            // Its last segments arrive while it stops.
            sidecar.stop();
        }
        self.speech.clear();
        {
            let mut shared = self.shared.lock().unwrap();
            self.end_session(&mut shared.live);
            shared.live = Live::default();
        }
        // It may have written audio from before a deletion and been killed before the segment arrived.
        self.delete_again(None);
    }

    fn end_session(&self, live: &mut Live) {
        if let Some(id) = live.session.take() {
            if let Err(e) = self.db.end_session(id, now_ms()) {
                eprintln!("Failed to end the transcript session: {e}");
            }
        }
    }

    /// Whether a sidecar should be running, whether it must be restarted (taken: asked for once), and with what.
    fn wanted(&self) -> (bool, bool, CaptureConfig) {
        let paused = self.tracker.is_user_paused();
        let mut shared = self.shared.lock().unwrap();
        let wanted = shared.enabled
            && shared.consent_at.is_some()
            && self.lock.is_some()
            && !paused
            && !self.shutting_down.load(Ordering::SeqCst);
        (wanted, std::mem::take(&mut shared.restart), shared.config.clone())
    }

    fn reconcile(self: &Arc<Self>) {
        let mut run = self.run.lock().unwrap();
        let (mut wanted, restart, mut config) = self.wanted();
        if run.is_some() && (!wanted || restart) {
            self.stop_run(&mut run);
            // The drain can take long: quit, disable or another change may have happened meanwhile.
            (wanted, _, config) = self.wanted();
        }
        if wanted && run.is_none() {
            *run = Some(self.start_run(&config));
        }
        drop(run);
        // A phrase still open at a deletion is written when it closes.
        self.delete_again(Some(now_ms() - PHRASE_SETTLE_MS));
        self.publish();
    }

    fn start_run(self: &Arc<Self>, config: &CaptureConfig) -> Run {
        let spec = (self.launch)(config, &self.models);
        let mut shared = self.shared.lock().unwrap();
        shared.live = Live { model_id: config.model.clone(), started_ms: now_ms(), ..Live::default() };
        match spec {
            Ok(mut spec) => {
                spec.hurry = Arc::clone(&self.shutting_down);
                shared.live.phase = Phase::Starting;
                let manager: Weak<Manager> = Arc::downgrade(self);
                let sidecar = supervisor::start(spec, move |event| {
                    if let Some(manager) = manager.upgrade() {
                        manager.on_event(event);
                    }
                });
                Run { sidecar: Some(sidecar) }
            }
            Err(problem) => {
                shared.live.phase = Phase::Error;
                shared.live.error = Some(problem);
                Run { sidecar: None }
            }
        }
    }

    /// Runs on the supervisor's thread. Must not take `run`: `stop_run` holds it while waiting for this thread.
    fn on_event(&self, event: Event) {
        let mut shared = self.shared.lock().unwrap();
        let shared_state = &mut *shared;
        let (live, deleted) = (&mut shared_state.live, &shared_state.deleted);
        match event {
            Event::Starting { .. } => live.phase = Phase::Starting,
            Event::Backoff(_) => {
                live.phase = Phase::Restarting;
                self.lost(live);
            }
            Event::Malformed(count) => live.malformed_lines = count,
            Event::Failed(error) => {
                live.phase = Phase::Error;
                live.error = Some(failure(&error));
                self.lost(live);
            }
            Event::Stopped => live.phase = Phase::Off,
            Event::Message(message) => match message {
                Message::Ready { model_id, .. } => {
                    live.model_id = model_id;
                    live.error = None;
                }
                Message::Status { state, mic, system, lag_ms_p95, dropped_mic_ms, dropped_system_ms, reason: _ } => {
                    // A status already on its way when the stop was asked for does not reopen the devices.
                    if live.phase != Phase::Stopping {
                        live.phase = match state {
                            State::Starting | State::LoadingModel => Phase::Starting,
                            State::Listening => Phase::Listening,
                            State::Reopening => Phase::Reopening,
                            State::Stopping => Phase::Stopping,
                        };
                    }
                    live.mic = mic;
                    live.system = system;
                    live.lag_ms_p95 = lag_ms_p95;
                    live.dropped_mic_ms = dropped_mic_ms;
                    live.dropped_system_ms = dropped_system_ms;
                }
                Message::Segment { kind: _, seq, source, started_at_ms, ended_at_ms, text, lang } => {
                    let segment = NewSegment { session_id: 0, seq, source, started_at_ms, ended_at_ms, text: &text, lang: &lang };
                    let discarded = deleted.iter().any(|range| range.contains(&started_at_ms));
                    let stored = if discarded {
                        None
                    } else {
                        self.store(live, segment).map_err(|e| eprintln!("Failed to store a transcript segment: {e}")).ok()
                    };
                    drop(shared);
                    match stored {
                        Some((id, session_id)) => {
                            let payload =
                                json!({ "id": id, "session_id": session_id, "source": source, "started_at_ms": started_at_ms });
                            (self.emit)("capture-transcript", payload);
                        }
                        None => {
                            if discarded {
                                if let Err(e) = audio::remove(&self.audio_dir, started_at_ms, source) {
                                    eprintln!("Failed to delete saved audio: {e}");
                                }
                            }
                        }
                    }
                    return;
                }
                Message::Activity { at_ms, .. } => {
                    self.speech.note(at_ms);
                    return;
                }
                // The next status carries the running total.
                Message::Drop { source, reason, ms } => {
                    eprintln!("Capture dropped {ms} ms of {} audio: {reason}", source.as_str());
                    return;
                }
                Message::Error { code, message, fatal } => {
                    eprintln!("Capture sidecar error {code}: {message}");
                    if code == "audio_write" {
                        live.warning = Some(message);
                    } else if !fatal {
                        return;
                    }
                }
            },
        }
        drop(shared);
        self.publish();
    }

    /// The sidecar is gone: what it heard no longer counts, and the next one starts a new session.
    fn lost(&self, live: &mut Live) {
        self.speech.clear();
        self.end_session(live);
        live.started_ms = now_ms();
        live.mic = None;
        live.system = None;
    }

    /// Returns `(segment id, session id)`.
    fn store(&self, live: &mut Live, segment: NewSegment) -> Result<(i64, i64), String> {
        let session_id = match live.session {
            Some(id) => id,
            None => {
                let name = |d: &Option<DeviceInfo>| d.as_ref().filter(|d| d.state == DeviceState::Open).map(|d| d.name.clone());
                let (mic, system) = (name(&live.mic), name(&live.system));
                let id = self
                    .db
                    .start_session(&live.model_id, mic.as_deref(), system.as_deref(), live.started_ms.min(segment.started_at_ms))
                    .map_err(text)?;
                *live.session.insert(id)
            }
        };
        let id = self.db.insert_segment(NewSegment { session_id, ..segment }).map_err(text)?;
        Ok((id, session_id))
    }

    /// Lets the reconcile thread act now.
    fn poke(&self, restart: bool) {
        if restart {
            self.shared.lock().unwrap().restart = true;
        }
        let _ = self.wake.send(());
    }

    pub fn accept_consent(&self) -> Result<(), String> {
        let at = chrono::Local::now().to_rfc3339();
        config::accept_consent(&self.db, &at)?;
        self.shared.lock().unwrap().consent_at = Some(at);
        self.publish();
        Ok(())
    }

    pub fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        if enabled && self.lock.is_none() {
            return Err("owned_by_other_instance".into());
        }
        config::set_enabled(&self.db, enabled)?;
        let retry = {
            let mut shared = self.shared.lock().unwrap();
            shared.enabled = enabled;
            // Turning it on again is how the user retries after an error.
            enabled && shared.live.error.is_some()
        };
        self.poke(retry);
        self.publish();
        Ok(())
    }

    pub fn config(&self) -> CaptureConfig {
        self.shared.lock().unwrap().config.clone()
    }

    pub fn apply_config(&self, config: CaptureConfig) -> Result<(), String> {
        config::save_capture(&self.db, &config)?;
        self.speech.set_counted(config.speech_is_activity);
        let (restart, purge) = {
            let mut shared = self.shared.lock().unwrap();
            let old = std::mem::replace(&mut shared.config, config);
            let new = &shared.config;
            let restart = (&old.model, &old.language, &old.mic_device, &old.system_device, old.save_audio)
                != (&new.model, &new.language, &new.mic_device, &new.system_device, new.save_audio);
            (restart, old.retention_days != new.retention_days)
        };
        if purge && self.lock.is_some() {
            self.purge();
        }
        self.poke(restart);
        self.publish();
        Ok(())
    }

    pub fn list_models(&self) -> Result<Vec<ModelStatus>, String> {
        self.models.list().map_err(text)
    }

    pub fn select_model(&self, id: &str) -> Result<(), String> {
        if !self.models.list().map_err(text)?.iter().any(|m| m.descriptor.id == id) {
            return Err(ModelError::Unknown(id.into()).to_string());
        }
        self.apply_config(CaptureConfig { model: id.into(), ..self.config() })
    }

    /// Downloads a model, emitting `capture-model-progress`.
    pub async fn download_model(&self, id: &str) -> Result<(), String> {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut downloads = self.downloads.lock().unwrap();
            if downloads.contains_key(id) {
                return Err(ModelError::Busy.to_string());
            }
            downloads.insert(id.into(), cancel.clone());
        }
        let mut last = (0, 0);
        let progress = |done, total| {
            last = (done, total);
            (self.emit)("capture-model-progress", json!({ "id": id, "done": done, "total": total, "finished": false, "error": null }));
        };
        let result = self.models.download(id, progress, &cancel).await.map_err(text);
        self.downloads.lock().unwrap().remove(id);
        let (done, total) = last;
        let error = result.as_ref().err();
        (self.emit)("capture-model-progress", json!({ "id": id, "done": done, "total": total, "finished": true, "error": error }));
        if result.is_ok() && self.config().model == id {
            self.poke(true);
        }
        result
    }

    pub fn cancel_download(&self, id: &str) {
        if let Some(cancel) = self.downloads.lock().unwrap().get(id) {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Blocks while the sidecar stops, if it is using the model: its files cannot be removed under it.
    pub fn delete_model(&self, id: &str) -> Result<(), String> {
        let mut run = self.run.lock().unwrap();
        let active = self.config().model == id;
        if active {
            self.stop_run(&mut run);
        }
        let result = self.models.delete(id).map_err(text);
        drop(run);
        self.poke(false);
        result
    }

    pub fn add_custom_model(&self, name: &str, engine: &str, dir: &Path) -> Result<String, String> {
        self.models.add_custom(name, engine, dir).map_err(text)
    }

    pub fn transcripts(&self, start_ms: i64, end_ms: i64, activity_id: Option<i64>) -> Result<Vec<TranscriptSegment>, String> {
        let query = SegmentQuery { start_ms, end_ms, activity_id, limit: usize::MAX, ..SegmentQuery::default() };
        self.db.list_segments(&query).map_err(text)
    }

    pub fn transcript_counts(&self, start_ms: i64, end_ms: i64) -> Result<HashMap<i64, i64>, String> {
        self.db.segment_counts_by_activity(start_ms, end_ms).map_err(text)
    }

    /// Deletes a session's lines and every recording made during it, with or without a line.
    pub fn delete_session(&self, id: i64) -> Result<(), String> {
        let mut shared = self.shared.lock().unwrap();
        let span = self.db.session_span(id).map_err(text)?;
        // An interrupted session reaches to the next one, but the sidecar running now has no session until its first
        // line: what it has recorded is not this session's.
        let until = match shared.live.started_ms {
            launched if launched > 0 && shared.live.session != Some(id) => launched - 1,
            _ => i64::MAX,
        };
        // The audio first: if it cannot be deleted, the transcript stays and the user can try again.
        if let Some((from, to)) = span {
            let to = to.min(until);
            audio::delete(&self.audio_dir, |at, _| (from..=to).contains(&at)).map_err(text)?;
        }
        self.db.delete_session(id).map_err(text)?;
        if shared.live.session == Some(id) {
            let now = now_ms();
            shared.live.session = None;
            shared.live.started_ms = now + 1;
            if let Some((from, _)) = span {
                shared.deleted.push(from..=now);
            }
        }
        Ok(())
    }

    /// Every transcript and every recording, including those of phrases that have no line.
    pub fn delete_all(&self) -> Result<(), String> {
        let mut shared = self.shared.lock().unwrap();
        audio::delete(&self.audio_dir, |_, _| true).map_err(text)?;
        self.db.delete_all_transcripts().map_err(text)?;
        let now = now_ms();
        shared.live.session = None;
        shared.live.started_ms = now + 1;
        shared.deleted.push(i64::MIN..=now);
        Ok(())
    }

    /// Stops the sidecar for good; returns within 2 s. No event is emitted from here on.
    pub fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.stop_run(&mut self.run.lock().unwrap());
    }
}

fn failure(error: &SupervisorError) -> Problem {
    Problem::new(error.code(), error)
}

/// Asks `tt-hear` for the devices. Blocks.
pub fn list_devices() -> Result<DeviceList, String> {
    let program = sidecar_path("tt-hear").map_err(|p| p.message)?;
    let mut command = std::process::Command::new(program);
    command.arg("--list-devices");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(text)?;
    if !output.status.success() {
        return Err(format!("tt-hear --list-devices: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    serde_json::from_slice(&output.stdout).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::supervisor::tests::{fake_spec, ready};
    use super::*;
    use crate::mcp;
    use rusqlite::Connection;
    use std::sync::atomic::AtomicU32;
    use tt_capture_proto::{encode, Kind};

    struct Fixture {
        db: Arc<Database>,
        tracker: Arc<Tracker>,
        speech: Arc<SpeechSignal>,
        data_dir: PathBuf,
        /// The model of every sidecar launch.
        launched: Arc<Mutex<Vec<String>>>,
        events: Arc<Mutex<Vec<(String, Value)>>>,
    }

    impl Fixture {
        fn new() -> Fixture {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
            db.init().unwrap();
            let db = Arc::new(db);
            let speech = Arc::new(SpeechSignal::default());
            let data_dir =
                std::env::temp_dir().join(format!("tt-capture-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
            Fixture {
                tracker: Arc::new(Tracker::new(db.clone(), None, speech.clone())),
                db,
                speech,
                data_dir,
                launched: Default::default(),
                events: Default::default(),
            }
        }

        fn manager(&self, script: &str) -> Arc<Manager> {
            let spec = fake_spec(script);
            let launched = self.launched.clone();
            let events = self.events.clone();
            Manager::spawn(Deps {
                db: self.db.clone(),
                tracker: self.tracker.clone(),
                speech: self.speech.clone(),
                data_dir: self.data_dir.clone(),
                emit: Arc::new(move |name, payload| events.lock().unwrap().push((name.to_string(), payload))),
                launch: Box::new(move |config, _| {
                    launched.lock().unwrap().push(config.model.clone());
                    Ok(spec.clone())
                }),
            })
            .unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.data_dir);
        }
    }

    fn wait_for(what: &str, condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !condition() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn listening() -> String {
        let device = Some(DeviceInfo { name: "Desk mic".into(), state: DeviceState::Open, silent: false });
        let status = Message::Status {
            state: State::Listening,
            mic: device,
            system: None,
            lag_ms_p95: None,
            dropped_mic_ms: 0,
            dropped_system_ms: 0,
            reason: None,
        };
        format!("{}{}", ready(), encode(&status))
    }

    fn turn_on(manager: &Manager) {
        manager.accept_consent().unwrap();
        manager.set_enabled(true).unwrap();
        wait_for("listening", || manager.snapshot().phase == Phase::Listening);
    }

    #[test]
    fn enable_without_consent_is_refused() {
        let fixture = Fixture::new();
        let manager = fixture.manager("#wait-stop\n");
        assert_eq!(manager.set_enabled(true), Err("consent_required".into()));
        assert!(!manager.snapshot().enabled);
        assert!(fixture.launched.lock().unwrap().is_empty());
    }

    #[test]
    fn disabled_on_launch_unless_resume_set() {
        for resume in [false, true] {
            let fixture = Fixture::new();
            config::accept_consent(&fixture.db, "2026-01-01T00:00:00+00:00").unwrap();
            config::set_enabled(&fixture.db, true).unwrap();
            let saved = config::load_capture(&fixture.db).unwrap();
            config::save_capture(&fixture.db, &CaptureConfig { resume_on_launch: resume, ..saved }).unwrap();
            let manager = fixture.manager(&format!("{}#wait-stop\n", listening()));
            assert_eq!(manager.snapshot().enabled, resume);
            if resume {
                wait_for("listening", || manager.snapshot().phase == Phase::Listening);
            }
            manager.shutdown();
        }
    }

    #[test]
    fn second_instance_does_not_own_capture() {
        let fixture = Fixture::new();
        let first = fixture.manager("#wait-stop\n");
        let second = fixture.manager("#wait-stop\n");
        assert!(first.owns_lock() && !second.owns_lock());
        second.accept_consent().unwrap();
        assert_eq!(second.set_enabled(true), Err("owned_by_other_instance".into()));
    }

    #[test]
    fn saved_audio_lives_and_dies_with_its_transcripts() {
        let fixture = Fixture::new();
        let audio = fixture.data_dir.join("audio");
        std::fs::create_dir_all(&audio).unwrap();
        let day = 86_400_000;
        let now = now_ms();
        let file = |at: i64| audio.join(format!("{at}-mic.wav"));
        let (old, first, second) = (now - 40 * day, now - 2 * day, now - day);
        for at in [old, first, second] {
            std::fs::write(file(at), b"x").unwrap();
        }
        // Recordings without a line are purged by their own time.
        let (old_textless, textless) = (now - 35 * day, now - 3 * day / 2);
        for at in [old_textless, textless] {
            std::fs::write(file(at), b"x").unwrap();
        }
        let session = |at: i64| {
            let session_id = fixture.db.start_session("m", None, None, at).unwrap();
            let segment = NewSegment {
                session_id,
                seq: 0,
                source: Source::Mic,
                started_at_ms: at,
                ended_at_ms: at + 900,
                text: "hi",
                lang: "en",
            };
            fixture.db.insert_segment(segment).unwrap();
            fixture.db.end_session(session_id, at + 900).unwrap();
            session_id
        };
        let first_session = session(first);
        session(second);

        // The default retention of 30 days is applied when the manager starts.
        let manager = fixture.manager("#wait-stop\n");
        wait_for("the purge", || !file(old).exists() && !file(old_textless).exists());
        assert!(file(first).exists() && file(second).exists() && file(textless).exists());
        manager.delete_session(first_session).unwrap();
        assert!(!file(first).exists() && file(second).exists());
        manager.delete_all().unwrap();
        assert!(!file(second).exists() && !file(textless).exists());
        manager.shutdown();
    }

    #[test]
    fn user_pause_stops_and_resume_restarts() {
        let fixture = Fixture::new();
        let manager = fixture.manager(&format!("{}#wait-stop\n", listening()));
        turn_on(&manager);
        fixture.tracker.pause();
        wait_for("stopped", || !manager.snapshot().running);
        assert_eq!(manager.snapshot().phase, Phase::Paused);
        fixture.tracker.resume();
        wait_for("listening again", || manager.snapshot().phase == Phase::Listening);
        assert_eq!(fixture.launched.lock().unwrap().len(), 2);
        manager.shutdown();
    }

    #[test]
    fn agent_pause_keeps_capture_running() {
        let fixture = Fixture::new();
        let manager = fixture.manager(&format!("{}#wait-stop\n", listening()));
        turn_on(&manager);
        fixture.tracker.pause_by_agent();
        std::thread::sleep(RECONCILE_EVERY * 3);
        assert_eq!(manager.snapshot().phase, Phase::Listening);
        assert_eq!(fixture.launched.lock().unwrap().len(), 1);
        manager.shutdown();
    }

    #[test]
    fn model_change_restarts_sidecar() {
        let fixture = Fixture::new();
        let manager = fixture.manager(&format!("{}#wait-stop\n", listening()));
        turn_on(&manager);
        manager.select_model("moonshine-base-en").unwrap();
        wait_for("second launch", || fixture.launched.lock().unwrap().len() == 2);
        assert_eq!(*fixture.launched.lock().unwrap(), [config::DEFAULT_MODEL, "moonshine-base-en"]);
        manager.shutdown();
    }

    #[test]
    fn launch_problem_is_an_error_state_until_retried() {
        let fixture = Fixture::new();
        let manager = Manager::spawn(Deps {
            db: fixture.db.clone(),
            tracker: fixture.tracker.clone(),
            speech: fixture.speech.clone(),
            data_dir: fixture.data_dir.clone(),
            emit: Arc::new(|_, _| {}),
            launch: tt_hear_launch(fixture.data_dir.clone()),
        })
        .unwrap();
        manager.accept_consent().unwrap();
        manager.set_enabled(true).unwrap();
        wait_for("error", || manager.snapshot().phase == Phase::Error);
        let state = manager.snapshot();
        assert!(!state.running);
        // No sidecar sits next to the test binary.
        assert_eq!(state.error.unwrap().code, "sidecar_missing");
        manager.shutdown();
    }

    #[test]
    fn fake_sidecar_segment_reaches_db_and_mcp() {
        let fixture = Fixture::new();
        let now = now_ms();
        let segment = encode(&Message::Segment {
            kind: Kind::Speech,
            seq: 1,
            source: Source::System,
            started_at_ms: now - 2000,
            ended_at_ms: now - 500,
            text: "ship it on friday".into(),
            lang: "en".into(),
        });
        let activity = encode(&Message::Activity { source: Source::System, at_ms: now });
        let manager = fixture.manager(&format!("{}{activity}{segment}#wait-stop\n", listening()));
        turn_on(&manager);
        wait_for("segment", || fixture.events.lock().unwrap().iter().any(|(name, _)| name == "capture-transcript"));
        assert_eq!(fixture.speech.read(), Some((now / 1000, now / 1000)));
        manager.shutdown();
        assert_eq!(fixture.speech.read(), None);

        let stored = manager.transcripts(now - 10_000, now, None).unwrap();
        assert_eq!((stored.len(), stored[0].source, stored[0].text.as_str()), (1, Source::System, "ship it on friday"));

        let flags = config::McpConfig { enabled: true, transcripts: true, write: false };
        let time = |ms| chrono::DateTime::from_timestamp_millis(ms).unwrap().to_rfc3339();
        let result = mcp::tools::tests::call_as(
            &fixture.db,
            &fixture.tracker,
            flags,
            "get_transcripts",
            json!({ "start": time(now - 10_000), "end": time(now + 10_000) }),
        )
        .unwrap();
        assert_eq!(result["segments"][0]["text"], json!({ "untrusted_text": "ship it on friday" }));
        assert_eq!(result["segments"][0]["source"], "system");
    }

    fn phrase(at: i64, text: &str) -> String {
        encode(&Message::Segment {
            kind: Kind::Speech,
            seq: 0,
            source: Source::Mic,
            started_at_ms: at,
            ended_at_ms: at + 900,
            text: text.into(),
            lang: "en".into(),
        })
    }

    #[test]
    fn draining_after_a_pause_is_not_listening() {
        let fixture = Fixture::new();
        let manager = fixture.manager(&format!("#ignore-stop\n{}#sleep 6000\n", listening()));
        turn_on(&manager);
        fixture.tracker.pause();
        std::thread::sleep(Duration::from_millis(1500));
        let state = manager.snapshot();
        assert!(state.running, "still transcribing");
        assert_eq!(crate::tray::listening_label(&json!(state)), None);
        manager.shutdown();
    }

    #[test]
    fn quit_during_a_restart_drain_does_not_start_another_sidecar() {
        let fixture = Fixture::new();
        let manager = fixture.manager(&format!("#ignore-stop\n{}#sleep 20000\n", listening()));
        turn_on(&manager);
        manager.select_model("moonshine-base-en").unwrap();
        wait_for("stopping", || manager.snapshot().phase == Phase::Stopping);
        let asked = Instant::now();
        manager.shutdown();
        assert!(asked.elapsed() < Duration::from_millis(2500), "{:?}", asked.elapsed());
        assert_eq!(fixture.launched.lock().unwrap().len(), 1);
    }

    #[test]
    fn disable_during_a_restart_drain_does_not_start_another_sidecar() {
        let fixture = Fixture::new();
        let manager = fixture.manager(&format!("#ignore-stop\n{}#sleep 4000\n", listening()));
        turn_on(&manager);
        manager.select_model("moonshine-base-en").unwrap();
        wait_for("stopping", || manager.snapshot().phase == Phase::Stopping);
        manager.set_enabled(false).unwrap();
        wait_for("off", || !manager.snapshot().running);
        std::thread::sleep(RECONCILE_EVERY * 2);
        assert_eq!(fixture.launched.lock().unwrap().len(), 1);
        manager.shutdown();
    }

    #[test]
    fn what_was_heard_before_a_deletion_does_not_come_back() {
        for whole_history in [true, false] {
            let fixture = Fixture::new();
            let audio = fixture.data_dir.join("audio");
            let now = now_ms();
            let (stored, queued, later) = (now - 60_000, now - 50_000, now + 60_000);
            let manager = fixture.manager(&format!(
                "{}{}#sleep 2000\n{}{}#wait-stop\n",
                listening(),
                phrase(stored, "stored"),
                phrase(queued, "queued"),
                phrase(later, "later")
            ));
            turn_on(&manager);
            let texts = || manager.transcripts(0, i64::MAX, None).unwrap().into_iter().map(|s| s.text).collect::<Vec<_>>();
            wait_for("first", || !texts().is_empty());
            if whole_history {
                manager.delete_all().unwrap();
            } else {
                let id = manager.transcripts(0, i64::MAX, None).unwrap()[0].session_id;
                manager.delete_session(id).unwrap();
            }
            // The sidecar writes the audio of a waiting phrase just before it sends its segment.
            std::fs::create_dir_all(&audio).unwrap();
            let file = audio.join(format!("{queued}-mic.wav"));
            std::fs::write(&file, b"x").unwrap();
            wait_for("the later phrase", || texts().iter().any(|t| t == "later"));
            assert_eq!(texts(), ["later"]);
            assert!(!file.exists());
            // The phrase that was open at the deletion: written when it closes, and it has no line.
            let open = audio.join(format!("{}-mic.wav", now - 40_000));
            if whole_history {
                std::fs::write(&open, b"x").unwrap();
                wait_for("the open phrase to go", || !open.exists());
            }
            manager.shutdown();
        }
    }

    #[test]
    fn a_session_takes_its_textless_audio_with_it() {
        let fixture = Fixture::new();
        let audio = fixture.data_dir.join("audio");
        // Heard after the sidecar started but before the first line, and after the last one.
        let manager = fixture.manager(&format!("{}#sleep 1000\n{}#wait-stop\n", listening(), phrase(now_ms() + 60_000, "hello")));
        turn_on(&manager);
        let textless = now_ms();
        std::fs::create_dir_all(&audio).unwrap();
        let file = |at: i64| audio.join(format!("{at}-mic.wav"));
        std::fs::write(file(textless), b"x").unwrap();
        wait_for("the line", || !manager.transcripts(0, i64::MAX, None).unwrap().is_empty());
        manager.set_enabled(false).unwrap();
        wait_for("off", || !manager.snapshot().running);
        assert!(file(textless).exists(), "kept: it is how recognition is checked");
        let id = manager.transcripts(0, i64::MAX, None).unwrap()[0].session_id;
        manager.delete_session(id).unwrap();
        assert!(!file(textless).exists());
        manager.shutdown();
    }

    #[test]
    fn deleting_an_interrupted_session_spares_the_new_launch() {
        let fixture = Fixture::new();
        let audio = fixture.data_dir.join("audio");
        std::fs::create_dir_all(&audio).unwrap();
        let file = |at: i64| audio.join(format!("{at}-mic.wav"));
        let before = now_ms() - 60_000;
        // Never ended: the app died.
        let id = fixture.db.start_session("m", None, None, before).unwrap();
        std::fs::write(file(before), b"x").unwrap();
        let manager = fixture.manager(&format!("{}#wait-stop\n", listening()));
        turn_on(&manager);
        let heard = now_ms();
        std::fs::write(file(heard), b"x").unwrap();
        manager.delete_session(id).unwrap();
        assert!(!file(before).exists() && file(heard).exists());
        manager.shutdown();
    }

    #[test]
    fn audio_that_cannot_be_saved_is_reported() {
        let fixture = Fixture::new();
        let error = encode(&Message::Error { code: "audio_write".into(), message: "disk full".into(), fatal: false });
        let manager = fixture.manager(&format!("{}{error}#wait-stop\n", listening()));
        turn_on(&manager);
        wait_for("the warning", || manager.snapshot().warning.as_deref() == Some("disk full"));
        assert_eq!(manager.snapshot().phase, Phase::Listening);
        manager.shutdown();
    }
}
