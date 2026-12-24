//! The sidecar's command line. `--input-wav` and `--realtime` are for tests and the latency bench. Debug builds also take
//! `--dump-dir`, to find out why a phrase was misheard; release builds cannot write audio at all (AC4).
use std::path::PathBuf;
use tt_capture_proto::{Source, MODEL_ENGINES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    Parakeet,
    Moonshine,
    SenseVoice,
    Null,
}

impl EngineKind {
    pub fn parse(name: &str) -> Option<EngineKind> {
        match name {
            "parakeet" => Some(EngineKind::Parakeet),
            "moonshine" => Some(EngineKind::Moonshine),
            "sensevoice" => Some(EngineKind::SenseVoice),
            "null" => Some(EngineKind::Null),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            EngineKind::Parakeet => "parakeet",
            EngineKind::Moonshine => "moonshine",
            EngineKind::SenseVoice => "sensevoice",
            EngineKind::Null => "null",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadKind {
    Silero,
    Energy,
}

#[derive(Debug, Clone)]
pub struct Args {
    pub model_dir: Option<PathBuf>,
    pub model_id: String,
    /// `auto` or a language code.
    pub lang: String,
    pub engine: EngineKind,
    pub vad: VadKind,
    /// Where the Silero model is, or is to be written.
    pub vad_model: Option<PathBuf>,
    pub pause_ms: usize,
    pub max_segment_ms: usize,
    pub min_speech_ms: usize,
    pub threads: usize,
    pub parent_pid: Option<u32>,
    pub mic_device: Option<String>,
    pub system_device: Option<String>,
    /// Replay these files instead of the devices.
    pub input_wav: Vec<(Source, PathBuf)>,
    /// With `input_wav`: pace the files at their own speed (the bench); otherwise read as fast as the pipeline takes them.
    pub realtime: bool,
    pub list_devices: bool,
    /// Keeps the audio of each phrase here as `<started_at_ms>-<source>.wav`. Without it no audio is written.
    pub audio_dir: Option<PathBuf>,
    /// Writes the 16 kHz mono audio the pipeline works on to WAV files here.
    #[cfg(debug_assertions)]
    pub dump_dir: Option<PathBuf>,
}

pub const USAGE: &str = "tt-hear: turns speech on this computer into text; speaks JSON lines on stdout (stop line or EOF on stdin ends it)\n\
usage: tt-hear --model-dir <dir> [--engine parakeet|moonshine|sensevoice|null] [--model-id ID] [--lang auto|xx]\n\
       [--vad silero|energy] [--vad-model <file>] [--pause-ms 2000] [--max-segment-ms 30000] [--min-speech-ms 400]\n\
       [--threads N] [--parent-pid PID] [--mic-device ID] [--system-device ID] [--input-wav mic=a.wav,system=b.wav [--realtime]]\n\
       [--audio-dir <dir>]\n\
       tt-hear --list-devices";

pub enum Parsed {
    Run(Box<Args>),
    Help,
}

fn value(flag: &str, value: Option<String>) -> Result<String, String> {
    value.ok_or_else(|| format!("{flag} needs a value"))
}

fn number<T: std::str::FromStr>(flag: &str, v: Option<String>) -> Result<T, String> {
    let v = value(flag, v)?;
    v.parse().map_err(|_| format!("{flag}: {v:?} is not a valid number"))
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Parsed, String> {
    let default_threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
    let mut a = Args {
        model_dir: None,
        model_id: String::new(),
        lang: "auto".into(),
        engine: EngineKind::Parakeet,
        vad: VadKind::Silero,
        vad_model: None,
        pause_ms: 2000,
        max_segment_ms: 30000,
        min_speech_ms: 400,
        threads: default_threads,
        parent_pid: None,
        mic_device: None,
        system_device: None,
        input_wav: Vec::new(),
        realtime: false,
        list_devices: false,
        audio_dir: None,
        #[cfg(debug_assertions)]
        dump_dir: None,
    };
    let mut it = args.into_iter();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--help" | "-h" => return Ok(Parsed::Help),
            "--model-dir" => a.model_dir = Some(value(&flag, it.next())?.into()),
            "--model-id" => a.model_id = value(&flag, it.next())?,
            "--audio-dir" => a.audio_dir = Some(value(&flag, it.next())?.into()),
            "--lang" => a.lang = value(&flag, it.next())?,
            "--vad-model" => a.vad_model = Some(value(&flag, it.next())?.into()),
            "--pause-ms" => a.pause_ms = number(&flag, it.next())?,
            "--max-segment-ms" => a.max_segment_ms = number(&flag, it.next())?,
            "--min-speech-ms" => a.min_speech_ms = number(&flag, it.next())?,
            "--threads" => a.threads = number::<usize>(&flag, it.next())?.max(1),
            "--parent-pid" => a.parent_pid = Some(number(&flag, it.next())?),
            // An empty id means "the default device".
            "--mic-device" => a.mic_device = Some(value(&flag, it.next())?).filter(|v| !v.is_empty()),
            "--system-device" => a.system_device = Some(value(&flag, it.next())?).filter(|v| !v.is_empty()),
            "--engine" => {
                let v = value(&flag, it.next())?;
                a.engine = EngineKind::parse(&v)
                    .ok_or_else(|| format!("--engine: expected {} or null, got {v:?}", MODEL_ENGINES.join(", ")))?;
            }
            "--vad" => {
                a.vad = match value(&flag, it.next())?.as_str() {
                    "silero" => VadKind::Silero,
                    "energy" => VadKind::Energy,
                    other => return Err(format!("--vad: expected silero or energy, got {other:?}")),
                }
            }
            "--input-wav" => {
                for part in value(&flag, it.next())?.split(',') {
                    let (name, path) = part.split_once('=').ok_or_else(|| format!("--input-wav: {part:?} is not source=file"))?;
                    let source = Source::parse(name).ok_or_else(|| format!("--input-wav: unknown source {name:?} (mic or system)"))?;
                    a.input_wav.push((source, PathBuf::from(path)));
                }
            }
            "--realtime" => a.realtime = true,
            "--list-devices" => a.list_devices = true,
            #[cfg(debug_assertions)]
            "--dump-dir" => a.dump_dir = Some(value(&flag, it.next())?.into()),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    if a.pause_ms == 0 || a.max_segment_ms < 1000 {
        return Err("--pause-ms must be above 0 and --max-segment-ms at least 1000".into());
    }
    Ok(Parsed::Run(Box::new(a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_engine_is_accepted() {
        for name in MODEL_ENGINES {
            assert_eq!(EngineKind::parse(name).map(EngineKind::as_str), Some(name));
        }
    }
}
