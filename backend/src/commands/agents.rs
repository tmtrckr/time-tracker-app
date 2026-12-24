//! Settings → Agents: the MCP switches, the token, setup help and the audit log.

use crate::capture::{self, config::McpConfig};
use crate::database::mcp_audit::AuditEntry;
use crate::mcp::Server;
use serde::Serialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;
use tauri::State;
use tt_capture_proto::bridge;

type Agents<'a> = State<'a, Arc<Server>>;

const TEST_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_AUDIT: usize = 500;

#[derive(Debug, Clone, Serialize)]
pub struct AgentsConfig {
    #[serde(flatten)]
    pub config: McpConfig,
    /// False when off, or when another TimeTracker instance serves agents.
    pub listening: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snippet {
    pub id: &'static str,
    pub label: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupInfo {
    pub bridge_path: String,
    /// False when `tt-mcp` is not installed next to the app.
    pub bridge_found: bool,
    pub token_path: String,
    pub snippets: Vec<Snippet>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectionTest {
    pub ok: bool,
    pub message: String,
}

fn current(server: &Server) -> Result<AgentsConfig, String> {
    Ok(AgentsConfig { config: server.config()?, listening: server.is_listening() })
}

fn setup_info(bridge_path: &Path, bridge_found: bool, token_path: &Path) -> SetupInfo {
    let bridge_path = bridge_path.to_string_lossy().into_owned();
    let token_path = token_path.to_string_lossy().into_owned();
    let server = json!({ "command": bridge_path, "env": { "TT_MCP_TOKEN_FILE": token_path } });
    let mcp_servers = serde_json::to_string_pretty(&json!({ "mcpServers": { "timetracker": server } })).unwrap_or_default();
    let claude_code = format!("claude mcp add timetracker --env \"TT_MCP_TOKEN_FILE={token_path}\" -- \"{bridge_path}\"");
    let snippets = vec![
        Snippet { id: "claude_desktop", label: "Claude Desktop", text: mcp_servers.clone() },
        Snippet { id: "claude_code", label: "Claude Code", text: claude_code },
        Snippet { id: "cursor", label: "Cursor", text: mcp_servers.clone() },
        Snippet { id: "generic", label: "Other MCP clients", text: mcp_servers },
    ];
    SetupInfo { bridge_path, bridge_found, token_path, snippets }
}

#[tauri::command]
pub fn agents_get_config(agents: Agents) -> Result<AgentsConfig, String> {
    current(&agents)
}

#[tauri::command]
pub fn agents_set_config(agents: Agents, enabled: bool, transcripts: bool, write: bool) -> Result<AgentsConfig, String> {
    agents.set_config(McpConfig { enabled, transcripts, write })?;
    current(&agents)
}

#[tauri::command]
pub fn agents_rotate_token(agents: Agents) -> Result<(), String> {
    agents.rotate_token()
}

#[tauri::command]
pub fn agents_setup_info(agents: Agents) -> Result<SetupInfo, String> {
    let found = capture::sidecar_path("tt-mcp");
    let path = match &found {
        Ok(path) => path.clone(),
        Err(_) => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(format!("tt-mcp{}", std::env::consts::EXE_SUFFIX)),
    };
    Ok(setup_info(&path, found.is_ok(), &bridge::token_path(agents.data_dir())))
}

/// Runs the bundled bridge the way an agent client would and lists the tools through it.
fn test_bridge(program: &Path, data_dir: &Path) -> Result<usize, String> {
    let mut command = Command::new(program);
    command
        .env("TT_DATA_DIR", data_dir)
        .env_remove("TT_MCP_TOKEN_FILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let answer = || -> Result<usize, String> {
        let (mut stdin, stdout) = child.stdin.take().zip(child.stdout.take()).ok_or("no pipes")?;
        writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let read = BufReader::new(stdout).read_line(&mut line);
            let _ = tx.send(read.map(|_| line));
        });
        let line = rx.recv_timeout(TEST_TIMEOUT).map_err(|_| "the bridge did not answer")?.map_err(|e| e.to_string())?;
        let reply: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        match reply["result"]["tools"].as_array() {
            Some(tools) => Ok(tools.len()),
            None => Err(reply["error"]["message"].as_str().unwrap_or("unexpected answer").to_string()),
        }
    }();
    let _ = child.kill();
    let _ = child.wait();
    answer
}

#[tauri::command]
pub async fn agents_test_connection(agents: Agents<'_>) -> Result<ConnectionTest, String> {
    let data_dir = agents.data_dir().to_path_buf();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let program = capture::sidecar_path("tt-mcp").map_err(|p| p.message)?;
        test_bridge(&program, &data_dir)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(match outcome {
        Ok(tools) => ConnectionTest { ok: true, message: format!("Connected: {tools} tools") },
        Err(message) => ConnectionTest { ok: false, message },
    })
}

#[tauri::command]
pub fn agents_get_audit(agents: Agents, limit: usize) -> Result<Vec<AuditEntry>, String> {
    agents.audit(limit.min(MAX_AUDIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_has_bridge_path_and_token_location() {
        let info = setup_info(Path::new("/opt/tt/tt-mcp"), true, Path::new("/home/u/timetracker/mcp.token"));
        for snippet in &info.snippets {
            assert!(snippet.text.contains("/opt/tt/tt-mcp") && snippet.text.contains("/home/u/timetracker/mcp.token"));
        }
    }
}
