//! From raw device audio to messages: per source a DSP thread (normalise to 16 kHz mono, VAD, segment) feeds one shared
//! backlog; one worker transcribes at a time. Wall-clock times are `anchor + shift + sample index / 16000` per stream, so a
//! segment's start and end are real times, whatever the device rate.
use crate::backlog::Backlog;
use crate::clock::now_ms;
use crate::engine::Engine;
use crate::lang;
use crate::resample::{Normalizer, TARGET_RATE};
use crate::ring::Consumer;
use crate::segment::{Segment, Segmenter, SegmenterConfig, FRAME};
use crate::vad::Vad;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tt_capture_proto::{DeviceInfo, DeviceState, Kind, Message, Source, State};

/// Voiced frames in a row before somebody counts as speaking (a click is not speech).
const ACTIVITY_FRAMES: u32 = 3;
const ACTIVITY_EVERY_MS: u64 = 1000;
/// No samples for this long is a hole in the audio (a loopback delivers nothing while nothing plays).
const GAP: Duration = Duration::from_secs(1);
/// This long of exact zeros marks a source silent.
const SILENT_SECONDS: u64 = 10;
const LAG_WINDOW_MS: u64 = 10 * 60_000;

/// Asks every thread to finish. The first reason wins.
pub struct Stop {
    flag: AtomicBool,
    reason: Mutex<Option<String>>,
    changed: Condvar,
}

impl Stop {
    pub fn new() -> Arc<Stop> {
        Arc::new(Stop { flag: AtomicBool::new(false), reason: Mutex::new(None), changed: Condvar::new() })
    }

    pub fn request(&self, reason: &str) {
        let mut r = self.reason.lock().unwrap_or_else(|e| e.into_inner());
        if r.is_none() {
            *r = Some(reason.to_string());
        }
        self.flag.store(true, Ordering::SeqCst);
        self.changed.notify_all();
    }

