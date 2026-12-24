# Agents (MCP)

`tt-mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server that lets an assistant on the same computer query your time data and, if you allow it, make a few changes. It is **off by default**. Read [Privacy](privacy.md#agent-access) first. Tool reference: [MCP tools](mcp-tools.md).

```
agent client ── stdio (MCP) ──> tt-mcp ── named pipe / Unix socket ──> TimeTracker
```

`tt-mcp` holds no data. It opens no network port. TimeTracker must be running.

## Setup

1. Open **Settings → Agents** and turn on **Allow Agents to Connect**.
2. Under **Connect an Agent**, pick your client and **Copy** the snippet. It contains the real paths on your machine.
3. Use **Test Connection**.

Installed builds include `tt-mcp`. From source, see [Building](../README.md#building-the-sidecars).

### Claude Desktop, Cursor, other clients

```json
{
  "mcpServers": {
    "timetracker": {
      "command": "C:\\path\\to\\tt-mcp.exe",
      "env": { "TT_MCP_TOKEN_FILE": "C:\\Users\\you\\AppData\\Roaming\\timetracker\\mcp.token" }
    }
  }
}
```

### Claude Code

```bash
claude mcp add timetracker --env "TT_MCP_TOKEN_FILE=<token file>" -- "<path to tt-mcp>"
```

## Switches

| Switch | Default | Effect |
|---|---|---|
| *Allow Agents to Connect* | Off | The app listens; read tools work |
| *Allow Agents to Read Transcripts* | Off | Adds `get_transcripts` |
| *Allow Agents to Change Data* | Off | Adds the four write tools |

The last two can be changed only while the first is on. Changes apply to the next request. A client may need a reconnect to see a changed tool list.

## Access control

| Measure | Detail |
|---|---|
| Endpoint | Windows: `\\.\pipe\timetracker-mcp-<hash of data dir>`, open to your user and SYSTEM. Elsewhere: `<data dir>/mcp.sock`, mode `0600` |
| Token | 32 random bytes in `<data dir>/mcp.token` (`0600` on Unix; the data directory's per-user permissions on Windows) |
| Rotate | **Rotate Token** in Settings. A bridge that reads the token file picks up the new one on its next request; a stale copy elsewhere is refused |
| Rate limit | 60 tool calls per minute, shared by all clients |
| Size limits | Request 64 KiB, response 64 KiB, 8 simultaneous connections |
| Audit | Every tool call, and every request with a bad token, is logged; **Recent Agent Calls** in Settings shows the latest 100. Listing tools is not logged |

The Unix permissions and refusal of a second OS user have not been verified on real systems.

## Environment variables of `tt-mcp`

| Variable | Default |
|---|---|
| `TT_MCP_TOKEN_FILE` | `<data dir>/mcp.token` |
| `TT_DATA_DIR` | The app's data directory; also selects the endpoint |

## Bridge protocol (`tt-mcp` ↔ app)

One JSON line each way, one request per connection. Types: [`capture-proto/src/bridge.rs`](../capture-proto/src/bridge.rs).

```json
{"v":1,"token":"<hex>","method":"tools/call","params":{"name":"get_status","arguments":{}}}
{"v":1,"result":{"content":[{"type":"text","text":"{…}"}],"isError":false},"error":null}
```

`method` is `tools/list` or `tools/call`. Refusals come back in `error` as `{"code","message"}`: `unauthorized`, `disabled`, `invalid_args`, `internal`.

`tt-mcp` speaks MCP protocol version `2025-06-18` and handles `initialize` and `ping` itself. It gives the app 2 seconds to answer.

## Troubleshooting

| Message | Cause |
|---|---|
| `TimeTracker is not running` | The app is closed, **Allow Agents to Connect is off**, another instance owns the socket, or the app took over 2 s |
| `unauthorized: …` | Token file missing, wrong path, or out of date |
| `rate_limited` | Wait `retry_after_s` seconds |
| `paused_by_user` | Only you can resume tracking that you paused |
