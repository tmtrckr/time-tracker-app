# Transcription

TimeTracker can turn speech into text on your computer and store it next to your activity timeline. It is **off by default**.

Read [Privacy](privacy.md) before turning it on: it records other people's speech as text.

## What it hears

| Source | Label | What it is |
|---|---|---|
| `mic` | me | Your microphone |
| `system` | them | Your computer's sound output: calls, but also videos and music |

The two are transcribed separately and never mixed. Only the text is stored, unless you turn on **Save Audio**.

Speakers without headphones let the microphone pick up the sound output, so the same words can appear under both sources. TimeTracker does not remove these echoes.

## Turning it on

1. Open **Settings → Transcription**.
2. Under **Model**, click **Download** (see [Models](#models)).
3. Turn on **Transcription**. The first time, a dialog asks you to accept: **I understand, turn on**. **Not now** leaves it off.

While it listens, the tray menu shows `● Listening: …` with a **Stop listening** item, and the tooltip reads `TimeTracker — Listening`.

Transcription **does not resume after you restart the app** unless you turn on **Resume on Launch**.

### When it stops and starts

| Event | Capture |
|---|---|
| You pause tracking (button, tray) or start Thinking Mode | Stops; starts again when you resume |
| An agent pauses tracking | Keeps running |
| You become idle | Keeps running |
| You quit the app, or **Stop listening** | Stops |

## Speech counts as activity

While somebody is heard on either source, you are not marked idle, so a meeting where you only listen stays active time. A video or music with speech counts too.

- Turn this off with **Count Speech as Activity** (default: on).
- If you were already idle, the idle period ends where the speech began and no "what were you doing?" prompt appears.
- Background noise that is not speech does not count.

## Devices

Pick **Microphone (me)** and **System Audio (them)**, or leave both on **Default**. A device that disappears is retried; the status shows the state of each source.

- If the sound output cannot be captured, the microphone keeps working alone.
- A device you selected explicitly is never silently replaced by another one.
- A source that delivers only silence (muted, or permission denied) shows **No sound** after 10 seconds.

## Models

Speech recognition runs locally on the CPU. Models are downloaded on request from Hugging Face, checked by SHA-256, and resumable. They are stored in `<data dir>/models/<id>/`.

| Model | Size | Languages | Licence |
|---|---|---|---|
| Parakeet Ultra (`parakeet-ultra-int8`, default) | 763 MB | 25 European, detected automatically | CC-BY-4.0, Moondream (post-trained from NVIDIA Parakeet v3); ONNX export by maaaaat |
| Parakeet TDT 0.6B v3 (`parakeet-tdt-0.6b-v3-int8`) | 671 MB | 25 European, detected automatically | CC-BY-4.0, NVIDIA; ONNX export by istupakov |
| Parakeet TDT 0.6B v2 (`parakeet-tdt-0.6b-v2-int8`) | 646 MB | English | CC-BY-4.0, NVIDIA; ONNX export by istupakov |
| Moonshine Base (`moonshine-base-en`) | 251 MB | English | MIT, Useful Sensors; ONNX export by onnx-community |
| SenseVoice Small (`sense-voice-int8`) | 240 MB | Chinese, English, Japanese, Korean, Cantonese; auto or fixed | FunASR Model License, FunAudioLLM; ONNX export by sherpa-onnx |

**Whisper is not available.** It is deferred to a later version.

A missing or damaged model is shown as an error. TimeTracker never switches to a different model on its own.

The language stored with a segment from Parakeet is guessed from the script: Cyrillic text is tagged `ru`, Latin text `en`, whatever the actual language. The text itself is not affected.

### Your own model

Open **Add a Custom Local Model** and give a name, an engine and the folder path. The folder must contain:

| Engine | Files |
|---|---|
| `parakeet` | `encoder-model.int8.onnx`, `decoder_joint-model.int8.onnx`, `nemo128.onnx`, `vocab.txt` |
| `moonshine` | `encoder_model.onnx`, `decoder_model_merged.onnx`, `tokenizer.json` |
| `sensevoice` | `model.int8.onnx`, `tokens.txt` |

**Use** switches the active model. **Remove** forgets a custom model; your files stay. **Delete** removes a downloaded model's files.

## Reading and deleting transcripts

Transcripts are shown by day in the **Transcripts** view and per activity in **History**. You can delete one session or everything. **Keep Transcripts (days)** defaults to **30** (0 keeps them forever). See [Privacy](privacy.md#deleting).

## Saved audio

**Save Audio** (off by default) keeps every phrase it hears as `<started_at_ms>-<mic|system>.wav` (16 kHz mono, about 115 MB per hour of speech) in the `audio` folder of the data directory (`%APPDATA%\timetracker\audio` on Windows), so recognition can be checked against what was said: also phrases that gave no text or were dropped from a full queue. The name matches the line's start time. Recordings are kept as long as transcripts. Deleting a session deletes the recordings made while it ran; **Delete All Transcripts** (Settings → Transcription) deletes all of them, including those of a run that produced no text; turning the setting off keeps those already made until then.

## Performance

- Accuracy comes before speed. A phrase ends after a 2 second pause or at 30 seconds, so the model gets whole sentences. Phrases with less than 0.4 s of speech are dropped.
- A phrase shorter than 4 seconds is held and joined with the next one from the same source, if that starts within 15 seconds and both fit in 30 seconds: short phrases on their own are often recognised in the wrong language. The joined phrase is one line, from the start of the first to the end of the last. A short line with nothing after it can therefore appear up to about 15 seconds later; nothing held is lost when you pause or stop.
- The speech process runs below normal priority on at most half of the cores.
- Audio waiting to be transcribed is held in memory, up to 10 minutes. Beyond that the oldest is dropped and the status shows how much. Pausing or stopping closes the devices at once and then spends up to 30 seconds transcribing what is waiting (status **Stopping**); if you resume or turn transcription on during that time, listening starts only when it has finished.
- Pausing or turning transcription off closes the microphone at once, then finishes transcribing what was heard, for up to 30 seconds. Quitting the app does not wait: what was not yet transcribed is lost.
- **Latency has not been measured.** Text can appear half a minute or more after it was said. No real model has been run through the finished pipeline yet.

## Platforms

| Platform | State |
|---|---|
| Windows | Devices opened and listened to on one Windows machine, without a speech model |
| macOS (Apple silicon) | **Unverified.** System sound needs macOS 14.6 or later; below that, microphone only. The microphone is expected to need 14.2 or later |
| macOS (Intel) | **Not available:** no speech process is built, because ONNX Runtime has no prebuilt binary for it |
| Linux | **Unverified.** Needs PulseAudio, or PipeWire with its PulseAudio server; system sound comes from the default sink's monitor. Older distributions (glibc below 2.38) are expected to be unsupported |

On macOS, allow the microphone and *System Audio Recording* when asked. A denied permission shows up as a silent or unavailable source.

## Troubleshooting

| Error code | Meaning | What to do |
|---|---|---|
| `model_missing`, `model_corrupt`, `model_load` | The model is not there or cannot be loaded | Download it again, or choose another |
| `sidecar_missing` | `tt-hear` is not next to the app | Reinstall; on Intel macOS it does not exist |
| `sidecar_unsupported` | `tt-hear` cannot run on this system | Check the platform table |
| `ready_timeout` | No answer within 60 seconds | Click **Retry** |
| `sidecar_crashed` | It stopped repeatedly (retried after 1, 2 and 4 s) | Click **Retry** |
| `owned_by_other_instance` | Another running TimeTracker owns capture | Close the other one |
