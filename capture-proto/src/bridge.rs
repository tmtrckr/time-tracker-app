//! The app <-> `tt-mcp` contract: one JSON object per line, one request per connection, over a named pipe (Windows) or a
//! Unix domain socket, both derived from the app's data directory.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub v: u64,
    pub token: String,
    /// `tools/list` or `tools/call`.
    pub method: String,
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub v: u64,
    pub result: Option<Value>,
    pub error: Option<BridgeError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeError {
    pub code: String,
    pub message: String,
}

/// Where the app listens: `\\.\pipe\timetracker-mcp-<hash of data_dir>` on Windows, `<data_dir>/mcp.sock` elsewhere.
pub fn endpoint(data_dir: &Path) -> String {
    if cfg!(windows) {
        format!(r"\\.\pipe\timetracker-mcp-{:016x}", fnv1a64(data_dir.to_string_lossy().as_bytes()))
    } else {
        data_dir.join("mcp.sock").to_string_lossy().into_owned()
    }
}

pub fn token_path(data_dir: &Path) -> PathBuf {
    data_dir.join("mcp.token")
}

/// The app's data directory (the same rule as the app's `main`).
pub fn default_data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("timetracker")
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}
