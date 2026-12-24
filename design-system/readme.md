# TimeTracker Design System

Extracted from the code on 2026-12-24. It records what exists.

## Context
TimeTracker is a local-first desktop app for automatic time tracking (Tauri, React 18, Tailwind 3, Zustand, Recharts, lucide-react). It records the active window, detects idle time, categorizes with rules, reports, and takes plugins.

| Product | Source | Weight |
|---|---|---|
| Desktop app | `frontend/`, `tailwind.config.js`, `index.html`, `splash.css`, `backend/icons/`, `public/`, `backend/icons/tray/`, category seeds in `backend/src/database/common.rs` | source of truth |
| Marketing website | `website/` | secondary |
| Plugin frontends | `../plugin-{billing,goals,pomodoro,projects-tasks}/frontend` | secondary; skimmed for color/style usage only |

Paths are relative to the repository root. GitHub org in registry URLs: `tmtrckr`.

## CONTENT FUNDAMENTALS
- English, plain and short. Addresses the user as "you": "You're back!", "What were you doing?", "You have 10 uncategorized apps."
- Title Case for headings, buttons and settings labels: "Add Entry", "Minimize to Tray", "Save Settings", "Create New Rule". Descriptions are sentence case without a period: "Launch application on system login".
- Buttons are verb first. Pending labels use `...`: "Saving...", "Deleting...", "Applying...".
- Toasts are past tense facts: "Record deleted successfully", "Tracking paused". Errors: "Failed to …".
- Confirms are one native `confirm()` question: "Delete this record?".
- Insights are upbeat: "Great Productivity!", "Keep it up!".
- Durations are compact in summaries and lists (`6h 9m`, `2h`, `45m`, `< 1m`, `0m`). Seconds (`Nh Um Ps`, `6h 9m 18s`) appear only on the running History row, in hover titles and in chart tooltips. All durations and times use `tabular-nums`. Times 24h `HH:MM:SS`; percents one decimal in share bars, none in summaries.
- Emoji: category icons (💼 💬 🎥 🌐 🎮 🏠 ☕ 🧠 ❓, user editable, data not chrome) and the tray menu labels. Nowhere else in the UI. Website marketing is louder ("Never Lose Billable Time Again").

## VISUAL FOUNDATIONS
- **Color**: Tailwind gray neutrals, blue primary (`#2563eb` action). Category hexes (Material) are data color. Green = productive/success, red = danger, yellow = warning/idle, orange = paused, cyan `#00BCD4` = thinking. Charts: `#22C55E` productive, `#6366F1` total, `#3B82F6` domains.
- **Themes**: light (default setting) and dark via `.dark` on `<html>`. Native date pickers, select popups and spinners follow with `color-scheme: dark`. Chart tooltips use `--tooltip-bg` / `--tooltip-border`.
- **Type**: system UI stack, no webfonts, tracking -0.01em. Page title 24/700, card title 18/700 (dashboard) or 18/600 (settings, reports), body 14, meta 12, overline 12/600 uppercase wide.
- **Spacing and layout**: 4px scale. Fixed 256px sidebar + 64px header; only `<main>` scrolls, padding 16/24/32. Card grids `1fr 1fr` or `1fr 2fr`, gap 24; vertical rhythm 32 (dashboard), 24 (settings), 12 (lists). Sidebar becomes a drawer below 1024px.
- **Backgrounds**: flat. No images, patterns or textures. Gradients only on the splash (135deg `#2563eb`→`#1d4ed8`→`#1e40af`), the sidebar Today card, the Insights icon tile, the timeline track and a 4% tint on toasts.
- **Cards**: one flat surface everywhere: white / gray-800, 1px gray-200 / gray-700 border, radius 12, no shadow, no hover. A clickable card (History row) changes only its border to gray-300 / gray-600 on hover, 150ms. List rows inside a card: radius 8, gray-50 / gray-900 fill (Categories, Rules, models).
- **Radii**: 4 tags, 8 buttons and fields, 12 cards and nav, 16 modals, full for pills, toggles, bars.
- **Shadows**: Tailwind defaults on controls and overlays only: `sm` buttons and nav, `md` hover, `lg` dropdown, `xl` tooltip, `2xl` modal; `inner` on the timeline track and checked toggle. Cards have none.
- **Borders**: 1px; 2px for selection (category pickers in category color, inline editors in blue).
- **Transparency and blur**: modal backdrop black 50% + `blur(4px)`; sticky History date header 95% + `blur`; dark-mode tints at 20-30% alpha; category chips = color + `20` alpha.
- **Hover / press**: solid buttons darken one step, lift 2px and gain `shadow-md`; press returns flat one step darker. Ghost and rows: gray-100 / gray-700 fill. Main nav nudges 4px right. Timeline blocks scale vertically.
- **Focus**: every button, link and summary gets `0 0 0 2px var(--surface-card), 0 0 0 4px var(--primary-500)` on `:focus-visible` (`--focus-ring`). Buttons keep their own `:focus` ring in the variant color with a white offset; fields use a 2px primary ring. History rows are real buttons with `aria-expanded`.
- **Motion**: 150-200ms standard easing; bars fill 700ms ease-out; toast slides in from the right 300ms `cubic-bezier(.16,1,.3,1)`; `pulse` for skeletons and thinking mode. Bounce only on the splash. Entrances are 150ms ease-out: `animate-fade-in`, `animate-slide-up` (8px, Add Entry), `animate-scale-in` (.96, idle prompt).
- **Fixed elements**: header, sidebar, toasts top-right at 80px/20px.
- **Scrollbars**: 8px, radius 4; light gray-100 track with gray-300 thumb, dark transparent track with gray-600 thumb (hover gray-500).
- **Imagery**: product screenshots only (website). The copies in `assets/screenshots/` show the UI before the flat cards and the new mark.

