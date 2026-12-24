//! Access for agents on this machine, through `tt-mcp`. The server listens only while the user turned it on and this
//! instance owns capture; every request must carry the token.

pub mod auth;
pub mod envelope;
pub mod limits;
pub mod server;
pub mod tools;

use crate::capture::{self, config, Emit};
use crate::database::Database;
use crate::tracker::Tracker;
use config::McpConfig;
use limits::Limiter;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tt_capture_proto::bridge;

pub struct Deps {
    pub db: Arc<Database>,
    pub tracker: Arc<Tracker>,
    pub capture: Arc<capture::Manager>,
    pub data_dir: PathBuf,
    pub emit: Emit,
}

pub struct Server {
    context: Arc<server::Context>,
    owner: bool,
    listener: Mutex<Option<server::Listener>>,
}

impl Server {
    pub fn new(deps: Deps) -> Server {
        let Deps { db, tracker, capture, data_dir, emit } = deps;
        let owner = capture.owns_lock();
        let status: server::Status = Box::new(move || {
            let state = capture.snapshot();
            json!({ "enabled": state.enabled, "running": state.running, "phase": state.phase })
        });
        let context = server::Context { db, tracker, data_dir, emit, capture: status, limiter: Limiter::default() };
        Server { context: Arc::new(context), owner, listener: Mutex::new(None) }
    }

    /// Starts or stops listening to match the setting.
    pub fn apply(&self) -> Result<(), String> {
        let wanted = self.owner && config::load_mcp(&self.context.db)?.enabled;
        let mut listener = self.listener.lock().unwrap();
        if !wanted {
            *listener = None;
        } else if listener.is_none() {
            let token = bridge::token_path(&self.context.data_dir);
            if !token.is_file() {
                auth::rotate(&token)?;
            }
            *listener = Some(server::Listener::start(self.context.clone()).map_err(|e| format!("MCP socket: {e}"))?);
        }
        Ok(())
    }

    pub fn config(&self) -> Result<McpConfig, String> {
        config::load_mcp(&self.context.db)
    }

    pub fn set_config(&self, config: McpConfig) -> Result<(), String> {
        config::save_mcp(&self.context.db, config)?;
        self.apply()
    }

    pub fn is_listening(&self) -> bool {
        self.listener.lock().unwrap().is_some()
    }

    pub fn rotate_token(&self) -> Result<(), String> {
        auth::rotate(&bridge::token_path(&self.context.data_dir))
    }

    pub fn data_dir(&self) -> &std::path::Path {
        &self.context.data_dir
    }

    pub fn audit(&self, limit: usize) -> Result<Vec<crate::database::mcp_audit::AuditEntry>, String> {
        self.context.db.list_audit(limit).map_err(|e| e.to_string())
    }
}
