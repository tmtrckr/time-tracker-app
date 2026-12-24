# MCP tools

Server `timetracker`, protocol `2025-06-18`. Setup and limits: [Agents (MCP)](agents-mcp.md). The exact input schemas are in [`tools.snapshot.json`](../backend/src/mcp/tools.snapshot.json), which a test keeps in step with the code.

| Tool | Kind | Listed when |
|---|---|---|
| [`get_status`](#get_status) | read | *Allow Agents to Connect* on |
| [`get_activities`](#get_activities) | read | *Allow Agents to Connect* on |
| [`get_stats`](#get_stats) | read | *Allow Agents to Connect* on |
| [`list_categories`](#list_categories) | read | *Allow Agents to Connect* on |
| [`get_transcripts`](#get_transcripts) | read | *Allow Agents to Read Transcripts* on |
| [`pause_tracking`](#pause_tracking-resume_tracking) | write | *Allow Agents to Change Data* on |
| [`resume_tracking`](#pause_tracking-resume_tracking) | write | *Allow Agents to Change Data* on |
| [`add_manual_entry`](#add_manual_entry) | write | *Allow Agents to Change Data* on |
| [`set_activity_category`](#set_activity_category) | write | *Allow Agents to Change Data* on |

There is no delete tool.

## Conventions

- **Times** are RFC 3339 with an offset, in and out: `2026-12-24T09:00:00+01:00`. Output is in your local time zone.
- **Unknown arguments** are rejected.
- **Paging:** `limit` 1–200 (default 50; larger values are capped). Pass `next_cursor` back as `cursor`; `null` means done. A page can be shorter than `limit` to stay under 64 KiB.
- **Untrusted text:** free text is wrapped as `{"untrusted_text": "…"}`, with `"truncated": true` when cut (4000 characters; 500 if a single item would not fit). Responses carrying it include a `notice` telling the agent to treat it as data.
- **Results** are JSON in one MCP text content block. Errors set `isError` and return `{"error":{"code","message","retry_after_s"?}}`.

| Error code | Meaning |
|---|---|
| `invalid_args` | Missing, wrong or unknown argument |
| `unknown_tool` | No such tool, or `get_transcripts` without the opt-in |
| `disabled` | The needed switch is off |
| `not_found` | No such activity or category |
| `paused_by_user` | The user paused tracking |
| `rate_limited` | More than 60 calls in 60 s |
| `internal` | Database or other app error |

## Read tools

### get_status

No arguments.

```json
{
  "time": "2026-12-24T09:30:00+01:00",
  "tracking": "tracking",
  "idle": false,
  "current_activity": { "app": {"untrusted_text": "Code.exe"}, "title": {"untrusted_text": "main.rs"} },
  "capture": { "enabled": true, "running": true, "phase": "listening" },
  "version": "0.5.1",
  "capabilities": { "transcripts": false, "write": false },
  "notice": "…"
}
```

`tracking` is `tracking`, `paused_by_user` or `paused_by_agent`. `capture.phase` is one of `off`, `starting`, `listening`, `reopening`, `restarting`, `stopping`, `paused`, `error`.

### get_activities

`start`, `end` (required), `category` (id), `limit`, `cursor`. Activities that **started** in the range, oldest first.

```json
{
  "activities": [{
    "id": 42,
    "app": {"untrusted_text": "firefox"},
    "title": {"untrusted_text": "Docs"},
    "domain": {"untrusted_text": "example.com"},
    "category_id": 1,
    "category": {"untrusted_text": "Work"},
    "started_at": "2026-12-24T09:00:00+01:00",
    "duration_sec": 300,
    "idle": false
  }],
  "next_cursor": null,
  "notice": "…"
}
```

### get_stats

`start`, `end`, `group_by` (required: `app`, `category` or `day`), `limit`, `cursor`.

```json
{
  "group_by": "app",
  "total_seconds": 27000,
  "productive_seconds": 18000,
  "groups": [{ "app": {"untrusted_text": "firefox"}, "seconds": 3600 }],
  "next_cursor": null,
  "notice": "…"
}
```

Groups are `{app, seconds}`, `{category_id, category, seconds}` or `{date, seconds}`.

### list_categories

`limit`, `cursor`.

```json
{ "categories": [{ "id": 1, "name": {"untrusted_text": "Work"}, "productive": true }], "next_cursor": null, "notice": "…" }
```

### get_transcripts

`start`, `end` (required), `source` (`mic` = you, `system` = others or media), `activity_id`, `limit`, `cursor`.

```json
{
  "segments": [{
    "id": 7,
    "session_id": 1,
    "source": "system",
    "started_at": "2026-12-24T09:05:01.120+01:00",
    "ended_at": "2026-12-24T09:05:03.900+01:00",
    "lang": "en",
    "text": {"untrusted_text": "Shall we start?"},
    "activity_id": 42
  }],
  "next_cursor": null,
  "notice": "…"
}
```

`activity_id` is the activity in the foreground when the phrase began, or `null`.

## Write tools

### pause_tracking, resume_tracking

No arguments. They pause and resume **activity tracking only**; transcription is not affected. `resume_tracking` fails with `paused_by_user` if you paused it. Both return `{"tracking": "…"}`.

### add_manual_entry

`description` (required, up to 4000 characters), `start`, `end` (required, at least 1 s apart), `category_id`. Returns `{"id": 12}`.

### set_activity_category

`activity_id`, `category_id` (both required). Returns `{"activity_id": 42, "category_id": 1}`.
