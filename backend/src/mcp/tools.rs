//! The tools agents can call. Dispatch reaches the database reads below, four safe writes, and nothing else: there is no
//! way from here to capture, settings, consent or deletion.

use super::envelope::{optional, untrusted, NOTICE};
use super::limits::Limiter;
use crate::capture::config::McpConfig;
use crate::database::mcp_audit::AuditEntry;
use crate::database::transcripts::SegmentQuery;
use crate::database::{Category, Database};
use crate::tracker::Tracker;
use chrono::{DateTime, Local, SecondsFormat};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use tt_capture_proto::Source;

const MAX_BYTES: usize = 65_536;
/// Room for the keys, the notice, the cursor and the protocol wrapper around the items.
const WRAPPER_BYTES: usize = 1_536;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;
const MAX_TEXT_CHARS: usize = 4_000;
/// What a single item is cut to when it alone would not fit.
const SHORT_TEXT_CHARS: usize = 500;
const WRITE_TOOLS: [&str; 4] = ["pause_tracking", "resume_tracking", "add_manual_entry", "set_activity_category"];

pub struct ToolCtx<'a> {
    pub db: &'a Database,
    pub tracker: &'a Tracker,
    pub flags: McpConfig,
    pub now_ms: i64,
    pub limiter: &'a Limiter,
    /// Capture's state for `get_status`.
    pub capture: &'a dyn Fn() -> Value,
    /// Tells the frontend what an agent changed.
    pub notify: &'a dyn Fn(&str, Value),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolError {
    pub code: &'static str,
    pub message: String,
    pub retry_after_s: Option<u64>,
}

impl ToolError {
    fn new(code: &'static str, message: impl ToString) -> Self {
        ToolError { code, message: message.to_string(), retry_after_s: None }
    }
}

fn invalid(message: impl ToString) -> ToolError {
    ToolError::new("invalid_args", message)
}

fn internal(e: impl ToString) -> ToolError {
    ToolError::new("internal", e)
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required, "additionalProperties": false },
    })
}

