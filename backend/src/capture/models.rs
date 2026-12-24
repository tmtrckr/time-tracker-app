//! Speech models: the embedded catalog, what is on disk, downloads and the user's own model directories.
//!
//! A catalog model lives in `<data_dir>/models/<id>/`. A file gets its final name only after its SHA-256 matched, so
//! "present with the right size" means verified. A missing or broken model is an error, never a reason to use another one.

use super::config::{self, CUSTOM_MODELS};
use crate::database::Database;
use reqwest::{header::RANGE, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tt_capture_proto::engine_files;

const CATALOG: &str = include_str!("models.json");
/// A download that delivers nothing for this long is abandoned (and can be resumed).
const STALL: Duration = Duration::from_secs(60);
/// How often a waiting download looks at its cancel flag.
const TICK: Duration = Duration::from_millis(100);
const PROGRESS_EVERY: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelFile {
    /// Name inside the model directory.
    pub path: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub languages: Vec<String>,
    /// The user may fix the language; otherwise it is the model's choice.
    pub language_selectable: bool,
    pub size_mb: u64,
    pub recommended: bool,
    pub licence: String,
    pub attribution_url: String,
    pub files: Vec<ModelFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModelState {
    NotDownloaded,
    /// An interrupted download; `bytes` are already here.
    Partial { bytes: u64 },
    Downloading,
    Ready { disk_bytes: u64 },
    Corrupt { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelStatus {
    #[serde(flatten)]
    pub descriptor: ModelDescriptor,
    pub state: ModelState,
    pub active: bool,
    pub custom: bool,
}

/// A model directory of the user's own. It is read, never written or deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CustomModel {
    id: String,
    name: String,
    engine: String,
    path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    Unknown(String),
    /// The model is being downloaded.
    Busy,
    Cancelled,
    Stalled,
    Http(String),
    HashMismatch(String),
    Missing(String),
    Corrupt(String),
    Invalid(String),
    Io(String),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::Unknown(id) => write!(f, "unknown model: {id}"),
            ModelError::Busy => f.write_str("the model is being downloaded"),
            ModelError::Cancelled => f.write_str("download cancelled"),
            ModelError::Stalled => f.write_str("the download stalled; try again to resume it"),
            ModelError::Http(e) => write!(f, "download failed: {e}"),
            ModelError::HashMismatch(file) => write!(f, "{file} did not match its checksum and was discarded"),
            ModelError::Missing(what) => write!(f, "model is not downloaded: {what}"),
            ModelError::Corrupt(what) => write!(f, "model is damaged: {what}"),
            ModelError::Invalid(what) => write!(f, "{what}"),
            ModelError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ModelError {}

fn io(path: &Path, e: std::io::Error) -> ModelError {
    ModelError::Io(format!("{}: {e}", path.display()))
}

fn http(e: reqwest::Error) -> ModelError {
    ModelError::Http(e.to_string())
}

fn file_len(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
}

fn partial_path(dir: &Path, file: &ModelFile) -> PathBuf {
    dir.join(format!("{}.partial", file.path))
}

fn disk_state(dir: &Path, files: &[ModelFile]) -> ModelState {
    let (mut complete, mut bytes) = (0, 0);
    for file in files {
        match file_len(&dir.join(&file.path)) {
            Some(len) if len == file.bytes => {
                complete += 1;
                bytes += len;
            }
            Some(len) => {
                return ModelState::Corrupt { message: format!("{} has {len} bytes, expected {}", file.path, file.bytes) };
            }
            None => bytes += file_len(&partial_path(dir, file)).unwrap_or(0),
        }
    }
    if complete == files.len() {
        ModelState::Ready { disk_bytes: bytes }
    } else if bytes > 0 {
        ModelState::Partial { bytes }
    } else {
        ModelState::NotDownloaded
    }
}

/// The size of a custom model's files, or the first one that is not there.
fn custom_size(engine: &str, dir: &Path) -> Result<u64, ModelError> {
    let files = engine_files(engine).ok_or_else(|| ModelError::Invalid(format!("unknown engine: {engine}")))?;
    files.iter().try_fold(0, |total, name| {
        let path = dir.join(name);
        file_len(&path).map(|len| total + len).ok_or_else(|| ModelError::Missing(path.display().to_string()))
    })
}

/// Removes the id from the downloading set however the download ends.
struct Claim<'a> {
    set: &'a Mutex<HashSet<String>>,
    id: &'a str,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.set.lock().unwrap().remove(self.id);
    }
}

struct Progress<F> {
    report: F,
    done: u64,
    total: u64,
    last: Instant,
}

impl<F: FnMut(u64, u64)> Progress<F> {
    fn add(&mut self, bytes: u64) {
        self.done += bytes;
        if self.last.elapsed() >= PROGRESS_EVERY {
            self.last = Instant::now();
            (self.report)(self.done, self.total);
        }
    }
}

pub struct Models {
    db: Arc<Database>,
    dir: PathBuf,
    catalog: Vec<ModelDescriptor>,
    downloading: Mutex<HashSet<String>>,
    client: reqwest::Client,
    stall: Duration,
}

impl Models {
    pub fn new(db: Arc<Database>, data_dir: &Path) -> Self {
        // The catalog is compiled in; a test parses it.
        let catalog = serde_json::from_str(CATALOG).expect("embedded model catalog is valid");
        Self::with_catalog(db, data_dir, catalog, STALL)
    }

    fn with_catalog(db: Arc<Database>, data_dir: &Path, catalog: Vec<ModelDescriptor>, stall: Duration) -> Self {
        Models {
            db,
            dir: data_dir.join("models"),
            catalog,
            downloading: Mutex::new(HashSet::new()),
            client: reqwest::Client::new(),
            stall,
        }
    }

    fn custom(&self) -> Result<Vec<CustomModel>, ModelError> {
        match self.db.get_setting(CUSTOM_MODELS).map_err(|e| ModelError::Io(e.to_string()))? {
            Some(json) => serde_json::from_str(&json).map_err(|e| ModelError::Io(format!("custom model list: {e}"))),
            None => Ok(Vec::new()),
        }
    }

    fn save_custom(&self, custom: &[CustomModel]) -> Result<(), ModelError> {
        let json = serde_json::to_string(custom).map_err(|e| ModelError::Io(e.to_string()))?;
        self.db.set_setting(CUSTOM_MODELS, &json).map_err(|e| ModelError::Io(e.to_string()))
    }

    fn active_id(&self) -> Result<String, ModelError> {
        config::load_capture(&self.db).map(|c| c.model).map_err(ModelError::Io)
    }

    fn catalog_status(&self, descriptor: &ModelDescriptor, active: &str) -> ModelStatus {
        let state = if self.downloading.lock().unwrap().contains(&descriptor.id) {
            ModelState::Downloading
        } else {
            disk_state(&self.dir.join(&descriptor.id), &descriptor.files)
        };
        ModelStatus { descriptor: descriptor.clone(), state, active: descriptor.id == active, custom: false }
    }

    fn custom_status(model: CustomModel, active: &str) -> ModelStatus {
        let size = custom_size(&model.engine, &model.path);
        let descriptor = ModelDescriptor {
            size_mb: size.as_ref().map_or(0, |bytes| (bytes + 500_000) / 1_000_000),
            // SenseVoice is the only engine that takes a language.
            language_selectable: model.engine == "sensevoice",
            id: model.id,
            name: model.name,
            engine: model.engine,
            languages: Vec::new(),
            recommended: false,
            licence: "Supplied by you; check the model's own licence".into(),
            attribution_url: String::new(),
            files: Vec::new(),
        };
        let state = match size {
            Ok(disk_bytes) => ModelState::Ready { disk_bytes },
            Err(e) => ModelState::Corrupt { message: e.to_string() },
        };
        ModelStatus { active: descriptor.id == active, descriptor, state, custom: true }
    }

    pub fn list(&self) -> Result<Vec<ModelStatus>, ModelError> {
        let active = self.active_id()?;
        let mut list: Vec<ModelStatus> = self.catalog.iter().map(|d| self.catalog_status(d, &active)).collect();
        list.extend(self.custom()?.into_iter().map(|m| Self::custom_status(m, &active)));
        Ok(list)
    }

    /// `(directory, engine, id)` of the model the user chose, if it can be loaded.
    pub fn resolve_active(&self) -> Result<(PathBuf, String, String), ModelError> {
        let id = self.active_id()?;
        if let Some(descriptor) = self.catalog.iter().find(|d| d.id == id) {
            return match self.catalog_status(descriptor, &id).state {
                ModelState::Ready { .. } => Ok((self.dir.join(&id), descriptor.engine.clone(), id)),
                ModelState::Corrupt { message } => Err(ModelError::Corrupt(message)),
                ModelState::Downloading => Err(ModelError::Busy),
                ModelState::NotDownloaded | ModelState::Partial { .. } => Err(ModelError::Missing(id)),
            };
        }
        let model = self.custom()?.into_iter().find(|m| m.id == id).ok_or_else(|| ModelError::Unknown(id.clone()))?;
        custom_size(&model.engine, &model.path)?;
        Ok((model.path, model.engine, id))
    }

    /// Downloads what is not here yet, resuming partial files. `progress(done, total)` in bytes. The caller has shown the
    /// size and licence and got a confirmation.
    pub async fn download(&self, id: &str, progress: impl FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), ModelError> {
        let descriptor = self.catalog.iter().find(|d| d.id == id).ok_or_else(|| ModelError::Unknown(id.into()))?;
        if !self.downloading.lock().unwrap().insert(id.to_string()) {
            return Err(ModelError::Busy);
        }
        let _claim = Claim { set: &self.downloading, id };
        let dir = self.dir.join(id);
        fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let total = descriptor.files.iter().map(|f| f.bytes).sum();
        let mut progress = Progress { report: progress, done: 0, total, last: Instant::now() };
        for file in &descriptor.files {
            if file_len(&dir.join(&file.path)) == Some(file.bytes) {
                progress.add(file.bytes);
            } else {
                self.fetch(&dir, file, &mut progress, cancel).await?;
            }
        }
        (progress.report)(progress.done, progress.total);
        Ok(())
    }

    /// Waits for `future`, giving up on cancel or when nothing happens for the stall time.
    async fn guarded<F: Future>(&self, future: F, cancel: &AtomicBool) -> Result<F::Output, ModelError> {
        let mut future = std::pin::pin!(future);
        let started = Instant::now();
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err(ModelError::Cancelled);
            }
            match tokio::time::timeout(TICK.min(self.stall), future.as_mut()).await {
                Ok(output) => return Ok(output),
                Err(_) if started.elapsed() >= self.stall => return Err(ModelError::Stalled),
                Err(_) => {}
            }
        }
    }

    async fn fetch<F: FnMut(u64, u64)>(
        &self,
        dir: &Path,
        file: &ModelFile,
        progress: &mut Progress<F>,
        cancel: &AtomicBool,
    ) -> Result<(), ModelError> {
        let partial = partial_path(dir, file);
        let mut have = file_len(&partial).unwrap_or(0);
        if have > file.bytes {
            have = 0;
        }
        let mut hasher = Sha256::new();
        if have < file.bytes {
            let mut request = self.client.get(&file.url);
            if have > 0 {
                request = request.header(RANGE, format!("bytes={have}-"));
            }
            let mut response = self.guarded(request.send(), cancel).await?.map_err(http)?;
            match response.status() {
                StatusCode::PARTIAL_CONTENT if have > 0 => hasher = hash_file(partial.clone()).await?,
                // The server ignored the range: start over.
                StatusCode::OK => have = 0,
                status => return Err(ModelError::Http(format!("{} answered {status}", file.url))),
            }
            let mut out = fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(have > 0)
                .truncate(have == 0)
                .open(&partial)
                .map_err(|e| io(&partial, e))?;
            progress.add(have);
            while let Some(chunk) = self.guarded(response.chunk(), cancel).await?.map_err(http)? {
                have += chunk.len() as u64;
                if have > file.bytes {
                    drop(out);
                    let _ = fs::remove_file(&partial);
                    return Err(ModelError::HashMismatch(file.path.clone()));
                }
                out.write_all(&chunk).map_err(|e| io(&partial, e))?;
                hasher.update(&chunk);
                progress.add(chunk.len() as u64);
            }
            if have < file.bytes {
                return Err(ModelError::Http(format!("{} ended after {have} of {} bytes", file.path, file.bytes)));
            }
        } else {
            hasher = hash_file(partial.clone()).await?;
            progress.add(have);
        }
        if hex(&hasher.finalize()) != file.sha256 {
            fs::remove_file(&partial).map_err(|e| io(&partial, e))?;
            return Err(ModelError::HashMismatch(file.path.clone()));
        }
        let target = dir.join(&file.path);
        fs::rename(&partial, &target).map_err(|e| io(&target, e))
    }

    /// Deletes a downloaded model's files, or forgets a custom entry (whose files stay).
    pub fn delete(&self, id: &str) -> Result<(), ModelError> {
        if self.downloading.lock().unwrap().contains(id) {
            return Err(ModelError::Busy);
        }
        if self.catalog.iter().any(|d| d.id == id) {
            let dir = self.dir.join(id);
            return match fs::remove_dir_all(&dir) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(&dir, e)),
                _ => Ok(()),
            };
        }
        let mut custom = self.custom()?;
        let before = custom.len();
        custom.retain(|m| m.id != id);
        if custom.len() == before {
            return Err(ModelError::Unknown(id.into()));
        }
        self.save_custom(&custom)
    }

    /// Registers a model directory of the user's own and returns its id.
    pub fn add_custom(&self, name: &str, engine: &str, dir: &Path) -> Result<String, ModelError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ModelError::Invalid("the model needs a name".into()));
        }
        custom_size(engine, dir)?;
        let mut custom = self.custom()?;
        let slug: String =
            name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        let base = format!("custom-{slug}");
        let mut id = base.clone();
        let mut n = 1;
        while custom.iter().any(|m| m.id == id) {
            n += 1;
            id = format!("{base}-{n}");
        }
        custom.push(CustomModel { id: id.clone(), name: name.into(), engine: engine.into(), path: dir.into() });
        self.save_custom(&custom)?;
        Ok(id)
    }
}