    pub fn is_set(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn reason(&self) -> Option<String> {
        self.reason.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Waits up to `d` for a stop request; true when one was made.
    pub fn wait(&self, d: Duration) -> bool {
        let guard = self.reason.lock().unwrap_or_else(|e| e.into_inner());
        if self.is_set() {
            return true;
        }
        let _ = self.changed.wait_timeout(guard, d);
        self.is_set()
    }
}

/// One phrase waiting for the transcription worker.
pub struct Job {
    pub source: Source,
    pub samples: Vec<f32>,
    pub start_ms: u64,
    pub end_ms: u64,
    /// When the VAD closed it: the start of the measured latency.
    pub closed_ms: u64,
}

/// A stream of device audio: one ring, one device format, one clock anchor. A device change starts a new stream.
pub struct NewStream {
    pub consumer: Consumer,
    pub rate: u32,
    pub channels: usize,
    /// Epoch ms of the first sample; `None` to take it from when the first samples arrive.
    pub anchor_ms: Option<u64>,
}

struct Queue {
    jobs: Backlog<Job>,
    /// Audio dropped since the queue was last empty, per source.
    episode_ms: [u64; 2],
    /// No more phrases will come.
    closed: bool,
}

pub struct Hub {
    out: Sender<Message>,
    pub stop: Arc<Stop>,
    pub segmenter: SegmenterConfig,
    /// Where the audio of each phrase is kept, when the user asked for it.
    pub audio_dir: Option<PathBuf>,
    audio_failed: AtomicBool,
    /// Where the audio of each stream is written (debug builds, `--dump-dir`).
    #[cfg(debug_assertions)]
    pub dump_dir: Option<PathBuf>,
    queue: Mutex<Queue>,
    wake: Condvar,
    dropped_ms: [AtomicU64; 2],
    lags: Mutex<VecDeque<(u64, u64)>>,
    devices: Mutex<[Option<DeviceInfo>; 2]>,
    devices_changed: Condvar,
    silent: [AtomicBool; 2],
    last_activity_ms: AtomicU64,
    announced: AtomicBool,
}

const SOURCES: [Source; 2] = [Source::Mic, Source::System];

const fn slot(s: Source) -> usize {
    match s {
        Source::Mic => 0,
        Source::System => 1,
    }
}

impl Hub {
    pub fn new(out: Sender<Message>, stop: Arc<Stop>, segmenter: SegmenterConfig, max_backlog_ms: u64) -> Arc<Hub> {
        Arc::new(Hub {
            out,
            stop,
            segmenter,
            audio_dir: None,
            audio_failed: AtomicBool::new(false),
            #[cfg(debug_assertions)]
            dump_dir: None,
            queue: Mutex::new(Queue { jobs: Backlog::new(max_backlog_ms), episode_ms: [0; 2], closed: false }),
            wake: Condvar::new(),
            dropped_ms: [AtomicU64::new(0), AtomicU64::new(0)],
            lags: Mutex::new(VecDeque::new()),
            devices: Mutex::new([None, None]),
            devices_changed: Condvar::new(),
            silent: [AtomicBool::new(false), AtomicBool::new(false)],
            last_activity_ms: AtomicU64::new(0),
            announced: AtomicBool::new(false),
        })
    }

    pub fn send(&self, m: Message) {
        let _ = self.out.send(m);
    }

    pub fn error(&self, code: &str, message: String) {
        self.send(Message::Error { code: code.into(), message, fatal: false });
    }

    pub fn set_device(&self, source: Source, name: String, state: DeviceState) {
        self.devices.lock().unwrap_or_else(|e| e.into_inner())[slot(source)] =
            Some(DeviceInfo { name, state, silent: false });
        self.devices_changed.notify_all();
    }

    fn set_silent(&self, source: Source, silent: bool) {
        if self.silent[slot(source)].swap(silent, Ordering::SeqCst) != silent {
            self.announce_status();
        }
    }

    /// `reopening` while any device is being reopened, else `listening`.
    pub fn overall_state(&self) -> State {
        let devices = self.devices.lock().unwrap_or_else(|e| e.into_inner());
        if devices.iter().flatten().any(|d| d.state == DeviceState::Reopening) {
            State::Reopening
        } else {
            State::Listening
        }
    }

    /// From now on device changes send a status line of their own; before that the first `listening` carries them all.
    pub fn begin_announcing(&self) {
        self.announced.store(true, Ordering::SeqCst);
    }

    pub fn announce_status(&self) {
        if self.announced.load(Ordering::SeqCst) {
            self.send(self.status(self.overall_state(), None));
        }
    }

    /// Waits until both sources have reported a first device state (open or unavailable), or `d` has passed.
    pub fn wait_devices(&self, d: Duration) {
        let guard = self.devices.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.devices_changed.wait_timeout_while(guard, d, |devs| devs.iter().any(Option::is_none));
    }

    fn add_dropped(&self, source: Source, ms: u64) {
        self.dropped_ms[slot(source)].fetch_add(ms, Ordering::Relaxed);
    }

    /// Somebody is speaking at `at_ms`: tell the host, at most once a second over both sources.
    fn note_activity(&self, source: Source, at_ms: u64) {
        let due = self
            .last_activity_ms
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |last| {
                (at_ms.saturating_sub(last) >= ACTIVITY_EVERY_MS).then_some(at_ms)
            })
            .is_ok();
        if due {
            self.send(Message::Activity { source, at_ms: at_ms as i64 });
        }
    }

    fn record_lag(&self, emitted_ms: u64, lag_ms: u64) {
        let mut l = self.lags.lock().unwrap_or_else(|e| e.into_inner());
        l.push_back((emitted_ms, lag_ms));
        while l.front().is_some_and(|(at, _)| emitted_ms.saturating_sub(*at) > LAG_WINDOW_MS) {
            l.pop_front();
        }
    }

    fn lag_p95(&self) -> Option<u64> {
        let l = self.lags.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<u64> = l.iter().map(|(_, lag)| *lag).collect();
        if v.is_empty() {
            return None;
        }
        v.sort_unstable();
        let rank = (v.len() * 95).div_ceil(100).max(1);
        Some(v[rank - 1])
    }

    pub fn status(&self, state: State, reason: Option<String>) -> Message {
        let mut devices = self.devices.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for source in SOURCES {
            if let Some(d) = &mut devices[slot(source)] {
                d.silent = d.state == DeviceState::Open && self.silent[slot(source)].load(Ordering::SeqCst);
            }
        }
        let [mic, system] = devices;
        Message::Status {
            state,
            mic,
            system,
            lag_ms_p95: self.lag_p95(),
            dropped_mic_ms: self.dropped_ms[0].load(Ordering::Relaxed),
            dropped_system_ms: self.dropped_ms[1].load(Ordering::Relaxed),
            reason,
        }
    }

    // Only for a phrase that yields text, so no audio is kept without a transcript. A failure is reported once.
    fn save_audio(&self, job: &Job) {
        let Some(dir) = &self.audio_dir else { return };
        let path = dir.join(format!("{}-{}.wav", job.start_ms, job.source.as_str()));
        if let Err(e) = write_wav(&path, &job.samples) {
            if !self.audio_failed.swap(true, Ordering::SeqCst) {
                self.error("audio_write", format!("{}: {e}", path.display()));
            }
        }
    }

    // Queue a phrase; what the cap pushes out is counted now and reported when the queue has caught up.
    fn enqueue(&self, job: Job) {
        let ms = job.end_ms.saturating_sub(job.start_ms).max(1);
        let source = job.source;
        {
            let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            for (src, ms) in q.jobs.push(job, ms, source) {
                q.episode_ms[slot(src)] += ms;
                self.add_dropped(src, ms);
            }
        }
        self.wake.notify_one();
    }

    /// No source will queue another phrase: the worker finishes what is waiting and ends.
    pub fn close(&self) {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        self.wake.notify_all();
    }

    fn next_job(&self) -> Option<Job> {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(job) = q.jobs.pop() {
                // The backlog episode ends when the worker has emptied the queue.
                if q.jobs.is_empty() {
                    for source in SOURCES {
                        let ms = std::mem::take(&mut q.episode_ms[slot(source)]);
                        if ms > 0 {
                            self.send(Message::Drop { source, reason: "backlog".into(), ms });
                        }
                    }
                }
                return Some(job);
            }
            if q.closed {
                return None;
            }
            q = self.wake.wait(q).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// The audio a `Dsp` works on (16 kHz mono), written as it goes. The header is refreshed every second, so a file stays
/// readable when the process is killed. Debug builds only.
#[cfg(debug_assertions)]
struct Dump {
    writer: hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    unflushed: usize,
}

#[cfg(debug_assertions)]
impl Dump {
    fn create(dir: &Path, source: Source) -> Result<Dump, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(format!("{}-{}.wav", now_ms(), source.as_str()));
        let spec = hound::WavSpec { channels: 1, sample_rate: TARGET_RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let writer = hound::WavWriter::create(&path, spec).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Dump { writer, unflushed: 0 })
    }

    fn write(&mut self, mono: &[f32]) {
        for s in mono {
            let _ = self.writer.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16);
        }
        self.unflushed += mono.len();
        if self.unflushed >= TARGET_RATE as usize {
            let _ = self.writer.flush();
            self.unflushed = 0;
        }
    }
}

fn write_wav(path: &Path, samples: &[f32]) -> Result<(), hound::Error> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let spec = hound::WavSpec { channels: 1, sample_rate: TARGET_RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for s in samples {
        writer.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
    }
    writer.finalize()
}

/// Turns the audio of one source into phrases. Pure: no threads, no clock.
pub struct Dsp {
    normalizer: Normalizer,
    segmenter: Segmenter,
    /// 16 kHz mono samples that do not fill a VAD frame yet.
    carry: Vec<f32>,
    voiced_run: u32,
    spoke: bool,
    #[cfg(debug_assertions)]
    dump: Option<Dump>,
}

impl Dsp {
    pub fn new(rate: u32, channels: usize, cfg: SegmenterConfig) -> Result<Dsp, String> {
        Ok(Dsp {
            normalizer: Normalizer::new(rate, channels)?,
            segmenter: Segmenter::new(cfg),
            carry: Vec::new(),
            voiced_run: 0,
            spoke: false,
            #[cfg(debug_assertions)]
            dump: None,
        })
    }