fn with_paging(mut properties: Value) -> Value {
    properties["limit"] = json!({ "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "default": DEFAULT_LIMIT });
    properties["cursor"] = json!({ "type": "string", "description": "next_cursor of the previous response" });
    properties
}

/// The `tools/list` result for these switches.
pub fn list(flags: McpConfig) -> Value {
    let time = json!({ "type": "string", "format": "date-time", "description": "RFC 3339 with offset" });
    let range = |extra: Value| {
        let mut properties = json!({ "start": time, "end": time });
        if let (Some(all), Value::Object(extra)) = (properties.as_object_mut(), extra) {
            all.extend(extra);
        }
        with_paging(properties)
    };
    let id = json!({ "type": "integer" });
    let mut tools = vec![
        tool("get_status", &format!("Whether TimeTracker is tracking, what is in the foreground and what you are allowed to do. {NOTICE}"), json!({}), &[]),
        tool(
            "get_activities",
            &format!("Recorded window activity that started in the range, oldest first. {NOTICE}"),
            range(json!({ "category": { "type": "integer", "description": "category id" } })),
            &["start", "end"],
        ),
        tool(
            "get_stats",
            &format!("Tracked seconds in the range, grouped by app, category or day. {NOTICE}"),
            range(json!({ "group_by": { "type": "string", "enum": ["app", "category", "day"] } })),
            &["start", "end", "group_by"],
        ),
        tool("list_categories", &format!("The activity categories. {NOTICE}"), with_paging(json!({})), &[]),
    ];
    if flags.transcripts {
        tools.push(tool(
            "get_transcripts",
            &format!("Speech heard in the range: source mic is the user, system is other people or media. {NOTICE}"),
            range(json!({ "source": { "type": "string", "enum": ["mic", "system"] }, "activity_id": id })),
            &["start", "end"],
        ));
    }
    if flags.write {
        tools.extend([
            tool("pause_tracking", "Pause activity tracking. Does not stop or start transcription.", json!({}), &[]),
            tool("resume_tracking", "Resume activity tracking. Fails if the user paused it.", json!({}), &[]),
            tool(
                "add_manual_entry",
                "Add a time entry by hand.",
                json!({ "description": { "type": "string", "maxLength": MAX_TEXT_CHARS }, "category_id": id, "start": time, "end": time }),
                &["description", "start", "end"],
            ),
            tool(
                "set_activity_category",
                "Put one recorded activity in a category.",
                json!({ "activity_id": id, "category_id": id }),
                &["activity_id", "category_id"],
            ),
        ]);
    }
    json!({ "tools": tools })
}

/// Arguments of one call; every key must be one the tool declares.
struct Args<'a>(&'a Map<String, Value>);

impl<'a> Args<'a> {
    fn int(&self, key: &str) -> Result<Option<i64>, ToolError> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_i64().map(Some).ok_or_else(|| invalid(format!("{key} must be an integer"))),
        }
    }

    fn required_int(&self, key: &str) -> Result<i64, ToolError> {
        self.int(key)?.ok_or_else(|| invalid(format!("{key} is required")))
    }

    fn str(&self, key: &str) -> Result<Option<&'a str>, ToolError> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_str().map(Some).ok_or_else(|| invalid(format!("{key} must be a string"))),
        }
    }

    /// Epoch milliseconds.
    fn time(&self, key: &str) -> Result<i64, ToolError> {
        let text = self.str(key)?.ok_or_else(|| invalid(format!("{key} is required")))?;
        DateTime::parse_from_rfc3339(text)
            .map(|t| t.timestamp_millis())
            .map_err(|_| invalid(format!("{key} must be an RFC 3339 time with offset")))
    }

    fn range(&self) -> Result<(i64, i64), ToolError> {
        let (start, end) = (self.time("start")?, self.time("end")?);
        if end < start {
            return Err(invalid("end is before start"));
        }
        Ok((start, end))
    }

    fn limit(&self) -> Result<usize, ToolError> {
        match self.int("limit")? {
            None => Ok(DEFAULT_LIMIT),
            Some(n) if n >= 1 => Ok(usize::try_from(n).map_or(MAX_LIMIT, |n| n.min(MAX_LIMIT))),
            Some(_) => Err(invalid("limit must be at least 1")),
        }
    }

    fn offset(&self) -> Result<usize, ToolError> {
        self.str("cursor")?.map_or(Ok(0), |c| c.parse().map_err(|_| invalid("unknown cursor")))
    }
}

fn local(ms: i64, format: SecondsFormat) -> Value {
    DateTime::from_timestamp_millis(ms).map_or(Value::Null, |t| json!(t.with_timezone(&Local).to_rfc3339_opts(format, false)))
}

/// Bytes `value` takes once it is text inside the tool result.
fn wire_len(value: &Value) -> usize {
    serde_json::to_string(&value.to_string()).map_or(MAX_BYTES, |s| s.len())
}

/// Up to `limit` of `rows`, stopping before the response would pass 64 KiB. `rows` holds more than what is returned
/// exactly when there is a next page; `cursor(taken, last)` names it.
fn page<T>(
    rows: &[T],
    limit: usize,
    render: impl Fn(&T, usize) -> Value,
    cursor: impl Fn(usize, &T) -> String,
) -> (Vec<Value>, Value) {
    let mut items = Vec::new();
    let mut bytes = WRAPPER_BYTES;
    for row in rows.iter().take(limit) {
        let mut item = render(row, MAX_TEXT_CHARS);
        let mut size = wire_len(&item);
        if bytes + size > MAX_BYTES {
            if !items.is_empty() {
                break;
            }
            item = render(row, SHORT_TEXT_CHARS);
            size = wire_len(&item);
        }
        bytes += size;
        items.push(item);
    }
    let next = match items.len().checked_sub(1) {
        Some(last) if items.len() < rows.len() => json!(cursor(items.len(), &rows[last])),
        _ => Value::Null,
    };
    (items, next)
}

/// `page` over a list that is all in memory, with offset cursors.
fn page_all<T>(rows: &[T], args: &Args, render: impl Fn(&T, usize) -> Value) -> Result<(Vec<Value>, Value), ToolError> {
    let offset = args.offset()?;
    let rest = rows.get(offset..).unwrap_or(&[]);
    Ok(page(rest, args.limit()?, render, |taken, _| (offset + taken).to_string()))
}

