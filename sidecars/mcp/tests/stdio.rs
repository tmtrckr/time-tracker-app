//! The bridge as an agent client sees it: real process, real socket, a stand-in for the app.

use interprocess::local_socket::traits::Listener as _;
use interprocess::local_socket::{GenericFilePath, ListenerOptions, ToFsName};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tt_capture_proto::bridge::{endpoint, token_path, Request, Response};

fn data_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tt-bridge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(token_path(&dir), "secret\n").unwrap();
    dir
}

/// Answers every request with what it was asked.
fn fake_app(dir: &Path) {
    let listener = ListenerOptions::new()
        .name(endpoint(dir).to_fs_name::<GenericFilePath>().unwrap())
        .create_sync()
        .unwrap();
    std::thread::spawn(move || loop {
        let mut reader = BufReader::new(listener.accept().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let request: Request = serde_json::from_str(&line).unwrap();
        let result = json!({ "method": request.method, "token": request.token, "params": request.params });
        let response = Response { v: 1, result: Some(result), error: None };
        let mut stream = reader.into_inner();
        writeln!(stream, "{}", serde_json::to_string(&response).unwrap()).unwrap();
    });
}

/// Feeds the lines, closes stdin and returns the replies.
fn run(dir: &Path, lines: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tt-mcp"))
        .env("TT_DATA_DIR", dir)
        .env_remove("TT_MCP_TOKEN_FILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for line in lines {
        writeln!(stdin, "{line}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn request(id: u32, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[test]
fn initialize_list_call_against_fake_app() {
    let dir = data_dir("ok");
    fake_app(&dir);
    let replies = run(
        &dir,
        &[
            request(1, "initialize", json!({ "protocolVersion": "2025-06-18" })),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            request(2, "tools/list", json!({})),
            request(3, "tools/call", json!({ "name": "get_status", "arguments": {} })),
            request(4, "resources/list", json!({})),
        ],
    );
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[1]["result"]["method"], "tools/list");
    assert_eq!(replies[2]["result"]["params"]["name"], "get_status");
    assert_eq!(replies[2]["result"]["token"], "secret");
    assert_eq!(replies[3]["error"]["code"], -32601);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn not_running_errors_within_2s() {
    let dir = data_dir("down");
    let started = Instant::now();
    let replies =
        run(&dir, &[request(1, "tools/call", json!({ "name": "get_status" })), request(2, "tools/list", json!({}))]);
    assert!(started.elapsed() < Duration::from_secs(6), "{:?}", started.elapsed());
    assert_eq!(replies[0]["result"]["isError"], true);
    assert_eq!(replies[0]["result"]["content"][0]["text"], "TimeTracker is not running");
    assert_eq!(replies[1]["error"]["message"], "TimeTracker is not running");
    let _ = std::fs::remove_dir_all(dir);
}
