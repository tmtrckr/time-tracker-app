//! tt-hear: reads the stop line (or EOF) on stdin, writes `tt-capture-proto` v1 on stdout, logs on stderr.
use std::io::{BufRead, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tt_capture_proto::{encode, is_stop, DeviceState, Message, Source, State};
use tt_hear::capture;
use tt_hear::cli::{self, Args, EngineKind, Parsed, VadKind};
use tt_hear::engine::{self, LoadError};
use tt_hear::pipeline::{run_source, run_worker, Hub, NewStream, Stop};
use tt_hear::segment::SegmenterConfig;
use tt_hear::sys;
use tt_hear::vad::{ensure_model, EnergyVad, SileroVad, Vad};

/// Audio that may wait for transcription before the oldest is dropped. Held in memory only: about 38 MB when full.
const MAX_BACKLOG_MS: u64 = 10 * 60_000;
const STATUS_EVERY: Duration = Duration::from_secs(10);
/// Once the host is gone the process leaves by this deadline whatever a thread is still doing (AC9: within 2 s).
const HARD_EXIT: Duration = Duration::from_millis(1500);
/// Energy VAD level for the tests' tones (their amplitude is 0.4).
const ENERGY_RMS: f32 = 0.02;

fn main() {
    std::process::exit(run());
}

fn write_line(m: &Message) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(encode(m).as_bytes())?;
    out.flush()
}

// One writer owns stdout, so lines never interleave. It ends when every sender is gone. When stdout is gone the host is
// gone: stop.
fn spawn_writer(rx: Receiver<Message>, stop: Arc<Stop>, abandon: Arc<Stop>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        for m in rx {
            if write_line(&m).is_err() {
                stop.request("stdout closed");
                abandon.request("stdout closed");
            }
        }
    })
}

// A stop line ends listening; what was already heard is still transcribed for as long as the host keeps stdin open.
// The host going away (`abandon`) leaves no one to tell, so that ends the process.
fn watch_stdin(stop: Arc<Stop>, abandon: Arc<Stop>) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            match line {
                Ok(l) if is_stop(&l) => stop.request("stop"),
                Ok(_) => {}
                Err(_) => break,
            }
        }
        stop.request("stdin closed"); // the host is gone, however it died
        abandon.request("stdin closed");
    });
}

fn watch_parent(pid: u32, stop: Arc<Stop>, abandon: Arc<Stop>) {
    std::thread::spawn(move || {
        let watch = sys::ParentWatch::new(pid);
        while !abandon.wait(Duration::from_secs(1)) {
            if watch.gone() {
                stop.request("parent exited");
                abandon.request("parent exited");
            }
        }
    });
}

// Whatever the threads are doing, the process does not outlive its host.
fn watch_deadline(abandon: Arc<Stop>) {
    std::thread::spawn(move || {
        while !abandon.wait(Duration::from_secs(3600)) {}
        std::thread::sleep(HARD_EXIT);
        std::process::exit(0);
    });
}

fn make_vad(args: &Args) -> Result<Box<dyn Vad>, String> {
    Ok(match args.vad {
        VadKind::Silero => Box::new(SileroVad::new(&ensure_model(args.vad_model.as_deref())?)?),
        VadKind::Energy => Box::new(EnergyVad::new(ENERGY_RMS)),
    })
}

/// The threads that feed the pipeline and those that segment it.
#[derive(Default)]
struct Sources {
    feeders: Vec<JoinHandle<()>>,
    dsps: Vec<JoinHandle<()>>,
}

fn start_sources(args: &Args, hub: &Arc<Hub>) -> Result<Sources, String> {
    let mut sources = Sources::default();
    for source in [Source::Mic, Source::System] {
        let (tx, rx): (Sender<NewStream>, Receiver<NewStream>) = mpsc::channel();
        let vad = make_vad(args)?;
        let h = hub.clone();
        sources.dsps.push(std::thread::spawn(move || run_source(source, rx, vad, h)));
        if args.input_wav.is_empty() {
            let selected = match source {
                Source::Mic => args.mic_device.clone(),
                Source::System => args.system_device.clone(),
            };
            sources.feeders.push(capture::spawn(source, selected, hub.clone(), tx).map_err(|e| e.to_string())?);
        } else if let Some((_, path)) = args.input_wav.iter().find(|(s, _)| *s == source) {
            let (path, realtime, h) = (path.clone(), args.realtime, hub.clone());
            sources.feeders.push(std::thread::spawn(move || {
                if let Err(e) = capture::feed_wav(source, path, realtime, h.clone(), tx) {
                    h.set_device(source, "unreadable input file".into(), DeviceState::Unavailable);
                    h.error("device_unavailable", e);
                }
            }));
        } else {
            hub.set_device(source, "no input file".into(), DeviceState::Unavailable);
        }
    }
    Ok(sources)
}

fn fatal(tx: &Sender<Message>, code: &str, message: String) {
    eprintln!("tt-hear: {code}: {message}");
    let _ = tx.send(Message::Error { code: code.into(), message, fatal: true });
}