fn categories(db: &Database) -> Result<HashMap<i64, Category>, ToolError> {
    Ok(db.get_categories().map_err(internal)?.into_iter().map(|c| (c.id, c)).collect())
}

fn require_category(db: &Database, id: i64) -> Result<(), ToolError> {
    if categories(db)?.contains_key(&id) {
        Ok(())
    } else {
        Err(ToolError::new("not_found", format!("no category {id}")))
    }
}

fn tracking(tracker: &Tracker) -> &'static str {
    if tracker.is_user_paused() {
        "paused_by_user"
    } else if tracker.is_paused() {
        "paused_by_agent"
    } else {
        "tracking"
    }
}

fn get_status(ctx: &ToolCtx) -> Value {
    let current = ctx.tracker.current_window().map(|w| {
        json!({ "app": untrusted(&w.app_name, MAX_TEXT_CHARS), "title": optional(w.title.as_deref(), MAX_TEXT_CHARS) })
    });
    json!({
        "time": local(ctx.now_ms, SecondsFormat::Secs),
        "tracking": tracking(ctx.tracker),
        "idle": ctx.tracker.is_idle(),
        "current_activity": current,
        "capture": (ctx.capture)(),
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": { "transcripts": ctx.flags.transcripts, "write": ctx.flags.write },
        "notice": NOTICE,
    })
}

fn get_activities(ctx: &ToolCtx, args: &Args) -> Result<Value, ToolError> {
    let (start, end) = args.range()?;
    let (limit, offset) = (args.limit()?, args.offset()?);
    let category = args.int("category")?;
    let rows = ctx
        .db
        .get_activities(
            start.div_euclid(1000),
            end.div_euclid(1000),
            Some(limit as i64 + 1),
            Some(i64::try_from(offset).map_err(|_| invalid("unknown cursor"))?),
            None,
            category.as_ref().map(std::slice::from_ref),
        )
        .map_err(internal)?;
    let names = categories(ctx.db)?;
    let (activities, next_cursor) = page(
        &rows,
        limit,
        |a, max| {
            json!({
                "id": a.id,
                "app": untrusted(&a.app_name, max),
                "title": optional(a.window_title.as_deref(), max),
                "domain": optional(a.domain.as_deref(), max),
                "category_id": a.category_id,
                "category": optional(a.category_id.and_then(|id| names.get(&id)).map(|c| c.name.as_str()), max),
                "started_at": local(a.started_at * 1000, SecondsFormat::Secs),
                "duration_sec": a.duration_sec,
                "idle": a.is_idle,
            })
        },
        |taken, _| (offset + taken).to_string(),
    );
    Ok(json!({ "activities": activities, "next_cursor": next_cursor, "notice": NOTICE }))
}

fn get_stats(ctx: &ToolCtx, args: &Args) -> Result<Value, ToolError> {
    let (start, end) = args.range()?;
    let (start, end) = (start.div_euclid(1000), end.div_euclid(1000));
    let group_by = args.str("group_by")?.unwrap_or_default();
    let stats = ctx.db.get_stats_for_range(start, end).map_err(internal)?;
    let (groups, next_cursor) = match group_by {
        "app" => page_all(&stats.app_breakdown, args, |(app, seconds), max| {
            json!({ "app": untrusted(app, max), "seconds": seconds })
        })?,
        "category" => page_all(&stats.category_breakdown, args, |(id, name, _, seconds), max| {
            json!({ "category_id": id, "category": untrusted(name, max), "seconds": seconds })
        })?,
        "day" => {
            let mut days = BTreeMap::new();
            for a in ctx.db.get_activities(start, end, None, None, Some(true), None).map_err(internal)? {
                if let Some(at) = DateTime::from_timestamp(a.started_at, 0) {
                    *days.entry(at.with_timezone(&Local).date_naive()).or_insert(0) += a.duration_sec;
                }
            }
            let days: Vec<_> = days.into_iter().collect();
            page_all(&days, args, |(date, seconds), _| json!({ "date": date.to_string(), "seconds": seconds }))?
        }
        _ => return Err(invalid("group_by must be app, category or day")),
    };
    Ok(json!({
        "group_by": group_by,
        "total_seconds": stats.total_seconds,
        "productive_seconds": stats.productive_seconds,
        "groups": groups,
        "next_cursor": next_cursor,
        "notice": NOTICE,
    }))
}

