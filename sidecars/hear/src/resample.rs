//! Every source becomes 16 kHz mono before the VAD : channels are averaged (not summed, so opposite
//! channels cancel instead of clipping), then a synchronous FFT resampler brings the rate to 16 kHz. Device callbacks
//! deliver odd-sized chunks; the normaliser buffers them. Output length follows input length: the resampler's start-up
//! delay is trimmed and `flush` pads so the last real sample comes out.
use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

pub const TARGET_RATE: u32 = 16_000;
const CHUNK_FRAMES: usize = 1024;

pub struct Normalizer {
    channels: usize,
    ratio: f64,
    resampler: Option<Fft<f32>>,
    /// Mono samples at the input rate that do not fill a resampler chunk yet.
    pending: Vec<f32>,
    out_buf: Vec<f32>,
    /// Output frames of start-up delay still to drop.
    trim: usize,
    in_frames: u64,
    out_frames: u64,
}

impl Normalizer {
    pub fn new(rate: u32, channels: usize) -> Result<Self, String> {
        if rate == 0 || channels == 0 {
            return Err(format!("unsupported audio format: {rate} Hz, {channels} channels"));
        }
        let resampler = if rate == TARGET_RATE {
            None
        } else {
            Some(Fft::<f32>::new(rate as usize, TARGET_RATE as usize, CHUNK_FRAMES, 1, FixedSync::Input).map_err(|e| format!("resampler for {rate} Hz: {e}"))?)
        };
        let trim = resampler.as_ref().map_or(0, |r| r.output_delay());
        Ok(Normalizer {
            channels,
            ratio: f64::from(TARGET_RATE) / f64::from(rate),
            resampler,
            pending: Vec::new(),
            out_buf: Vec::new(),
            trim,
            in_frames: 0,
            out_frames: 0,
        })
    }

    /// `interleaved`: frames of `channels` samples each. Returns the 16 kHz mono samples that are ready.
    pub fn process(&mut self, interleaved: &[f32]) -> Vec<f32> {
        let inv = 1.0 / self.channels as f32;
        let mono = interleaved.chunks_exact(self.channels).map(|f| f.iter().sum::<f32>() * inv);
        let before = self.pending.len();
        self.pending.extend(mono);
        self.in_frames += (self.pending.len() - before) as u64;
        let mut out = Vec::new();
        if self.resampler.is_none() {
            self.out_frames += self.pending.len() as u64;
            return std::mem::take(&mut self.pending);
        }
        while self.pending.len() >= self.resampler.as_ref().map_or(usize::MAX, |r| r.input_frames_next()) {
            self.run_chunk(&mut out);
        }
        out
    }

    /// The tail: pads with silence so every input sample has come out, then stops at the exact length.
    pub fn flush(&mut self) -> Vec<f32> {
        let mut out = Vec::new();
        if self.resampler.is_none() {
            return out;
        }
        let want = (self.in_frames as f64 * self.ratio).floor() as u64;
        while self.out_frames < want {
            let need = self.resampler.as_ref().map_or(0, |r| r.input_frames_next());
            if self.pending.len() < need {
                self.pending.resize(need, 0.0);
            }
            self.run_chunk(&mut out);
        }
        let excess = (self.out_frames - want) as usize;
        out.truncate(out.len().saturating_sub(excess));
        self.out_frames = want;
        self.pending.clear();
        out
    }

    fn run_chunk(&mut self, out: &mut Vec<f32>) {
        let Some(r) = self.resampler.as_mut() else { return };
        let need = r.input_frames_next();
        let out_max = r.output_frames_next();
        self.out_buf.resize(out_max, 0.0);
        let (Ok(input), Ok(mut output)) = (InterleavedSlice::new(&self.pending[..need], 1, need), InterleavedSlice::new_mut(&mut self.out_buf, 1, out_max)) else {
            self.pending.drain(..need);
            return;
        };
        let (read, written) = r.process_into_buffer(&input, &mut output, None).unwrap_or((need, 0));
        self.pending.drain(..read.min(self.pending.len()));
        let skip = self.trim.min(written);
        self.trim -= skip;
        out.extend_from_slice(&self.out_buf[skip..written]);
        self.out_frames += (written - skip) as u64;
    }
}
