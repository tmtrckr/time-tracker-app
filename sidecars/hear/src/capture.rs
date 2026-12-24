//! Where the audio comes from: `cpal` (WASAPI with loopback on Windows, CoreAudio with a process tap on macOS,
//! PulseAudio or PipeWire's pulse server on Linux, where the system sound is the default sink's monitor), or WAV files for
//! tests and the bench. The audio callback only converts into an overwrite ring; everything else happens elsewhere.
use crate::clock::now_ms;
use crate::device::{DeviceApi, DeviceEvent, Supervisor, Watchdog};
use crate::pipeline::{Hub, NewStream};
use crate::ring::{AudioRing, Producer};
use crate::sys;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, DeviceId, ErrorKind, SampleFormat, Stream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tt_capture_proto::{DeviceEntry, DeviceList, DeviceState, Source};

/// Audio the ring keeps for a consumer that falls behind.
const RING_SECONDS: usize = 60;
const TICK: Duration = Duration::from_millis(50);

/// Replays one WAV file as if it were a device: a stream of its own rate and channel count, anchored at now. With `realtime`
/// it delivers at the file's own speed (the bench); without, as fast as the pipeline takes it.
pub fn feed_wav(source: Source, path: PathBuf, realtime: bool, hub: Arc<Hub>, streams: Sender<NewStream>) -> Result<(), String> {
    let mut reader = hound::WavReader::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = reader.spec();
    let (rate, channels) = (spec.sample_rate, usize::from(spec.channels));
    let (mut producer, consumer) = AudioRing::with_capacity(rate as usize * channels * RING_SECONDS);
    streams
        .send(NewStream { consumer, rate, channels, anchor_ms: Some(now_ms()) })
        .map_err(|_| "the pipeline is gone".to_string())?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    hub.set_device(source, format!("file {name}"), DeviceState::Open);

    let samples: Box<dyn Iterator<Item = f32> + '_> = match spec.sample_format {
        hound::SampleFormat::Float => Box::new(reader.samples::<f32>().map_while(Result::ok)),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample.max(1) - 1)) as f32;
            Box::new(reader.samples::<i32>().map_while(Result::ok).map(move |s| s as f32 * scale))
        }
    };
    let chunk = (rate as usize / 10).max(1) * channels;
    let start = Instant::now();
    let mut sent = 0u64;
    let mut samples = samples.peekable();
    let mut buf = Vec::with_capacity(chunk);
    while samples.peek().is_some() && !hub.stop.is_set() {
        buf.clear();
        buf.extend(samples.by_ref().take(chunk));
        let frames = (buf.len() / channels) as u64;
        buf.truncate(frames as usize * channels);
        if realtime {
            let due = start + Duration::from_millis((sent + frames) * 1000 / u64::from(rate));
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        } else {
            while producer.queued() > producer.capacity() / 2 && !hub.stop.is_set() {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        producer.push(&buf);
        sent += frames;
    }
    Ok(())
}

/// What the stream's callbacks tell the capture thread.
#[derive(Default)]
struct Signals {
    callbacks: AtomicU64,
    failed: AtomicBool,
}

struct Open {
    /// Dropping it stops the callbacks and with them the ring's producer.
    _stream: Stream,
    name: String,
    signals: Arc<Signals>,
}

/// The devices of one source. `selected` is the id the user chose; there is no silent switch to another device.
struct CpalApi {
    host: cpal::Host,
    selected: Option<String>,
    streams: Sender<NewStream>,
    open: Option<Open>,
    /// Why the last open failed.
    failure: Option<String>,
}

fn id_string(device: &Device) -> Option<String> {
    device.id().ok().map(|id| id.to_string())
}

fn name_of(device: &Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_string())
}

impl CpalApi {
    fn device(&self, id: &str) -> Option<Device> {
        self.host.device_by_id(&id.parse::<DeviceId>().ok()?)
    }

    /// The device that records `source` when the endpoint is `id`: on Linux the sound output is read from its monitor.
    fn capture_device(&self, source: Source, id: &str) -> Option<Device> {
        if cfg!(target_os = "linux") && source == Source::System {
            let sink = id.parse::<DeviceId>().ok()?;
            let monitor = format!("{}.monitor", sink.id());
            return self.host.input_devices().ok()?.find(|d| d.id().is_ok_and(|i| i.id() == monitor));
        }
        self.device(id)
    }