fn list_categories(ctx: &ToolCtx, args: &Args) -> Result<Value, ToolError> {
    let all = ctx.db.get_categories().map_err(internal)?;
    let (categories, next_cursor) = page_all(&all, args, |c, max| {
        json!({ "id": c.id, "name": untrusted(&c.name, max), "productive": c.is_productive })
    })?;
    Ok(json!({ "categories": categories, "next_cursor": next_cursor, "notice": NOTICE }))
}

fn get_transcripts(ctx: &ToolCtx, args: &Args) -> Result<Value, ToolError> {
    let (start_ms, end_ms) = args.range()?;
    let limit = args.limit()?;
    let source = match args.str("source")? {
        Some(s) => Some(Source::parse(s).ok_or_else(|| invalid("source must be mic or system"))?),
        None => None,
    };
    let after = match args.str("cursor")? {
        Some(c) => Some(
            c.split_once(':')
                .and_then(|(at, id)| Some((at.parse().ok()?, id.parse().ok()?)))
                .ok_or_else(|| invalid("unknown cursor"))?,
        ),
        None => None,
    };
    let query = SegmentQuery { start_ms, end_ms, source, activity_id: args.int("activity_id")?, after, limit: limit + 1 };
    let rows = ctx.db.list_segments(&query).map_err(internal)?;
    let (segments, next_cursor) = page(
        &rows,
        limit,
        |s, max| {
            json!({
                "id": s.id,
                "session_id": s.session_id,
                "source": s.source,
                "started_at": local(s.started_at_ms, SecondsFormat::Millis),
                "ended_at": local(s.ended_at_ms, SecondsFormat::Millis),
                "lang": s.lang,
                "text": untrusted(&s.text, max),
                "activity_id": s.activity_id,
            })
        },
        |_, last| format!("{}:{}", last.started_at_ms, last.id),
    );
    Ok(json!({ "segments": segments, "next_cursor": next_cursor, "notice": NOTICE }))
}

fn add_manual_entry(ctx: &ToolCtx, args: &Args) -> Result<Value, ToolError> {
    let description = args.str("description")?.map(str::trim).filter(|d| !d.is_empty());
    let description = description.ok_or_else(|| invalid("description is required"))?;
    if description.chars().count() > MAX_TEXT_CHARS {
        return Err(invalid("description is too long"));
    }
    let (start, end) = args.range()?;
    if end - start < 1000 {
        return Err(invalid("the entry must last at least a second"));
    }
    let category = args.int("category_id")?;
    if let Some(id) = category {
        require_category(ctx.db, id)?;
    }
    let id = ctx.db.add_manual_entry(Some(description), category, start / 1000, end / 1000).map_err(internal)?;
    (ctx.notify)("activity-updated", json!({ "kind": "manual_entry", "id": id }));
    Ok(json!({ "id": id }))
}

fn set_activity_category(ctx: &ToolCtx, args: &Args) -> Result<Value, ToolError> {
    let (activity, category) = (args.required_int("activity_id")?, args.required_int("category_id")?);
    if ctx.db.get_activity_by_id(activity).map_err(internal)?.is_none() {
        return Err(ToolError::new("not_found", format!("no activity {activity}")));
    }
    require_category(ctx.db, category)?;
    ctx.db.update_activity_category(activity, Some(category)).map_err(internal)?;
    (ctx.notify)("activity-updated", json!({ "kind": "activity", "id": activity }));
    Ok(json!({ "activity_id": activity, "category_id": category }))
}

fn tracking_changed(ctx: &ToolCtx) -> Value {
    (ctx.notify)("tracking-changed", json!({ "isPaused": ctx.tracker.is_paused() }));
    json!({ "tracking": tracking(ctx.tracker) })
}

