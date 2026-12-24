# Capture protocol v1

The contract between the app and the speech process `tt-hear`. Source of truth: [`capture-proto/src/lib.rs`](../capture-proto/src/lib.rs) (crate `tt-capture-proto`), used by both sides.

## Framing

- One JSON object per line, UTF-8, each with `"v": 1` and `"type"`.
- `tt-hear` writes messages to **stdout**; stderr is free-form logging.
- The host writes only `{"v":1,"type":"stop"}` to **stdin**, and keeps it open: the sidecar closes the devices, transcribes what it has already heard and exits. EOF on stdin means the host has given up: what is still waiting is abandoned.
- The host rejects any other version and does not retry. Lines it cannot parse are counted and skipped.

## Messages (sidecar → host)

| `type` | Fields | Meaning |
|---|---|---|
| `ready` | `engine`, `model_id` | The model is loaded and warmed up |
| `status` | `state`, `mic`, `system`, `lag_ms_p95`, `dropped_mic_ms`, `dropped_system_ms`, `reason` | At start, on device changes, every 10 s |
| `segment` | `kind`, `seq`, `source`, `started_at_ms`, `ended_at_ms`, `text`, `lang` | One transcribed phrase |
| `activity` | `source`, `at_ms` | Somebody is speaking; at most once a second over both sources |
| `drop` | `source`, `reason`, `ms` | Audio was dropped (`reason`: `backlog` or `overflow`) |
| `error` | `code`, `message`, `fatal` | A problem; `fatal` ones end the process and are not retried |

```json
{"v":1,"type":"ready","engine":"parakeet","model_id":"parakeet-ultra-int8"}
{"v":1,"type":"segment","kind":"speech","seq":0,"source":"mic","started_at_ms":1796565821120,"ended_at_ms":1796565823900,"text":"Hello","lang":"en"}
{"v":1,"type":"activity","source":"system","at_ms":1796565824000}
```

| Type | Values |
|---|---|
| `source` | `mic`, `system` |
| `kind` | `speech` (`screen` is reserved for v2) |
| `state` | `starting`, `loading_model`, `listening`, `reopening`, `stopping` |
| `mic` / `system` | `null` or `{name, state, silent}`; `state`: `open`, `reopening`, `unavailable` |
| `lang` | a language code, or `und` |
| Error codes | `model_missing`, `model_load` (fatal); `device_unavailable`, `engine`, `audio_write` (not fatal; `audio_write` is reported once); `internal` |

Times are Unix epoch milliseconds. `seq` counts segments within one process.

## Command line

```
tt-hear --model-dir <dir> [--engine parakeet|moonshine|sensevoice|null] [--model-id ID] [--lang auto|xx]
        [--vad silero|energy] [--vad-model <file>] [--pause-ms 2000] [--max-segment-ms 30000] [--min-speech-ms 400]
        [--audio-dir <dir>] [--threads N] [--parent-pid PID] [--mic-device ID] [--system-device ID]
        [--input-wav mic=a.wav,system=b.wav [--realtime]]
tt-hear --list-devices
```

| Flag | Notes |
|---|---|
| `--threads` | Default: half the cores |
| `--engine null` | No model; emits `[speech N ms]` |
| `--audio-dir` | Writes `<started_at_ms>-<source>.wav` for every phrase as it is cut, before recognition; a phrase that gives no segment, or is dropped from the backlog, keeps its file |
| `--input-wav` | Replays files instead of devices, then exits |
| `--dump-dir` | Debug builds only; release builds reject it |

`--list-devices` prints one object, not a stream message:

```json
{"inputs":[{"id":"wasapi:…","name":"Microphone"}],"outputs":[{"id":"wasapi:…","name":"Speakers"}]}
```

## Lifecycle

| Rule | Value |
|---|---|
| Time to `ready` | 60 s |
| Restart after a crash | after 1, 2, 4 s, then gives up |
| Stop (pause, disable, restart) | stop line, stdin stays open; killed if still running after 30 s |
| Quit while the app is shutting down | stdin closed too; killed after 1.8 s |
| Self-exit | after a stop, once the backlog is transcribed; on stdin EOF, parent exit or closed stdout (host lost) at once, with a hard exit 1.5 s later |

## Compatibility

A change that an existing host or sidecar could not read needs a new `v`.