fn listen(args: &Args, out: &Sender<Message>, stop: &Arc<Stop>) -> i32 {
    let boot = |state| Message::Status {
        state,
        mic: None,
        system: None,
        lag_ms_p95: None,
        dropped_mic_ms: 0,
        dropped_system_ms: 0,
        reason: None,
    };
    let _ = out.send(boot(State::Starting));
    let _ = out.send(boot(State::LoadingModel));

    let load_start = Instant::now();
    if args.engine != EngineKind::Null || args.vad == VadKind::Silero {
        if let Err(e) = engine::limit_threads(args.threads) {
            fatal(out, "model_load", format!("ONNX Runtime could not start: {e}"));
            return 1;
        }
    }
    let mut engine = match engine::load(args.engine, args.model_dir.as_deref(), &args.lang) {
        Ok(e) => e,
        Err(LoadError::Missing(m)) => {
            fatal(out, "model_missing", m);
            return 1;
        }
        Err(LoadError::Failed(m)) => {
            fatal(out, "model_load", m);
            return 1;
        }
    };
    // `ready` comes only once the first phrase would be as fast as the rest.
    engine.warm_up();
    eprintln!("tt-hear: model loaded and warmed up in {} ms", load_start.elapsed().as_millis());

    let segmenter = SegmenterConfig { pause_ms: args.pause_ms, max_ms: args.max_segment_ms, min_speech_ms: args.min_speech_ms };
    let mut hub = Hub::new(out.clone(), stop.clone(), segmenter, MAX_BACKLOG_MS);
    if let Some(hub) = Arc::get_mut(&mut hub) {
        hub.audio_dir = args.audio_dir.clone();
        #[cfg(debug_assertions)]
        {
            hub.dump_dir = args.dump_dir.clone();
        }
    }
    let _ = out.send(Message::Ready { engine: args.engine.as_str().into(), model_id: args.model_id.clone() });

    let worker_hub = hub.clone();
    let worker = std::thread::spawn(move || run_worker(engine, worker_hub));
    let sources = match start_sources(args, &hub) {
        Ok(s) => s,
        Err(e) => {
            fatal(out, "internal", e);
            stop.request("startup failed");
            hub.close();
            return 1;
        }
    };
    hub.wait_devices(Duration::from_millis(1500));
    hub.send(hub.status(hub.overall_state(), None));
    hub.begin_announcing();

    // Devices are listened to until a stop; replayed files run out.
    let replay = !args.input_wav.is_empty();
    let mut last_status = Instant::now();
    while !stop.wait(Duration::from_millis(100)) {
        if replay && sources.dsps.iter().all(JoinHandle::is_finished) {
            break;
        }
        if last_status.elapsed() >= STATUS_EVERY {
            last_status = Instant::now();
            hub.send(hub.status(hub.overall_state(), None));
        }
    }
    if stop.is_set() {
        hub.send(hub.status(State::Stopping, stop.reason()));
    }
    for t in sources.feeders.into_iter().chain(sources.dsps) {
        let _ = t.join();
    }
    // Transcribe what is waiting; the host bounds how long it waits for this.
    hub.close();
    let _ = worker.join();
    0
}

fn run() -> i32 {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(Parsed::Run(a)) => *a,
        Ok(Parsed::Help) => {
            println!("{}", cli::USAGE);
            return 0;
        }
        Err(e) => {
            let _ = write_line(&Message::Error { code: "internal".into(), message: format!("bad arguments: {e}"), fatal: true });
            eprintln!("tt-hear: bad arguments: {e}\n{}", cli::USAGE);
            return 2;
        }
    };
    if args.list_devices {
        return match capture::list_devices() {
            Ok(list) => {
                println!("{}", serde_json::to_string(&list).expect("a device list serialises"));
                0
            }
            Err(e) => {
                eprintln!("tt-hear: audio devices could not be listed: {e}");
                1
            }
        };
    }
    // A thread that panics must not leave a sidecar that looks alive and hears nothing: say so and leave; the host restarts it.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("tt-hear: panic: {info}");
        let _ = write_line(&Message::Error { code: "internal".into(), message: format!("panic: {info}"), fatal: false });
        std::process::exit(101);
    }));

    // Before any thread starts, so that all of them inherit it.
    sys::lower_priority();
    sys::limit_cpus(args.threads);

    let (out_tx, out_rx) = mpsc::channel::<Message>();
    let stop = Stop::new();
    let abandon = Stop::new();
    let writer = spawn_writer(out_rx, stop.clone(), abandon.clone());
    watch_stdin(stop.clone(), abandon.clone());
    watch_deadline(abandon.clone());
    if let Some(pid) = args.parent_pid {
        watch_parent(pid, stop.clone(), abandon);
    }
    let code = listen(&args, &out_tx, &stop);
    // Every thread that held the hub has been joined, so this was the last sender: let the writer finish what is queued.
    drop(out_tx);
    let _ = writer.join();
    code
}