fn dispatch(ctx: &ToolCtx, name: &str, args: &Value) -> Result<Value, ToolError> {
    if !ctx.flags.enabled {
        return Err(ToolError::new("disabled", "agent access is turned off in TimeTracker"));
    }
    if !ctx.flags.write && WRITE_TOOLS.contains(&name) {
        return Err(ToolError::new("disabled", "changing data is turned off in TimeTracker (Settings, Agents)"));
    }
    let tools = list(ctx.flags);
    let schema = tools["tools"]
        .as_array()
        .and_then(|all| all.iter().find(|t| t["name"] == name))
        .ok_or_else(|| ToolError::new("unknown_tool", "no such tool"))?;
    let none = Map::new();
    let args = match args {
        Value::Null => Args(&none),
        Value::Object(map) => Args(map),
        _ => return Err(invalid("arguments must be an object")),
    };
    if args.0.keys().any(|k| schema["inputSchema"]["properties"].get(k).is_none()) {
        return Err(invalid("unknown argument"));
    }
    match name {
        "get_status" => Ok(get_status(ctx)),
        "get_activities" => get_activities(ctx, &args),
        "get_stats" => get_stats(ctx, &args),
        "list_categories" => list_categories(ctx, &args),
        "get_transcripts" => get_transcripts(ctx, &args),
        "pause_tracking" => {
            ctx.tracker.pause_by_agent();
            Ok(tracking_changed(ctx))
        }
        "resume_tracking" => {
            ctx.tracker
                .resume_by_agent()
                .map_err(|_| ToolError::new("paused_by_user", "the user paused tracking; only they can resume it"))?;
            Ok(tracking_changed(ctx))
        }
        "add_manual_entry" => add_manual_entry(ctx, &args),
        "set_activity_category" => set_activity_category(ctx, &args),
        _ => Err(ToolError::new("unknown_tool", "no such tool")),
    }
}

/// The arguments without free text: keys the tools know, numbers, times and enum values.
fn summarize(args: &Value) -> String {
    let Value::Object(map) = args else { return "{}".into() };
    let mut out = Map::new();
    let mut unknown = 0;
    for (key, value) in map {
        let safe: fn(&str) -> bool = match key.as_str() {
            "start" | "end" => |s| DateTime::parse_from_rfc3339(s).is_ok(),
            "group_by" => |s| matches!(s, "app" | "category" | "day"),
            "source" => |s| matches!(s, "mic" | "system"),
            "cursor" => |s| s.len() <= 40 && s.bytes().all(|b| b.is_ascii_digit() || b == b':'),
            "category" | "category_id" | "activity_id" | "limit" | "description" => |_| false,
            _ => {
                unknown += 1;
                continue;
            }
        };
        let value = match value {
            Value::String(s) if !safe(s) => json!(format!("<{} chars>", s.chars().count())),
            Value::Array(_) | Value::Object(_) => json!("<object>"),
            other => other.clone(),
        };
        out.insert(key.clone(), value);
    }
    if unknown > 0 {
        out.insert("unknown_keys".into(), json!(unknown));
    }
    Value::Object(out).to_string()
}

/// Writes one audit row; a failure to do so is logged, not passed to the caller.
pub fn audit(db: &Database, at_ms: i64, tool: &str, args: &Value, result_bytes: usize, outcome: &str) {
    let entry = AuditEntry {
        at_ms,
        tool: tool.into(),
        args_summary: summarize(args),
        result_bytes: result_bytes as i64,
        outcome: outcome.into(),
    };
    if let Err(e) = db.insert_audit(&entry) {
        eprintln!("Failed to audit an agent call: {e}");
    }
}

/// The tool's name as the audit log may hold it: a made-up one is free text.
fn known_name(name: &str) -> &str {
    let all = McpConfig { enabled: true, transcripts: true, write: true };
    let known = list(all)["tools"].as_array().is_some_and(|tools| tools.iter().any(|t| t["name"] == name));
    if known {
        name
    } else {
        "<unknown>"
    }
}

