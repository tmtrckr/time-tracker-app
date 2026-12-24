//! Runs the capture sidecar: spawn, ready timeout, restart with backoff, stop. Std threads only; a sidecar that crashes,
//! hangs or talks nonsense never takes the app down.

use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tt_capture_proto::{decode, DecodeError, Message, STOP_LINE};

/// How often a waiting supervisor looks at its timers.
const TICK: Duration = Duration::from_millis(50);
/// A sidecar that stayed ready this long starts over with a fresh set of retries.
const STABLE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct SidecarSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub ready_timeout: Duration,
    pub backoff: Vec<Duration>,
    /// How long a stopped sidecar may take to transcribe what it has heard.
    pub drain_grace: Duration,
    /// How long it gets instead when the app cannot wait (`hurry`).
    pub stop_grace: Duration,
    /// Set when the app is quitting.
    pub hurry: Arc<AtomicBool>,
}

impl SidecarSpec {
    pub fn new(program: PathBuf, args: Vec<String>) -> Self {
        SidecarSpec {
            program,
            args,
            ready_timeout: Duration::from_secs(60),
            backoff: [1, 2, 4].map(Duration::from_secs).to_vec(),
            drain_grace: Duration::from_secs(30),
            stop_grace: Duration::from_millis(1800),
            hurry: Arc::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorError {
    Spawn(String),
    /// The system cannot load the sidecar at all.
    Unsupported(String),
    ReadyTimeout,
    Crashed { attempts: u32 },
    Fatal { code: String, message: String },
    BadVersion(u64),
}

impl SupervisorError {
    pub fn code(&self) -> &str {
        match self {
            SupervisorError::Spawn(_) => "sidecar_spawn",
            SupervisorError::Unsupported(_) => "sidecar_unsupported",
            SupervisorError::ReadyTimeout => "ready_timeout",
            SupervisorError::Crashed { .. } => "sidecar_crashed",
            SupervisorError::Fatal { code, .. } => code,
            SupervisorError::BadVersion(_) => "bad_protocol_version",
        }
    }
}

impl fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SupervisorError::Spawn(e) => write!(f, "could not start the speech engine: {e}"),
            SupervisorError::Unsupported(e) => write!(f, "the speech engine cannot run on this system: {e}"),
            SupervisorError::ReadyTimeout => f.write_str("the speech engine did not become ready in time"),
            SupervisorError::Crashed { attempts } => write!(f, "the speech engine stopped {attempts} times; gave up"),
            SupervisorError::Fatal { message, .. } => f.write_str(message),
            SupervisorError::BadVersion(v) => write!(f, "the speech engine speaks protocol version {v}, which this app does not"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Message(Message),
    Starting { attempt: u32 },
    Backoff(Duration),
    /// Lines that could not be read so far.
    Malformed(u64),
    Failed(SupervisorError),
    Stopped,
}

/// A running supervisor. Dropping it stops the sidecar.
pub struct Handle {
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Handle {
    /// Asks the sidecar to stop and waits until it is gone (at most `drain_grace`, or `stop_grace` once `hurry` is set,
    /// then it is killed). Must not be called from the event callback.
    pub fn stop(mut self) {
        self.finish();
    }

    fn finish(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.finish();
    }
}

pub fn start(spec: SidecarSpec, on_event: impl Fn(Event) + Send + 'static) -> Handle {
    let (stop, stopped) = mpsc::channel();
    let thread = thread::spawn(move || run(&spec, &stopped, &on_event));
    Handle { stop, thread: Some(thread) }
}

enum End {
    Stopped,
    /// Worth another try.
    Retry { ready_for: Option<Duration>, timed_out: bool },
    Fail(SupervisorError),
}

fn run(spec: &SidecarSpec, stop: &Receiver<()>, on_event: &impl Fn(Event)) {
    let mut failures = 0;
    let mut malformed = 0;
    loop {
        on_event(Event::Starting { attempt: failures + 1 });
        let timed_out = match attempt(spec, stop, on_event, &mut malformed) {
            End::Stopped => break,
            End::Fail(error) => return on_event(Event::Failed(error)),
            End::Retry { ready_for, timed_out } => {
                if ready_for.is_some_and(|d| d >= STABLE) {
                    failures = 0;
                }
                timed_out
            }
        };
        let Some(&wait) = spec.backoff.get(failures as usize) else {
            let error = if timed_out { SupervisorError::ReadyTimeout } else { SupervisorError::Crashed { attempts: failures + 1 } };
            return on_event(Event::Failed(error));
        };
        failures += 1;
        on_event(Event::Backoff(wait));
        if stop.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
            break;
        }
    }
    on_event(Event::Stopped);
}

/// Exit statuses that mean the loader never got to `main`.
fn loader_failure(status: ExitStatus) -> bool {
    match status.code() {
        // STATUS_DLL_NOT_FOUND, STATUS_ENTRYPOINT_NOT_FOUND, STATUS_INVALID_IMAGE_FORMAT.
        Some(code) if cfg!(windows) => matches!(code as u32, 0xC000_0135 | 0xC000_0139 | 0xC000_007B),
        // What ld.so exits with when a library or symbol version is missing.
        Some(code) => code == 127,
        None => false,
    }
}

fn spawn(spec: &SidecarSpec) -> std::io::Result<Child> {
    let mut command = Command::new(&spec.program);
    command.args(&spec.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()
}

/// Lines of `pipe`, until it closes or nobody listens.
fn lines(pipe: impl Read + Send + 'static, mut sink: impl FnMut(&str) -> bool + Send + 'static) {
    thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut line = Vec::new();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {
                    if !sink(String::from_utf8_lossy(&line).trim_end()) {
                        return;
                    }
                }
            }
        }
    });
}

