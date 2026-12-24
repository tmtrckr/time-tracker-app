# Tray icon states

The icon is composed at runtime from layers, so states add up instead of multiplying.

| Slot | Shows | Rule | Now |
|---|---|---|---|
| Tile and ring | Is time being tracked | exactly one base | `tracking` (blue), `paused` (grey) |
| Centre | The current mode | part of the base | hand (tracking), pause bars (paused) |
| Bottom-right badge | Capture (transcription) | at most one | `badge-listening` (red dot), `badge-attention` (orange triangle) |
| Other three corners | Free for future add-ons | one feature per corner | none |

A badge stays wholly inside the tile, rounded corner included: keep its outline at least 30 units in from the edges
of the 512 canvas. It differs from the others by shape as well as colour. Each state is also named in the tooltip.

To add a state: draw a full-canvas 512x512 SVG here, list it in `scripts/render-tray-icons.mjs`, run the
script, and add the layer to `TrayState::icon_layers` in `backend/src/tray.rs`.
