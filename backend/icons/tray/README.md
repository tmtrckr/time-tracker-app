# Tray icon states

Each state is one whole 16 px picture; nothing is drawn as a small corner badge.

| Shows | Carried by | Values |
|---|---|---|
| Transcription | outline and colour | rounded square (off), red circle (listening), orange diamond (problem) |
| Time tracking | symbol | ring and hand (tracking), pause bars (paused) |

With transcription off the square also turns grey while tracking is paused. A problem outranks listening. Each state is
also named in the tooltip.

To add a state: add its symbol or shape in `scripts/render-tray-icons.mjs`, run the script, and pick the PNG in
`TrayState::icon` in `backend/src/tray.rs`. A new kind of state must not shrink into a corner: it takes over the whole
icon, or lives in the tooltip and menu.