async fn hash_file(path: PathBuf) -> Result<Sha256, ModelError> {
    tokio::task::spawn_blocking(move || {
        let mut file = fs::File::open(&path).map_err(|e| io(&path, e))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 1 << 20];
        loop {
            match file.read(&mut buffer).map_err(|e| io(&path, e))? {
                0 => return Ok(hasher),
                n => hasher.update(&buffer[..n]),
            }
        }
    })
    .await
    .map_err(|e| ModelError::Io(e.to_string()))?
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use tt_capture_proto::MODEL_ENGINES;

    fn database() -> Arc<Database> {
        let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
        db.init().unwrap();
        Arc::new(db)
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("tt-models-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Serves `body` with range support. With `stall_after`, sends that many bytes and then nothing. Returns the URL and the
    /// `Range` header of every request.
    fn serve(body: Vec<u8>, stall_after: Option<usize>) -> (String, Arc<Mutex<Vec<Option<String>>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut range = None;
                for line in BufReader::new(&stream).lines() {
                    let line = line.unwrap().to_ascii_lowercase();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.strip_prefix("range: ") {
                        range = Some(value.to_string());
                    }
                }
                let from: usize = range
                    .as_deref()
                    .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok())
                    .unwrap_or(0);
                let status = if range.is_some() { "206 Partial Content" } else { "200 OK" };
                seen.lock().unwrap().push(range);
                let rest = &body[from..];
                write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", rest.len()).unwrap();
                match stall_after {
                    None => stream.write_all(rest).unwrap(),
                    Some(n) => {
                        stream.write_all(&rest[..n]).unwrap();
                        stream.flush().unwrap();
                        // Keep the connection open, silent, for longer than any test waits.
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(30));
                            drop(stream);
                        });
                    }
                }
            }
        });
        (url, ranges)
    }

    fn body() -> Vec<u8> {
        (0..100_000u32).map(|i| (i % 251) as u8).collect()
    }

    fn test_model(url: String, body: &[u8]) -> ModelDescriptor {
        let mut hasher = Sha256::new();
        hasher.update(body);
        ModelDescriptor {
            id: "test".into(),
            name: "Test".into(),
            engine: "parakeet".into(),
            languages: vec!["en".into()],
            language_selectable: false,
            size_mb: 0,
            recommended: false,
            licence: "MIT".into(),
            attribution_url: "https://example.invalid".into(),
            files: vec![ModelFile {
                path: "model.bin".into(),
                url,
                bytes: body.len() as u64,
                sha256: hex(&hasher.finalize()),
            }],
        }
    }

    fn catalog() -> Vec<ModelDescriptor> {
        serde_json::from_str(CATALOG).unwrap()
    }

    #[test]
    fn catalog_parses_with_hashes_and_one_default() {
        let catalog = catalog();
        let recommended: Vec<&str> = catalog.iter().filter(|m| m.recommended).map(|m| m.id.as_str()).collect();
        assert_eq!(recommended, vec![config::DEFAULT_MODEL]);
        let ids: HashSet<&str> = catalog.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids.len(), catalog.len());
        for file in catalog.iter().flat_map(|m| &m.files) {
            assert!(file.sha256.len() == 64 && file.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "{file:?}");
            assert!(file.bytes > 0);
            let revision = file.url.split("/resolve/").nth(1).and_then(|r| r.split('/').next()).unwrap();
            assert!(revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()), "not pinned: {}", file.url);
        }
    }

    #[test]
    fn every_engine_is_known_to_the_sidecar() {
        for model in catalog() {
            assert!(MODEL_ENGINES.contains(&model.engine.as_str()), "{}", model.id);
            for needed in engine_files(&model.engine).unwrap() {
                assert!(model.files.iter().any(|f| f.path == *needed), "{} lacks {needed}", model.id);
            }
        }
    }

    #[test]
    fn every_model_has_licence_and_attribution() {
        for model in catalog() {
            assert!(!model.licence.trim().is_empty(), "{}", model.id);
            assert!(model.attribution_url.starts_with("https://"), "{}", model.id);
        }
    }

    #[tokio::test]
    async fn resumes_with_range() {
        let tmp = TempDir::new("resume");
        let body = body();
        let (url, ranges) = serve(body.clone(), None);
        let models = Models::with_catalog(database(), &tmp.0, vec![test_model(url, &body)], STALL);
        let dir = tmp.0.join("models").join("test");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("model.bin.partial"), &body[..40_000]).unwrap();
        assert_eq!(models.list().unwrap()[0].state, ModelState::Partial { bytes: 40_000 });

        let mut last = (0, 0);
        models.download("test", |done, total| last = (done, total), &AtomicBool::new(false)).await.unwrap();

        assert_eq!(*ranges.lock().unwrap(), vec![Some("bytes=40000-".to_string())]);
        assert_eq!(fs::read(dir.join("model.bin")).unwrap(), body);
        assert!(!dir.join("model.bin.partial").exists());
        assert_eq!(last, (100_000, 100_000));
        assert_eq!(models.list().unwrap()[0].state, ModelState::Ready { disk_bytes: 100_000 });
    }

    #[tokio::test]
    async fn bad_hash_deletes_partial() {
        let tmp = TempDir::new("hash");
        let body = body();
        let (url, _) = serve(body.clone(), None);
        let mut model = test_model(url, &body);
        model.files[0].sha256 = "0".repeat(64);
        let models = Models::with_catalog(database(), &tmp.0, vec![model], STALL);

        let result = models.download("test", |_, _| {}, &AtomicBool::new(false)).await;

        assert_eq!(result, Err(ModelError::HashMismatch("model.bin".into())));
        assert_eq!(models.list().unwrap()[0].state, ModelState::NotDownloaded);
    }

    #[tokio::test]
    async fn stall_and_cancel_abort() {
        let tmp = TempDir::new("stall");
        let body = body();
        let (url, _) = serve(body.clone(), Some(1000));
        let model = test_model(url, &body);
        let models = Models::with_catalog(database(), &tmp.0, vec![model.clone()], Duration::from_millis(400));
        let result = models.download("test", |_, _| {}, &AtomicBool::new(false)).await;
        assert_eq!(result, Err(ModelError::Stalled));
        assert_eq!(models.list().unwrap()[0].state, ModelState::Partial { bytes: 1000 }, "kept for resuming");

        fs::remove_dir_all(tmp.0.join("models")).unwrap();
        let models = Arc::new(Models::with_catalog(database(), &tmp.0, vec![model], STALL));
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let started = Instant::now();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            flag.store(true, Ordering::SeqCst);
        });
        let result = models.download("test", |_, _| {}, &cancel).await;
        assert_eq!(result, Err(ModelError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn missing_model_never_falls_back() {
        let tmp = TempDir::new("fallback");
        let db = database();
        let body = body();
        let other = test_model("http://127.0.0.1:1/x".into(), &body);
        let mut chosen = other.clone();
        chosen.id = "chosen".into();
        let dir = tmp.0.join("models").join("test");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("model.bin"), &body).unwrap();
        let models = Models::with_catalog(db.clone(), &tmp.0, vec![other, chosen], STALL);
        db.set_setting("capture_model", "chosen").unwrap();
        assert_eq!(models.resolve_active(), Err(ModelError::Missing("chosen".into())));

        let dir = tmp.0.join("models").join("chosen");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("model.bin"), b"short").unwrap();
        assert!(matches!(models.resolve_active(), Err(ModelError::Corrupt(_))));

        db.set_setting("capture_model", "gone").unwrap();
        assert_eq!(models.resolve_active(), Err(ModelError::Unknown("gone".into())));
    }

    #[test]
    fn custom_dir_validated_and_not_deleted() {
        let tmp = TempDir::new("custom");
        let own = tmp.0.join("own");
        fs::create_dir_all(&own).unwrap();
        let db = database();
        let models = Models::with_catalog(db.clone(), &tmp.0, Vec::new(), STALL);
        fs::write(own.join("model.int8.onnx"), b"m").unwrap();
        assert!(matches!(models.add_custom("Mine", "sensevoice", &own), Err(ModelError::Missing(_))));
        assert!(matches!(models.add_custom("Mine", "whisper", &own), Err(ModelError::Invalid(_))));
        fs::write(own.join("tokens.txt"), b"t").unwrap();

        let id = models.add_custom("Mine", "sensevoice", &own).unwrap();
        assert_ne!(models.add_custom("Mine", "sensevoice", &own).unwrap(), id);
        db.set_setting("capture_model", &id).unwrap();
        assert_eq!(models.resolve_active(), Ok((own.clone(), "sensevoice".into(), id.clone())));
        let listed = models.list().unwrap();
        assert!(listed[0].custom && listed[0].active && listed[0].state == ModelState::Ready { disk_bytes: 2 });

        models.delete(&id).unwrap();
        assert_eq!(models.list().unwrap().len(), 1);
        assert!(own.join("model.int8.onnx").exists() && own.join("tokens.txt").exists());
        assert_eq!(models.resolve_active(), Err(ModelError::Unknown(id)));
    }
}