    /// Interleaved device samples in; closed segments out.
    pub fn feed(&mut self, interleaved: &[f32], vad: &mut dyn Vad) -> Vec<Segment> {
        let mono = self.normalizer.process(interleaved);
        self.frames(mono, vad)
    }

    /// Whether speech was heard since the last call.
    pub fn take_speech(&mut self) -> bool {
        std::mem::take(&mut self.spoke)
    }

    /// The end of the stream: the resampler's tail and whatever segment is open.
    pub fn finish(&mut self, vad: &mut dyn Vad) -> Vec<Segment> {
        let tail = self.normalizer.flush();
        let mut out = self.frames(tail, vad);
        out.extend(self.segmenter.flush());
        self.carry.clear();
        out
    }

    /// A hole in the audio: close what is open so a phrase never spans it.
    pub fn gap(&mut self) -> Option<Segment> {
        self.carry.clear();
        self.voiced_run = 0;
        self.segmenter.flush()
    }

    pub fn position_ms(&self) -> u64 {
        self.segmenter.position_ms()
    }

    fn frames(&mut self, mono: Vec<f32>, vad: &mut dyn Vad) -> Vec<Segment> {
        #[cfg(debug_assertions)]
        if let Some(d) = &mut self.dump {
            d.write(&mono);
        }
        self.carry.extend(mono);
        let mut out = Vec::new();
        let mut used = 0;
        while self.carry.len() - used >= FRAME {
            let frame = &self.carry[used..used + FRAME];
            let p = vad.probability(frame);
            out.extend(self.segmenter.push(frame, p));
            self.voiced_run = if self.segmenter.is_speaking() { self.voiced_run + 1 } else { 0 };
            self.spoke |= self.voiced_run >= ACTIVITY_FRAMES;
            used += FRAME;
        }
        self.carry.drain(..used);
        out
    }
}

/// The DSP thread of one source: takes streams as they open, one device change at a time. Ends on stop, or when no more
/// streams can come.
pub fn run_source(source: Source, streams: Receiver<NewStream>, mut vad: Box<dyn Vad>, hub: Arc<Hub>) {
    loop {
        match streams.recv_timeout(Duration::from_millis(100)) {
            Ok(stream) => run_stream(source, stream, vad.as_mut(), &hub),
            Err(RecvTimeoutError::Timeout) if !hub.stop.is_set() => {}
            Err(_) => break,
        }
    }
}

fn run_stream(source: Source, mut stream: NewStream, vad: &mut dyn Vad, hub: &Hub) {
    let (rate, channels) = (stream.rate, stream.channels);
    let mut dsp = match Dsp::new(rate, channels, hub.segmenter) {
        Ok(d) => d,
        Err(e) => {
            hub.error("device_unavailable", format!("{} audio could not be processed: {e}", source.as_str()));
            return;
        }
    };
    #[cfg(debug_assertions)]
    if let Some(dir) = &hub.dump_dir {
        match Dump::create(dir, source) {
            Ok(dump) => dsp.dump = Some(dump),
            Err(e) => eprintln!("tt-hear: audio dump is off for this {} stream: {e}", source.as_str()),
        }
    }
    vad.reset();
    let per_second = u64::from(rate) * channels as u64;
    // Whole frames only, so a lap in the ring never splits one: 10 ms of audio per read.
    let chunk = (rate as usize / 100).max(1) * channels;
    let mut raw: Vec<f32> = Vec::with_capacity(chunk);
    let mut anchor = stream.anchor_ms;
    let mut shift_ms = 0u64;
    let mut last_samples = Instant::now();
    let mut in_gap = false;
    let mut zeros = 0u64;
    let emit = |segments: &mut dyn Iterator<Item = Segment>, base_ms: u64| {
        for s in segments {
            let at = |sample: u64| base_ms + sample * 1000 / u64::from(TARGET_RATE);
            let (start_ms, end_ms) = (at(s.start_sample), at(s.end_sample));
            let job = Job { source, start_ms, end_ms, samples: s.samples, closed_ms: now_ms() };
            hub.enqueue(job);
        }
    };
    loop {
        if hub.stop.is_set() {
            break;
        }
        raw.clear();
        let n = stream.consumer.pop_into(&mut raw, chunk);
        if let Some(lost) = stream.consumer.take_overflow_episode() {
            let ms = lost * 1000 / per_second;
            hub.add_dropped(source, ms);
            hub.send(Message::Drop { source, reason: "overflow".into(), ms });
            emit(&mut dsp.gap().into_iter(), anchor.unwrap_or_else(now_ms) + shift_ms);
            shift_ms += ms;
        }
        if n == 0 {
            if stream.consumer.finished() {
                break;
            }
            if !in_gap && anchor.is_some() && last_samples.elapsed() > GAP {
                in_gap = true;
                emit(&mut dsp.gap().into_iter(), anchor.unwrap_or_else(now_ms) + shift_ms);
            }
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        last_samples = Instant::now();
        let first_sample_ms = || now_ms().saturating_sub(n as u64 * 1000 / per_second);
        let start = *anchor.get_or_insert_with(first_sample_ms);
        if in_gap {
            // Sample counting stood still during the hole: take the time from the wall clock again.
            in_gap = false;
            shift_ms = first_sample_ms().saturating_sub(start + dsp.position_ms());
        }
        if raw.iter().all(|&x| x == 0.0) {
            zeros += n as u64;
            if zeros >= SILENT_SECONDS * per_second {
                hub.set_silent(source, true);
            }
        } else {
            zeros = 0;
            hub.set_silent(source, false);
        }
        let segments = dsp.feed(&raw, vad);
        if dsp.take_speech() {
            hub.note_activity(source, now_ms());
        }
        emit(&mut segments.into_iter(), start + shift_ms);
    }
    // The end of the stream, or a stop: close the open phrase (AC5).
    let rest = dsp.finish(vad);
    emit(&mut rest.into_iter(), anchor.unwrap_or_else(now_ms) + shift_ms);
}

/// The single transcription worker. Ends once the hub is closed and the backlog is empty.
pub fn run_worker(mut engine: Box<dyn Engine>, hub: Arc<Hub>) {
    let mut seq = 0u64;
    while let Some(job) = hub.next_job() {
        match engine.transcribe(&job.samples) {
            Ok(t) => {
                // Nothing intelligible, only hesitation sounds, or a decoder loop: report what is left, if anything.
                let Some(text) = crate::text::clean(&t.text) else { continue };
                let lang = t.lang.filter(|l| !l.is_empty()).unwrap_or_else(|| lang::detect(&text).to_string());
                let emitted = now_ms();
                hub.record_lag(emitted, emitted.saturating_sub(job.closed_ms));
                // Before the segment: the host may delete the file as soon as it hears of it.
                hub.save_audio(&job);
                hub.send(Message::Segment {
                    kind: Kind::Speech,
                    seq,
                    source: job.source,
                    started_at_ms: job.start_ms as i64,
                    ended_at_ms: job.end_ms.max(job.start_ms) as i64,
                    text,
                    lang,
                });
                seq += 1;
            }
            Err(e) => hub.error("engine", e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vad::EnergyVad;
    use std::sync::mpsc;

    const CONFIG: SegmenterConfig = SegmenterConfig { pause_ms: 800, max_ms: 12_000, min_speech_ms: 400 };

    fn hub(cap_ms: u64) -> (Arc<Hub>, Receiver<Message>) {
        let (tx, rx) = mpsc::channel();
        (Hub::new(tx, Stop::new(), CONFIG, cap_ms), rx)
    }

    fn job(source: Source, ms: u64) -> Job {
        Job { source, samples: Vec::new(), start_ms: 0, end_ms: ms, closed_ms: 0 }
    }

    #[test]
    fn one_drop_message_per_episode() {
        let (hub, rx) = hub(10_000);
        for _ in 0..5 {
            hub.enqueue(job(Source::Mic, 4000));
        }
        assert!(rx.try_recv().is_err(), "nothing is said while the backlog is still there");
        hub.close();
        while hub.next_job().is_some() {}
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![Message::Drop { source: Source::Mic, reason: "backlog".into(), ms: 12_000 }]);
        let Message::Status { dropped_mic_ms, .. } = hub.status(State::Listening, None) else { panic!("not a status") };
        assert_eq!(dropped_mic_ms, 12_000);
    }

    #[test]
    fn activity_at_most_once_per_second() {
        let (hub, rx) = hub(10_000);
        for (source, at) in [(Source::Mic, 5_000), (Source::System, 5_400), (Source::Mic, 5_999), (Source::System, 6_000)] {
            hub.note_activity(source, at);
        }
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            vec![Message::Activity { source: Source::Mic, at_ms: 5_000 }, Message::Activity { source: Source::System, at_ms: 6_000 }]
        );
    }

    /// Answers one phrase after another from a list.
    struct Scripted(std::vec::IntoIter<Result<&'static str, &'static str>>);

    impl Engine for Scripted {
        fn transcribe(&mut self, _: &[f32]) -> Result<crate::engine::Transcript, String> {
            let text = self.0.next().expect("one answer per phrase")?;
            Ok(crate::engine::Transcript { text: text.into(), lang: None })
        }
    }

    #[test]
    fn audio_is_kept_only_for_phrases_with_text() {
        let dir = std::env::temp_dir().join(format!("tt-hear-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut hub, _rx) = hub(3_000);
        Arc::get_mut(&mut hub).unwrap().audio_dir = Some(dir.clone());
        // The first is pushed out of the backlog; then "Mm.", an engine error and a sentence.
        for start_ms in [0, 1000, 2000, 3000] {
            hub.enqueue(Job { source: Source::Mic, samples: vec![0.1; 16], start_ms, end_ms: start_ms + 1000, closed_ms: 0 });
        }
        hub.close();
        run_worker(Box::new(Scripted(vec![Ok("Mm."), Err("broken"), Ok("hello")].into_iter())), hub);
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(kept, ["3000-mic.wav"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn speech_needs_three_voiced_frames_in_a_row() {
        let mut dsp = Dsp::new(TARGET_RATE, 1, CONFIG).unwrap();
        let mut vad = EnergyVad::new(0.02);
        let loud = vec![0.4f32; FRAME];
        let quiet = vec![0.0f32; FRAME];
        for frame in [&loud, &loud, &quiet, &loud, &loud] {
            dsp.feed(frame, &mut vad);
        }
        assert!(!dsp.take_speech());
        dsp.feed(&loud, &mut vad);
        assert!(dsp.take_speech());
        assert!(!dsp.take_speech(), "reported once until heard again");
    }
}
