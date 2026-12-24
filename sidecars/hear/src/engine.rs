//! The speech-to-text engine behind one trait: Parakeet, Moonshine and SenseVoice on ONNX Runtime, CPU only, through
//! `transcribe-rs`. `NullEngine` prints `[speech N ms]` for tests and pipeline checks.
use crate::cli::EngineKind;
use std::path::Path;
use transcribe_rs::onnx::moonshine::{MoonshineModel, MoonshineVariant};
use transcribe_rs::onnx::parakeet::ParakeetModel;
use transcribe_rs::onnx::sense_voice::{SenseVoiceModel, SenseVoiceParams};
use transcribe_rs::onnx::Quantization;
use transcribe_rs::{SpeechModel, TranscribeOptions};

pub struct Transcript {
    pub text: String,
    /// The engine's own language, when it is known.
    pub lang: Option<String>,
}

/// Phrase lengths of the warm-up: a short one and about the longest the segmenter sends.
const WARM_UP_SECONDS: [f32; 2] = [1.5, 8.0];

pub trait Engine: Send {
    /// 16 kHz mono samples of one phrase.
    fn transcribe(&mut self, samples: &[f32]) -> Result<Transcript, String>;

    /// Runs silence of a short and a long phrase through the model, so the first real phrase does not pay for lazily
    /// allocated buffers, kernel selection and page-faulting the weights in. The text is ignored.
    fn warm_up(&mut self) {
        for seconds in WARM_UP_SECONDS {
            let silence = vec![0.0f32; (seconds * 16_000.0) as usize];
            let started = std::time::Instant::now();
            if let Err(e) = self.transcribe(&silence) {
                eprintln!("tt-hear: warm-up of {seconds} s of silence failed (ignored): {e}");
            }
            eprintln!("tt-hear: warm-up phrase of {seconds} s took {} ms", started.elapsed().as_millis());
        }
    }
}

#[derive(Debug)]
pub enum LoadError {
    /// A file the model needs is not there.
    Missing(String),
    Failed(String),
}

pub struct NullEngine;

impl Engine for NullEngine {
    fn transcribe(&mut self, samples: &[f32]) -> Result<Transcript, String> {
        Ok(Transcript { text: format!("[speech {} ms]", samples.len() * 1000 / 16_000), lang: Some("und".into()) })
    }
    fn warm_up(&mut self) {}
}

struct Parakeet(ParakeetModel);

impl Engine for Parakeet {
    fn transcribe(&mut self, samples: &[f32]) -> Result<Transcript, String> {
        let r = self.0.transcribe(samples, &TranscribeOptions::default()).map_err(|e| e.to_string())?;
        // Parakeet reports no language: the script decides.
        Ok(Transcript { text: r.text.trim().to_string(), lang: None })
    }
}

/// English only.
struct Moonshine(MoonshineModel);

impl Engine for Moonshine {
    fn transcribe(&mut self, samples: &[f32]) -> Result<Transcript, String> {
        let r = self.0.transcribe(samples, &TranscribeOptions::default()).map_err(|e| e.to_string())?;
        Ok(Transcript { text: r.text.trim().to_string(), lang: Some("en".into()) })
    }
}

struct SenseVoice {
    model: SenseVoiceModel,
    params: SenseVoiceParams,
}

impl Engine for SenseVoice {
    fn transcribe(&mut self, samples: &[f32]) -> Result<Transcript, String> {
        let r = self.model.transcribe_with(samples, &self.params).map_err(|e| e.to_string())?;
        Ok(Transcript { text: r.text.trim().to_string(), lang: self.params.language.clone() })
    }
}

/// Loads exactly the model asked for; there is no fallback to another one. `lang` is `auto` or a language code.
pub fn load(kind: EngineKind, dir: Option<&Path>, lang: &str) -> Result<Box<dyn Engine>, LoadError> {
    if kind == EngineKind::Null {
        return Ok(Box::new(NullEngine));
    }
    let dir = dir.ok_or_else(|| LoadError::Missing("no --model-dir was given".into()))?;
    for file in tt_capture_proto::engine_files(kind.as_str()).unwrap_or_default() {
        if !dir.join(file).is_file() {
            return Err(LoadError::Missing(format!("{file} is not in {}", dir.display())));
        }
    }
    let failed = |e: transcribe_rs::TranscribeError| {
        LoadError::Failed(format!("could not load the {} model from {}: {e}", kind.as_str(), dir.display()))
    };
    Ok(match kind {
        EngineKind::Parakeet => Box::new(Parakeet(ParakeetModel::load(dir, &Quantization::Int8).map_err(failed)?)),
        EngineKind::Moonshine => Box::new(Moonshine(
            MoonshineModel::load(dir, MoonshineVariant::Base, &Quantization::FP32).map_err(failed)?,
        )),
        EngineKind::SenseVoice => Box::new(SenseVoice {
            model: SenseVoiceModel::load(dir, &Quantization::Int8).map_err(failed)?,
            params: SenseVoiceParams { language: (lang != "auto").then(|| lang.to_string()), use_itn: None },
        }),
        EngineKind::Null => Box::new(NullEngine),
    })
}

/// Bounds ONNX Runtime to `threads` intra-op threads for every model in this process. Call before loading any model.
pub fn limit_threads(threads: usize) -> Result<(), String> {
    let pool = ort::environment::GlobalThreadPoolOptions::default()
        .with_intra_threads(threads)
        .map_err(|e| e.to_string())?;
    // `commit` is false only when an environment already exists, and nothing creates one before this.
    ort::init().with_global_thread_pool(pool).commit();
    Ok(())
}