/// Kills the child if it is still there and returns how it ended.
fn reap(child: &mut Child) -> Option<ExitStatus> {
    let _ = child.kill();
    child.wait().ok()
}

fn attempt(spec: &SidecarSpec, stop: &Receiver<()>, on_event: &impl Fn(Event), malformed: &mut u64) -> End {
    let mut child = match spawn(spec) {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return End::Fail(SupervisorError::Spawn(e.to_string())),
        Err(e) => return End::Fail(SupervisorError::Unsupported(e.to_string())),
    };
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        lines(out, move |line| tx.send(line.to_string()).is_ok());
    }
    if let Some(err) = child.stderr.take() {
        lines(err, |line| {
            eprintln!("{line}");
            true
        });
    }

    let spawned = Instant::now();
    let mut ready: Option<Instant> = None;
    let mut heard = false;
    let mut deadline: Option<Instant> = None; // set once a stop was asked for
    let mut hurried = false;
    // Held open after the stop line: closing it tells the sidecar to give up on what it still has to transcribe.
    let mut stdin = child.stdin.take();
    loop {
        if deadline.is_none() && !matches!(stop.try_recv(), Err(TryRecvError::Empty)) {
            deadline = Some(Instant::now() + spec.drain_grace);
            if let Some(stdin) = &mut stdin {
                // A sidecar that already exited, or that does not read, is dealt with by the deadline.
                let _ = stdin.write_all(STOP_LINE.as_bytes());
            }
        }
        if !hurried && deadline.is_some() && spec.hurry.load(Ordering::SeqCst) {
            hurried = true;
            stdin = None;
            deadline = deadline.map(|at| at.min(Instant::now() + spec.stop_grace));
        }
        match deadline {
            Some(at) if Instant::now() >= at => {
                reap(&mut child);
                return End::Stopped;
            }
            None if ready.is_none() && spawned.elapsed() >= spec.ready_timeout => {
                reap(&mut child);
                return End::Retry { ready_for: None, timed_out: true };
            }
            _ => {}
        }
        match rx.recv_timeout(TICK) {
            Ok(line) => {
                heard = true;
                match decode(&line) {
                    Ok(message) => {
                        let fatal = match &message {
                            Message::Error { code, message, fatal: true } => {
                                Some(SupervisorError::Fatal { code: code.clone(), message: message.clone() })
                            }
                            _ => None,
                        };
                        if matches!(message, Message::Ready { .. }) {
                            ready = Some(Instant::now());
                        }
                        on_event(Event::Message(message));
                        if let Some(error) = fatal {
                            reap(&mut child);
                            return End::Fail(error);
                        }
                    }
                    Err(DecodeError::UnknownVersion(v)) => {
                        reap(&mut child);
                        return End::Fail(SupervisorError::BadVersion(v));
                    }
                    Err(e @ DecodeError::Malformed(_)) => {
                        *malformed += 1;
                        eprintln!("capture sidecar: {e}");
                        on_event(Event::Malformed(*malformed));
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // stdout closed: the sidecar is ending.
            Err(RecvTimeoutError::Disconnected) => {
                let until = Instant::now() + spec.stop_grace;
                let status = loop {
                    match child.try_wait() {
                        Ok(Some(status)) => break Some(status),
                        Ok(None) if Instant::now() < until => thread::sleep(TICK),
                        _ => break reap(&mut child),
                    }
                };
                if deadline.is_some() {
                    return End::Stopped;
                }
                if let Some(status) = status.filter(|s| !heard && loader_failure(*s)) {
                    return End::Fail(SupervisorError::Unsupported(status.to_string()));
                }
                return End::Retry { ready_for: ready.map(|at| at.elapsed()), timed_out: false };
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use tt_capture_proto::{encode, Source};

    /// `fake_hear` is a backend example, built by `cargo test` next to the test binary's directory.
    pub(in crate::capture) fn fake_spec(script: &str) -> SidecarSpec {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let exe = std::env::current_exe().unwrap();
        let name = format!("fake_hear{}", std::env::consts::EXE_SUFFIX);
        // Where the test binary sits under `target/debug` depends on the cargo version.
        let program = exe.ancestors().map(|dir| dir.join("examples").join(&name)).find(|p| p.is_file()).expect("fake_hear is built");
        let path = std::env::temp_dir().join(format!("tt-fake-{}-{}.jsonl", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        std::fs::write(&path, script).unwrap();
        SidecarSpec {
            ready_timeout: Duration::from_secs(20),
            backoff: vec![Duration::from_millis(10); 2],
            ..SidecarSpec::new(program, vec!["--script".into(), path.to_string_lossy().into_owned()])
        }
    }

    pub(in crate::capture) fn ready() -> String {
        encode(&Message::Ready { engine: "null".into(), model_id: "m".into() })
    }

    fn collect(spec: SidecarSpec) -> (Handle, Receiver<Event>) {
        let (tx, rx) = mpsc::channel();
        let handle = start(spec, move |e| {
            let _ = tx.send(e);
        });
        (handle, rx)
    }

    /// Every event up to and including the failure.
    fn until_failed(rx: &Receiver<Event>) -> (Vec<Event>, SupervisorError) {
        let mut seen = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_secs(30)).expect("supervisor reports a failure") {
                Event::Failed(error) => return (seen, error),
                event => seen.push(event),
            }
        }
    }

    #[test]
    fn ready_timeout() {
        let spec = SidecarSpec { ready_timeout: Duration::from_millis(200), backoff: Vec::new(), ..fake_spec("#sleep 30000\n") };
        let (_handle, rx) = collect(spec);
        assert_eq!(until_failed(&rx).1, SupervisorError::ReadyTimeout);
    }

    #[test]
    fn backoff_then_typed_failure() {
        let (_handle, rx) = collect(fake_spec("#exit 3\n"));
        let (seen, error) = until_failed(&rx);
        assert_eq!(error, SupervisorError::Crashed { attempts: 3 });
        assert_eq!(seen.iter().filter(|e| matches!(e, Event::Backoff(_))).count(), 2);
    }

    #[test]
    fn fatal_error_is_not_retried() {
        let line = encode(&Message::Error { code: "model_load".into(), message: "bad".into(), fatal: true });
        let (_handle, rx) = collect(fake_spec(&format!("{line}#exit 1\n")));
        let (seen, error) = until_failed(&rx);
        assert_eq!(error, SupervisorError::Fatal { code: "model_load".into(), message: "bad".into() });
        assert!(!seen.iter().any(|e| matches!(e, Event::Backoff(_))));
    }

    #[test]
    fn unknown_version_rejected() {
        let (_handle, rx) = collect(fake_spec("{\"v\":9,\"type\":\"ready\"}\n#wait-stop\n"));
        assert_eq!(until_failed(&rx).1, SupervisorError::BadVersion(9));
    }

    #[test]
    fn malformed_lines_counted() {
        let activity = encode(&Message::Activity { source: Source::Mic, at_ms: 5 });
        let (handle, rx) = collect(fake_spec(&format!("garbage\n{{\"v\":1}}\n{activity}#wait-stop\n")));
        let mut count = 0;
        loop {
            match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
                Event::Malformed(n) => count = n,
                Event::Message(Message::Activity { .. }) => break,
                _ => {}
            }
        }
        assert_eq!(count, 2);
        handle.stop();
        assert_eq!(rx.try_iter().last(), Some(Event::Stopped));
    }

    #[test]
    fn quitting_cuts_the_drain_short() {
        let spec = fake_spec(&format!("#ignore-stop\n{}#sleep 30000\n", ready()));
        let spec = SidecarSpec { drain_grace: Duration::from_secs(20), stop_grace: Duration::from_millis(300), ..spec };
        let hurry = Arc::clone(&spec.hurry);
        let (handle, rx) = collect(spec);
        while !matches!(rx.recv_timeout(Duration::from_secs(30)).unwrap(), Event::Message(Message::Ready { .. })) {}
        let asked = Instant::now();
        hurry.store(true, Ordering::SeqCst);
        handle.stop();
        assert!(asked.elapsed() < Duration::from_secs(2), "{:?}", asked.elapsed());
    }

    #[test]
    fn stop_kills_hung_sidecar_within_grace() {
        let spec = fake_spec(&format!("#ignore-stop\n{}#sleep 30000\n", ready()));
        let spec = SidecarSpec { drain_grace: Duration::from_millis(300), ..spec };
        let (handle, rx) = collect(spec);
        while !matches!(rx.recv_timeout(Duration::from_secs(30)).unwrap(), Event::Message(Message::Ready { .. })) {}
        let asked = Instant::now();
        handle.stop();
        assert!(asked.elapsed() < Duration::from_secs(2), "{:?}", asked.elapsed());
    }
}
