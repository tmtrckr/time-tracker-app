//! Voice activity: the speech probability of one 480-sample frame at 16 kHz. Silero v4 (MIT, embedded) through
//! `transcribe-rs`; `EnergyVad` is a level threshold for tests and pipeline checks, because Silero is not trained on tones.
use std::path::{Path, PathBuf};

const SILERO_V4: &[u8] = include_bytes!("../assets/silero_vad_v4.onnx");

pub trait Vad: Send {
    fn probability(&mut self, frame: &[f32]) -> f32;
    fn reset(&mut self);
}

pub struct EnergyVad {
    threshold_rms: f32,
}

impl EnergyVad {
    pub fn new(threshold_rms: f32) -> Self {
        EnergyVad { threshold_rms }
    }
}

impl Vad for EnergyVad {
    fn probability(&mut self, frame: &[f32]) -> f32 {
        let rms = (frame.iter().map(|x| x * x).sum::<f32>() / frame.len().max(1) as f32).sqrt();
        if rms >= self.threshold_rms {
            1.0
        } else {
            0.0
        }
    }
    fn reset(&mut self) {}
}

/// The model file to load: `path` (the host's choice) or one in the temp directory, written from the embedded copy when it
/// is not there or is not whole.
pub fn ensure_model(path: Option<&Path>) -> Result<PathBuf, String> {
    let path = path.map_or_else(|| std::env::temp_dir().join("tt-hear").join("silero_vad_v4.onnx"), Path::to_path_buf);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() == SILERO_V4.len() as u64) {
        return Ok(path);
    }
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    // Under another name first, so a concurrent reader never sees half a model.
    let partial = path.with_extension(format!("{}.partial", std::process::id()));
    std::fs::write(&partial, SILERO_V4).map_err(fail)?;
    std::fs::rename(&partial, &path).map_err(fail)?;
    Ok(path)
}

pub struct SileroVad {
    inner: transcribe_rs::vad::SileroVad,
    failed: bool,
}

impl SileroVad {
    pub fn new(model: &Path) -> Result<Self, String> {
        // The threshold is unused: the segmenter applies its own to the probability.
        let inner = transcribe_rs::vad::SileroVad::new(model, 0.5).map_err(|e| e.to_string())?;
        Ok(SileroVad { inner, failed: false })
    }
}

impl Vad for SileroVad {
    fn probability(&mut self, frame: &[f32]) -> f32 {
        match self.inner.speech_probability(frame) {
            Ok(p) => p,
            Err(e) => {
                if !self.failed {
                    self.failed = true;
                    eprintln!("tt-hear: voice activity detection failed: {e}");
                }
                0.0
            }
        }
    }
    fn reset(&mut self) {
        transcribe_rs::vad::Vad::reset(&mut self.inner);
    }
}
