//! The local socket: a named pipe only this user and the system can open (Windows), a `0600` Unix socket elsewhere. One
//! JSON request line per connection, one response line back.

use super::limits::Limiter;
use super::tools::{self, ToolCtx};
use super::{auth, config};
use crate::capture::Emit;
use crate::database::Database;
use crate::tracker::Tracker;
use interprocess::local_socket::traits::{Listener as _, Stream as _};
use interprocess::local_socket::{GenericFilePath, ListenerOptions, Stream, ToFsName};
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use tt_capture_proto::bridge::{self, BridgeError, Request, Response};

const MAX_REQUEST: u64 = 64 * 1024;
/// A client that connects and says nothing holds a thread (named pipes have no read timeout): only this many may.
const MAX_CONNECTIONS: usize = 8;

/// Capture's state for `get_status`.
pub type Status = Box<dyn Fn() -> Value + Send + Sync>;

pub struct Context {
    pub db: Arc<Database>,
    pub tracker: Arc<Tracker>,
    pub data_dir: PathBuf,
    pub emit: Emit,
    pub capture: Status,
    pub limiter: Limiter,
}

/// The listening socket; dropping it closes it.
pub struct Listener {
    endpoint: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

fn bind(endpoint: &str) -> io::Result<interprocess::local_socket::Listener> {
    let options = ListenerOptions::new().name(endpoint.to_fs_name::<GenericFilePath>()?);
    #[cfg(windows)]
    let options = {
        use interprocess::os::windows::local_socket::ListenerOptionsExt;
        options.security_descriptor(user_only()?)
    };
    #[cfg(unix)]
    let options = {
        use interprocess::os::unix::local_socket::ListenerOptionsExt;
        // Left behind by a process that was killed. Only the lock owner gets here.
        match std::fs::remove_file(endpoint) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        options.mode(0o600)
    };
    options.create_sync()
}

/// Full access for the current user and the system, nothing for anybody else.
#[cfg(windows)]
fn user_only() -> io::Result<interprocess::os::windows::security_descriptor::SecurityDescriptor> {
    use interprocess::os::windows::security_descriptor::SecurityDescriptor;
    let sddl = format!("D:P(A;;GA;;;{})(A;;GA;;;SY)", current_user_sid()?);
    let sddl = widestring::U16CString::from_str(sddl).map_err(|e| io::Error::other(e.to_string()))?;
    SecurityDescriptor::deserialize(&sddl)
}

#[cfg(windows)]
fn current_user_sid() -> io::Result<String> {
    use winapi::shared::sddl::ConvertSidToStringSidW;
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::processthreadsapi::{GetCurrentProcess, OpenProcessToken};
    use winapi::um::securitybaseapi::GetTokenInformation;
    use winapi::um::winbase::LocalFree;
    use winapi::um::winnt::{TokenUser, TOKEN_QUERY, TOKEN_USER};

    // SAFETY: every pointer passed is to a live local of the size stated; the token handle and the string the API
    // allocates are released before returning.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        // TOKEN_USER and the SID it points at; u64s for alignment. A SID is at most 68 bytes.
        let mut buffer = [0u64; 32];
        let mut length = 0;
        let found = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            std::mem::size_of_val(&buffer) as u32,
            &mut length,
        );
        let error = io::Error::last_os_error();
        CloseHandle(token);
        if found == 0 {
            return Err(error);
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let length = (0..).take_while(|&i| *text.add(i) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(sid)
    }
}

impl Listener {
    pub fn start(context: Arc<Context>) -> io::Result<Listener> {
        let endpoint = bridge::endpoint(&context.data_dir);
        let socket = bind(&endpoint)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::spawn(move || {
            let open = Arc::new(AtomicUsize::new(0));
            loop {
                let connection = socket.accept();
                if stopped.load(Ordering::SeqCst) {
                    return;
                }
                match connection {
                    Ok(stream) => {
                        if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                            open.fetch_sub(1, Ordering::SeqCst);
                            continue;
                        }
                        let (context, open) = (context.clone(), open.clone());
                        thread::spawn(move || {
                            if let Err(e) = serve(&context, stream) {
                                eprintln!("MCP connection: {e}");
                            }
                            open.fetch_sub(1, Ordering::SeqCst);
                        });
                    }
                    Err(e) => {
                        eprintln!("MCP accept: {e}");
                        thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            }
        });
        Ok(Listener { endpoint, stop, thread: Some(thread) })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // `accept` cannot be interrupted: connect once to wake it.
        let wake = self.endpoint.as_str().to_fs_name::<GenericFilePath>().and_then(Stream::connect);
        if let (Ok(_), Some(thread)) = (wake, self.thread.take()) {
            let _ = thread.join();
        }
    }
}

fn serve(context: &Context, stream: Stream) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    reader.by_ref().take(MAX_REQUEST + 1).read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Ok(());
    }
    let response = handle(context, &line);
    let mut out = serde_json::to_vec(&response)?;
    out.push(b'\n');
    let mut stream = reader.into_inner();
    stream.write_all(&out)?;
    stream.flush()
}

fn refuse(code: &str, message: &str) -> Response {
    Response { v: tt_capture_proto::V, result: None, error: Some(BridgeError { code: code.into(), message: message.into() }) }
}

