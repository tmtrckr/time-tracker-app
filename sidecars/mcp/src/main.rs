//! tt-mcp: a stdio MCP server (one JSON-RPC message per line). It answers the handshake itself and forwards `tools/list`
//! and `tools/call` to the running TimeTracker over its local socket. It holds no data and no logic of its own.
//! stdout carries the protocol only; logs go to stderr.

use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, Stream, ToFsName};
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use tt_capture_proto::bridge::{default_data_dir, endpoint, token_path, Request, Response};

const PROTOCOL_VERSION: &str = "2025-06-18";
/// For connecting and getting the answer.
const DEADLINE: Duration = Duration::from_secs(2);
const NOT_RUNNING: &str = "TimeTracker is not running";

struct App {
    endpoint: String,
    token_file: PathBuf,
}

impl App {
    fn from_env() -> App {
        let data_dir = std::env::var_os("TT_DATA_DIR").map_or_else(default_data_dir, PathBuf::from);
        let token_file = std::env::var_os("TT_MCP_TOKEN_FILE").map_or_else(|| token_path(&data_dir), PathBuf::from);
        App { endpoint: endpoint(&data_dir), token_file }
    }

    /// The app's answer to one request, or why there is none.
    fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        // Read every time, so a rotated token takes effect at once.
        let token = std::fs::read_to_string(&self.token_file).map(|t| t.trim().to_string()).unwrap_or_default();
        let request = Request { v: tt_capture_proto::V, token, method: method.into(), params };
        let endpoint = self.endpoint.clone();
        let (tx, rx) = mpsc::channel();
        // Named pipes have no timeouts: the exchange runs on a thread that is abandoned when it takes too long.
        std::thread::spawn(move || {
            let _ = tx.send(exchange(&endpoint, &request));
        });
        let response = match rx.recv_timeout(DEADLINE) {
            Ok(Ok(response)) => response,
            Ok(Err(e)) => {
                eprintln!("tt-mcp: {e}");
                return Err(NOT_RUNNING.into());
            }
            Err(_) => return Err(NOT_RUNNING.into()),
        };
        match response.error {
            Some(error) => Err(format!("{}: {}", error.code, error.message)),
            None => response.result.ok_or_else(|| "empty answer".into()),
        }
    }
}

fn exchange(endpoint: &str, request: &Request) -> io::Result<Response> {
    let mut stream = Stream::connect(endpoint.to_fs_name::<GenericFilePath>()?)?;
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    stream.flush()?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    Ok(serde_json::from_str(&answer)?)
}

/// The reply to one line; `None` for notifications and blank lines.
fn reply(app: &App, line: &str) -> Option<Value> {
    if line.trim().is_empty() {
        return None;
    }
    let error = |id: Value, code: i64, message: &str| {
        Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }))
    };
    let Ok(mut message) = serde_json::from_str::<Value>(line) else {
        return error(Value::Null, -32700, "parse error");
    };
    // No id: a notification, which gets no answer.
    let id = message.get("id")?.clone();
    let Some(method) = message["method"].as_str().map(str::to_string) else {
        return error(id, -32600, "invalid request");
    };
    let params = message["params"].take();
    let result = match method.as_str() {
        "initialize" => json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "timetracker", "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => match app.ask(&method, params) {
            Ok(result) => result,
            Err(message) => return error(id, -32000, &message),
        },
        "tools/call" => app.ask(&method, params).unwrap_or_else(|message| {
            json!({ "content": [{ "type": "text", "text": message }], "isError": true })
        }),
        _ => return error(id, -32601, "method not found"),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn main() -> io::Result<()> {
    let app = App::from_env();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if let Some(reply) = reply(&app, &line?) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}
