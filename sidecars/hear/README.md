# tt-hear

The capture sidecar of TimeTracker: it hears the microphone ("me") and the computer's sound output ("them") as two separate
sources, finds phrases with Silero VAD, turns them into text with a local model, and writes the text as JSON lines on stdout
(contract: `capture-proto/`). No audio is written to disk unless `--audio-dir` is given, and nothing is sent over the network.

```
cargo test -p tt-hear
cargo build -p tt-hear --release
tt-hear --list-devices
tt-hear --model-dir <dir> --engine parakeet --model-id parakeet-ultra-int8
tt-hear --engine null                # hears, but writes "[speech N ms]" instead of text
```

It is not a default workspace member: building it downloads a prebuilt ONNX Runtime.

## Credits

- The capture pipeline (ring, resampler, segmenter, backlog, device state machine, engine seam) is ported from
  **scrawl-hear**, the call-transcript sidecar of the author's own `scrawl` project.
- Engines through [`transcribe-rs`](https://github.com/cjpais/transcribe-rs) (MIT); inference by ONNX Runtime through
  [`ort`](https://github.com/pykeio/ort); audio through [`cpal`](https://github.com/RustAudio/cpal).
- `assets/silero_vad_v4.onnx` is [Silero VAD](https://github.com/snakers4/silero-vad) v4.0 (MIT),
  SHA-256 `a35ebf52fd3ce5f1469b2a36158dba761bc47b973ea3382b3186ca15b1f5af28`.
