// Running the built sidecar from a test.
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tt_capture_proto::Message;

pub const BIN: &str = env!("CARGO_BIN_EXE_tt-hear");

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("tt-hear-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `value(seconds)` in every channel.
pub fn write_wav(path: &Path, rate: u32, channels: u16, seconds: f32, value: impl Fn(f32) -> f32) {
    let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..(rate as f32 * seconds) as usize {
        let v = value(i as f32 / rate as f32);
        for _ in 0..channels {
            w.write_sample((v * f32::from(i16::MAX)) as i16).unwrap();
        }
    }
    w.finalize().unwrap();
}

pub struct Run {
    pub child: Child,
    lines: mpsc::Receiver<String>,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Run {
    /// The sidecar in `dir`, which is also its temp directory: whatever it writes on its own lands there.
    pub fn start(dir: &TempDir, args: &[&str]) -> Run {
        let cwd = dir.path("cwd");
        std::fs::create_dir_all(&cwd).unwrap();
        let mut child = Command::new(BIN)
            .current_dir(&cwd)
            .env("TMP", &cwd)
            .env("TEMP", &cwd)
            .env("TMPDIR", &cwd)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("tt-hear runs");
        let out = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Run { child, lines }
    }

    /// Messages up to the one that satisfies `until`, or up to the end of output. Every line must be a v1 message.
    pub fn collect_until(&mut self, until: impl Fn(&[Message]) -> bool) -> Vec<Message> {
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut got = Vec::new();
        while !until(&got) {
            match self.lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(line) => got.push(tt_capture_proto::decode(&line).unwrap_or_else(|e| panic!("{e}: {line}"))),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("timed out after {got:?}"),
            }
        }
        got
    }

    /// Everything it says until it leaves on its own; it must leave cleanly or with a reported error.
    pub fn collect_to_exit(&mut self) -> Vec<Message> {
        let got = self.collect_until(|_| false);
        assert!(self.exits_within(5000));
        got
    }

    pub fn exits_within(&mut self, ms: u64) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            if self.child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}