    fn start(&mut self, source: Source, device: &Device) -> Result<(), String> {
        // A render device has no input format of its own: capturing its output format is what turns it into a loopback.
        let supported = device
            .default_input_config()
            .or_else(|_| device.default_output_config())
            .map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let config = supported.config();
        let (rate, channels) = (config.sample_rate, usize::from(config.channels));
        let (mut producer, consumer) = AudioRing::with_capacity(rate as usize * channels * RING_SECONDS);
        let signals = Arc::new(Signals::default());
        let (data_signals, error_signals) = (signals.clone(), signals.clone());

        // Convert sample by sample into the ring: no allocation, lock or log on the audio thread.
        fn push<T: cpal::SizedSample>(producer: &mut Producer, data: &cpal::Data)
        where
            f32: cpal::FromSample<T>,
        {
            if let Some(samples) = data.as_slice::<T>() {
                producer.push_iter(samples.iter().map(|&s| s.to_sample::<f32>()));
            }
        }
        let convert: fn(&mut Producer, &cpal::Data) = match format {
            SampleFormat::F32 => push::<f32>,
            SampleFormat::I16 => push::<i16>,
            SampleFormat::I32 => push::<i32>,
            SampleFormat::U16 => push::<u16>,
            other => return Err(format!("unsupported sample format {other}")),
        };
        let stream = device
            .build_input_stream_raw(
                config,
                format,
                move |data, _| {
                    convert(&mut producer, data);
                    data_signals.callbacks.fetch_add(1, Ordering::Relaxed);
                },
                move |error| match error.kind() {
                    // The stream keeps running after these.
                    ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
                    _ => error_signals.failed.store(true, Ordering::SeqCst),
                },
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self.streams
            .send(NewStream { consumer, rate, channels, anchor_ms: None })
            .map_err(|_| "the pipeline is gone".to_string())?;
        let name = name_of(device).unwrap_or_else(|| source.as_str().to_string());
        self.open = Some(Open { _stream: stream, name, signals });
        Ok(())
    }
}

impl DeviceApi for CpalApi {
    fn default_id(&mut self, source: Source) -> Option<String> {
        let id = match &self.selected {
            Some(id) => id.clone(),
            None => {
                let device = match source {
                    Source::Mic => self.host.default_input_device(),
                    Source::System => self.host.default_output_device(),
                };
                id_string(&device?)?
            }
        };
        // Only the presence of the chosen device (and, for Linux, of the monitor) needs checking.
        let present = if cfg!(target_os = "linux") && source == Source::System {
            self.capture_device(source, &id).is_some()
        } else {
            self.selected.is_none() || self.device(&id).is_some()
        };
        present.then_some(id)
    }

    fn open(&mut self, source: Source, id: &str) -> Result<(), String> {
        self.open = None;
        let device = self.capture_device(source, id).ok_or_else(|| "the device is gone".to_string())?;
        self.start(source, &device).inspect_err(|e| self.failure = Some(e.clone()))
    }
}

fn run(source: Source, selected: Option<String>, hub: Arc<Hub>, streams: Sender<NewStream>) {
    sys::boost_thread();
    let mut api = CpalApi { host: cpal::default_host(), selected, streams, open: None, failure: None };
    let mut supervisor = Supervisor::new(source);
    let mut watchdog = None;
    let t0 = Instant::now();
    while !hub.stop.is_set() {
        let now = t0.elapsed().as_millis() as u64;
        if let Some(event) = supervisor.tick(&mut api, now) {
            match event {
                DeviceEvent::Opened(_) => {
                    // Loopback is silent by design while nothing plays: only the microphone is watched.
                    watchdog = (source == Source::Mic).then(|| Watchdog::opened(now));
                    let name = api.open.as_ref().map_or_else(String::new, |o| o.name.clone());
                    hub.set_device(source, name, DeviceState::Open);
                }
                DeviceEvent::Reopening => {
                    let name = api.open.take().map_or_else(String::new, |o| o.name);
                    watchdog = None;
                    hub.set_device(source, name, DeviceState::Reopening);
                }
                DeviceEvent::Unavailable => {
                    api.open = None;
                    watchdog = None;
                    hub.set_device(source, "no device".into(), DeviceState::Unavailable);
                    let what = if source == Source::Mic { "microphone" } else { "sound output" };
                    let why = api.failure.take().map_or_else(String::new, |e| format!(" ({e})"));
                    hub.error("device_unavailable", format!("no {what} can be captured{why}; trying again"));
                }
            }
            hub.announce_status();
        }
        if let Some(open) = &api.open {
            let stalled = watchdog.as_mut().is_some_and(|w| w.stalled(open.signals.callbacks.load(Ordering::Relaxed), now));
            if open.signals.failed.swap(false, Ordering::SeqCst) || stalled {
                eprintln!("tt-hear: {} stream {}; reopening", source.as_str(), if stalled { "stalled" } else { "failed" });
                supervisor.invalidated();
            }
        }
        std::thread::sleep(TICK);
    }
}

/// The capture thread of one source.
pub fn spawn(source: Source, selected: Option<String>, hub: Arc<Hub>, streams: Sender<NewStream>) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name(format!("capture-{}", source.as_str()))
        .spawn(move || run(source, selected, hub, streams))
}

/// The devices the user can choose from.
pub fn list_devices() -> Result<DeviceList, String> {
    fn entries(devices: impl Iterator<Item = Device>) -> Vec<DeviceEntry> {
        devices.filter_map(|d| Some(DeviceEntry { id: id_string(&d)?, name: name_of(&d)? })).collect()
    }
    let host = cpal::default_host();
    Ok(DeviceList {
        inputs: entries(host.input_devices().map_err(|e| e.to_string())?),
        outputs: entries(host.output_devices().map_err(|e| e.to_string())?),
    })
}