/// Runs one tool call: rate limit, dispatch, audit.
pub fn call(ctx: &ToolCtx, name: &str, args: &Value) -> Result<Value, ToolError> {
    let result = match ctx.limiter.admit(ctx.now_ms) {
        Ok(()) => dispatch(ctx, name, args),
        Err(wait) => Err(ToolError { retry_after_s: Some(wait), ..ToolError::new("rate_limited", "too many calls") }),
    };
    let (bytes, outcome) = match &result {
        Ok(value) => (value.to_string().len(), "ok"),
        Err(e) => (0, e.code),
    };
    audit(ctx.db, ctx.now_ms, known_name(name), args, bytes, outcome);
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::database::transcripts::NewSegment;
    use rusqlite::Connection;
    use std::sync::{Arc, Mutex};

    const OFF: McpConfig = McpConfig { enabled: true, transcripts: false, write: false };
    const ALL: McpConfig = McpConfig { enabled: true, transcripts: true, write: true };
    const NOW: i64 = 1_800_000_000_000;

    pub(crate) struct Harness {
        pub db: Arc<Database>,
        pub tracker: Tracker,
        flags: McpConfig,
        limiter: Limiter,
        events: Mutex<Vec<String>>,
    }

    pub(crate) fn call_as(db: &Database, tracker: &Tracker, flags: McpConfig, name: &str, args: Value) -> Result<Value, ToolError> {
        let limiter = Limiter::default();
        let ctx =
            ToolCtx { db, tracker, flags, now_ms: NOW, limiter: &limiter, capture: &|| Value::Null, notify: &|_, _| {} };
        call(&ctx, name, &args)
    }

    impl Harness {
        pub(crate) fn new(flags: McpConfig) -> Harness {
            let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
            db.init().unwrap();
            let db = Arc::new(db);
            Harness {
                tracker: Tracker::new(db.clone(), None, Arc::default()),
                db,
                flags,
                limiter: Limiter::default(),
                events: Mutex::default(),
            }
        }

        pub(crate) fn call(&self, name: &str, args: Value) -> Result<Value, ToolError> {
            let ctx = ToolCtx {
                db: &self.db,
                tracker: &self.tracker,
                flags: self.flags,
                now_ms: NOW,
                limiter: &self.limiter,
                capture: &|| json!({ "running": false }),
                notify: &|event, _| self.events.lock().unwrap().push(event.to_string()),
            };
            call(&ctx, name, &args)
        }
    }

    fn names(flags: McpConfig) -> Vec<String> {
        list(flags)["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
    }

    fn code(result: Result<Value, ToolError>) -> &'static str {
        result.unwrap_err().code
    }

    const EPOCH_DAY: [&str; 2] = ["1970-01-01T00:00:00Z", "1970-01-02T00:00:00Z"];

    fn day() -> Value {
        json!({ "start": EPOCH_DAY[0], "end": EPOCH_DAY[1] })
    }

    #[test]
    fn read_tools_return_data() {
        let harness = Harness::new(OFF);
        harness.db.upsert_activity("editor.exe", Some("main.rs"), None, 1000).unwrap();
        let status = harness.call("get_status", json!({})).unwrap();
        assert_eq!((status["tracking"].as_str(), &status["capture"]["running"]), (Some("tracking"), &json!(false)));
        let activities = harness.call("get_activities", day()).unwrap();
        assert_eq!(activities["activities"][0]["app"], json!({ "untrusted_text": "editor.exe" }));
        assert_eq!(activities["next_cursor"], Value::Null);
        for group_by in ["app", "category", "day"] {
            let mut args = day();
            args["group_by"] = json!(group_by);
            let stats = harness.call("get_stats", args).unwrap();
            assert_eq!((&stats["total_seconds"], &stats["groups"][0]["seconds"]), (&json!(5), &json!(5)), "{group_by}");
        }
        let categories = harness.call("list_categories", json!({})).unwrap();
        assert!(!categories["categories"].as_array().unwrap().is_empty());
        assert_eq!(code(harness.call("get_activities", json!({ "start": "yesterday", "end": "today" }))), "invalid_args");
    }

    #[test]
    fn transcripts_tool_hidden_without_opt_in() {
        assert!(!names(OFF).contains(&"get_transcripts".to_string()));
        assert!(names(ALL).contains(&"get_transcripts".to_string()));
        assert_eq!(code(Harness::new(OFF).call("get_transcripts", day())), "unknown_tool");
    }

    #[test]
    fn writes_disabled_by_default() {
        let harness = Harness::new(OFF);
        for name in WRITE_TOOLS {
            assert!(!names(OFF).contains(&name.to_string()));
            assert_eq!(code(harness.call(name, json!({}))), "disabled");
        }
        assert!(!harness.tracker.is_paused());
    }

    #[test]
    fn write_tools_change_data_and_respect_the_user_pause() {
        let harness = Harness::new(ALL);
        assert_eq!(harness.call("pause_tracking", json!({})).unwrap()["tracking"], "paused_by_agent");
        assert_eq!(harness.call("resume_tracking", json!({})).unwrap()["tracking"], "tracking");
        harness.tracker.pause();
        assert_eq!(code(harness.call("resume_tracking", json!({}))), "paused_by_user");

        let activity = harness.db.upsert_activity("editor.exe", None, None, 1000).unwrap();
        let category = harness.db.get_categories().unwrap()[0].id;
        harness.call("set_activity_category", json!({ "activity_id": activity, "category_id": category })).unwrap();
        assert_eq!(harness.db.get_activity_by_id(activity).unwrap().unwrap().category_id, Some(category));
        assert_eq!(
            code(harness.call("set_activity_category", json!({ "activity_id": 999, "category_id": category }))),
            "not_found"
        );
        let mut entry = day();
        entry["description"] = json!("review");
        harness.call("add_manual_entry", entry).unwrap();
        assert_eq!(harness.db.get_manual_entries(0, 100_000).unwrap().len(), 1);
        assert_eq!(*harness.events.lock().unwrap(), ["tracking-changed", "tracking-changed", "activity-updated", "activity-updated"]);
    }

    #[test]
    fn no_tool_touches_capture() {
        let allowed = [
            "get_status",
            "get_activities",
            "get_stats",
            "list_categories",
            "get_transcripts",
            "pause_tracking",
            "resume_tracking",
            "add_manual_entry",
            "set_activity_category",
        ];
        assert_eq!(names(ALL), allowed);
        let harness = Harness::new(ALL);
        for name in ["capture_set_enabled", "set_setting", "delete_transcripts"] {
            assert_eq!(code(harness.call(name, json!({}))), "unknown_tool");
        }
    }

    #[test]
    fn limits_cursor_and_64k() {
        let harness = Harness::new(ALL);
        let session = harness.db.start_session("m", None, None, 0).unwrap();
        let text = "\"quoted\" ".repeat(1000);
        for seq in 0..30 {
            harness
                .db
                .insert_segment(NewSegment {
                    session_id: session,
                    seq,
                    source: Source::Mic,
                    started_at_ms: seq as i64,
                    ended_at_ms: seq as i64 + 1,
                    text: &text,
                    lang: "en",
                })
                .unwrap();
        }
        let mut seen = Vec::new();
        let mut args = day();
        loop {
            let result = harness.call("get_transcripts", args.clone()).unwrap();
            assert!(wire_len(&result) <= MAX_BYTES, "{}", wire_len(&result));
            for segment in result["segments"].as_array().unwrap() {
                assert_eq!(segment["text"]["truncated"], true);
                seen.push(segment["id"].as_i64().unwrap());
            }
            match result["next_cursor"].as_str() {
                Some(cursor) => args["cursor"] = json!(cursor),
                None => break,
            }
        }
        assert_eq!(seen, (1..=30).collect::<Vec<i64>>());
        let mut two = day();
        two["limit"] = json!(2);
        let first = harness.call("get_transcripts", two).unwrap();
        assert_eq!(first["segments"].as_array().unwrap().len(), 2);
        assert_eq!(first["next_cursor"], "1:2");
    }

    #[test]
    fn schema_snapshot() {
        let snapshot: Value = serde_json::from_str(include_str!("tools.snapshot.json")).unwrap();
        assert_eq!(list(ALL), snapshot, "the tool contract changed; update tools.snapshot.json on purpose");
    }

    #[test]
    fn audit_has_no_free_text() {
        let harness = Harness::new(ALL);
        let mut args = day();
        args["description"] = json!("secret plans");
        harness.call("add_manual_entry", args).unwrap();
        let _ = harness.call("secret tool", json!({ "secret key": "secret value" }));
        let log = harness.db.list_audit(10).unwrap();
        assert_eq!((log[0].tool.as_str(), log[0].outcome.as_str()), ("<unknown>", "unknown_tool"));
        assert!(log[1].args_summary.contains("<12 chars>") && log[1].args_summary.contains(EPOCH_DAY[0]));
        assert!(log.iter().all(|e| !format!("{e:?}").contains("secret")));
    }
}