/// The MCP result of a tool call: the answer (or the typed error) as JSON text.
fn tool_result(outcome: Result<Value, tools::ToolError>) -> Value {
    let (body, is_error) = match outcome {
        Ok(value) => (value, false),
        Err(e) => {
            let mut error = json!({ "code": e.code, "message": e.message });
            if let Some(seconds) = e.retry_after_s {
                error["retry_after_s"] = json!(seconds);
            }
            (json!({ "error": error }), true)
        }
    };
    json!({ "content": [{ "type": "text", "text": body.to_string() }], "isError": is_error })
}

fn handle(context: &Context, line: &[u8]) -> Response {
    if line.len() as u64 > MAX_REQUEST {
        return refuse("invalid_args", "the request is too large");
    }
    let request: Request = match serde_json::from_slice(line) {
        Ok(request) => request,
        Err(_) => return refuse("invalid_args", "unreadable request"),
    };
    if request.v != tt_capture_proto::V {
        return refuse("invalid_args", "this tt-mcp does not match the running TimeTracker");
    }
    let now_ms = chrono::Utc::now().timestamp_millis();
    if !auth::verify(&bridge::token_path(&context.data_dir), &request.token) {
        let tool = if request.method == "tools/list" { "tools/list" } else { "tools/call" };
        tools::audit(&context.db, now_ms, tool, &Value::Null, 0, "unauthorized");
        return refuse("unauthorized", "the access token is missing or out of date");
    }
    let flags = match config::load_mcp(&context.db) {
        Ok(flags) => flags,
        Err(e) => return refuse("internal", &e),
    };
    if !flags.enabled {
        return refuse("disabled", "agent access is turned off in TimeTracker");
    }
    let result = match request.method.as_str() {
        "tools/list" => tools::list(flags),
        "tools/call" => {
            let ctx = ToolCtx {
                db: &context.db,
                tracker: &context.tracker,
                flags,
                now_ms,
                limiter: &context.limiter,
                capture: &*context.capture,
                notify: &*context.emit,
            };
            let name = request.params["name"].as_str().unwrap_or_default();
            tool_result(tools::call(&ctx, name, &request.params["arguments"]))
        }
        _ => return refuse("invalid_args", "unknown method"),
    };
    Response { v: tt_capture_proto::V, result: Some(result), error: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::{self, Server};
    use crate::speech::SpeechSignal;
    use config::McpConfig;
    use rusqlite::Connection;
    use std::sync::atomic::AtomicU32;
    use std::sync::Mutex;

    struct Fixture {
        db: Arc<Database>,
        server: Server,
        data_dir: PathBuf,
    }

    impl Fixture {
        fn new() -> Fixture {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
            db.init().unwrap();
            let db = Arc::new(db);
            let speech = Arc::new(SpeechSignal::default());
            let tracker = Arc::new(Tracker::new(db.clone(), None, speech.clone()));
            let data_dir =
                std::env::temp_dir().join(format!("tt-mcp-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
            let emit: Emit = Arc::new(|_, _| {});
            let capture = crate::capture::Manager::spawn(crate::capture::Deps {
                db: db.clone(),
                tracker: tracker.clone(),
                speech,
                data_dir: data_dir.clone(),
                emit: emit.clone(),
                launch: crate::capture::tt_hear_launch(data_dir.clone()),
            })
            .unwrap();
            let server = Server::new(mcp::Deps { db: db.clone(), tracker, capture, data_dir: data_dir.clone(), emit });
            Fixture { db, server, data_dir }
        }

        fn token(&self) -> String {
            std::fs::read_to_string(bridge::token_path(&self.data_dir)).unwrap()
        }

        /// One request over the real socket.
        fn ask(&self, token: &str) -> io::Result<Response> {
            let endpoint = bridge::endpoint(&self.data_dir);
            let mut stream = Stream::connect(endpoint.as_str().to_fs_name::<GenericFilePath>()?)?;
            let request = Request { v: 1, token: token.into(), method: "tools/list".into(), params: Value::Null };
            writeln!(stream, "{}", serde_json::to_string(&request)?)?;
            let mut line = String::new();
            BufReader::new(stream).read_line(&mut line)?;
            Ok(serde_json::from_str(&line)?)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.data_dir);
        }
    }

    const ON: McpConfig = McpConfig { enabled: true, transcripts: false, write: false };

    #[test]
    fn off_by_default() {
        let fixture = Fixture::new();
        fixture.server.apply().unwrap();
        assert!(!fixture.server.is_listening());
        assert!(fixture.ask("anything").is_err());
        fixture.server.set_config(ON).unwrap();
        let response = fixture.ask(&fixture.token()).unwrap();
        assert!(response.result.unwrap()["tools"].is_array());
        fixture.server.set_config(McpConfig::default()).unwrap();
        assert!(!fixture.server.is_listening() && fixture.ask("anything").is_err());
    }

    #[test]
    fn bad_or_rotated_token_refused_and_audited() {
        let fixture = Fixture::new();
        fixture.server.set_config(ON).unwrap();
        let old = fixture.token();
        assert_eq!(fixture.ask("wrong").unwrap().error.unwrap().code, "unauthorized");
        fixture.server.rotate_token().unwrap();
        assert_eq!(fixture.ask(&old).unwrap().error.unwrap().code, "unauthorized");
        assert_eq!(fixture.ask(&fixture.token()).unwrap().error, None);
        let log = fixture.db.list_audit(10).unwrap();
        assert_eq!(log.iter().filter(|e| e.outcome == "unauthorized").count(), 2);
    }
}