## ICONOGRAPHY
- Lucide only (`lucide-react ^0.562.0`), outline, 2px stroke, 16/20/24px, `currentColor`. No inline path SVGs and no emoji as interface icons. Mocks use `components/core/Icon.jsx` with the lucide UMD build of the same version from jsDelivr.
- Empty states: 48px Lucide in `--text-faint` above one sentence (`EmptyState`). Loading: `LoadingSpinner` or `SkeletonCard`.
- Unicode `✓ ✗ — → •` used as inline marks.

## BRAND MARK
- "Your day as a ring": blue `#2563eb` tile (rx 112 of 512), a ring of white, blue-300, amber and faded segments, one hand. Source: `public/favicon.svg` (copy in `assets/`), used for favicon, app icon, sidebar (40px), About (80px) and splash (80px with a white 25% hairline).
- Wordmark: the mark + "TimeTracker" in bold, tracking tight.
- Tray icon (`assets/tray/`, rules in `backend/icons/tray/README.md`): one whole picture per state. Outline and colour say what transcription does (rounded square off, red circle listening, orange diamond problem); the symbol says whether time is tracked (ring and hand, or pause bars). Never a small corner badge. Each state is named in the tooltip: "TimeTracker — Paused · Listening".

## SCREENS
- **Transcripts** (sidebar, after History, `ScrollText`): title row with subtitle, date input and `secondary sm` "Delete All"; one `Card` per session (time range, delete), lines of time (64px, 80px in 12h), `me` info / `them` neutral badge, 14px text, 12px gap; `ConfirmDialog` to delete; `EmptyState` for an empty day.
- **History**: an expanded row with speech has "Transcript (n)" in its action strip.
- **Settings > Transcription** (`Mic`): cards Status (toggle, phase badge, warnings, device lines), Devices, Model (rows with badges, actions, 10px progress), Behaviour, Data; turning on the first time asks consent.
- **Settings > Agents** (`Bot`): cards Agent Access (three toggles), Connect an Agent (client buttons, mono snippet, token path), Recent Agent Calls (table).
- Saves, copies and deletes confirm with a toast.

## Index
- `styles.css` → `tokens/{colors,typography,spacing,radius,shadows,motion,base}.css`, `components/components.css`
- `guidelines/` 23 cards: `color-*` (7), `type-*` (4), `spacing-*` (2), `radius`, `shadows`, `borders-focus`, `motion`, `scrollbars`, `brand-*` (5)
- `components/core/` Button, Card, Icon, SectionHeader, LoadingSpinner, SkeletonLoader, SkeletonCard
- `components/forms/` Toggle, Input, Select, SegmentedControl
- `components/navigation/` NavItem, Tabs
- `components/data/` Badge, StatTile, ProgressRow
- `components/feedback/` Modal, Toast, EmptyState, Callout, ErrorState
- `ui_kits/app/` Dashboard, History, Transcripts, Reports, Settings (with Transcription and Agents), Marketplace, Add Entry, Idle prompt; `ui_kits/website/` home
- `assets/` mark (`favicon.svg`), app icon png/ico, `tray/` layers, product screenshots
- `SKILL.md`, `_ds_preview.js`
- Preview: `npx serve design-system` or `python -m http.server` inside it (needs network for React/Babel/Lucide CDN).

## Intentional additions
The source library exports only Button, Card, Toggle, Badge, Modal, EmptyState, LoadingSpinner, SkeletonLoader, ErrorBoundary and the toaster (`components/Common/`).
- Input, Select, SegmentedControl, Tabs, NavItem, SectionHeader, StatTile, ProgressRow, Callout: not components in the source; named from markup repeated inline.
- ErrorState: the ErrorBoundary fallback UI. SkeletonCard: second export of `SkeletonLoader.tsx`, split because one component per file.
- Icon: preview helper standing in for `lucide-react`.
- Unused source code was not extracted: `components/Charts/`, `components/Categories/`, `components/Rules/`, `ManualEntry/ManualEntryForm.tsx` (the app renders `ManualEntryModal`).
