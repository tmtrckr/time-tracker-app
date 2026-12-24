# TimeTracker Design System

Extracted from the code on 2026-12-24. It records what exists; proposals live apart in `improvements.md`.

## Context
TimeTracker is a local-first desktop app for automatic time tracking (Tauri, React 18, Tailwind 3, Zustand, Recharts, lucide-react). It records the active window, detects idle time, categorizes with rules, reports, and takes plugins.

| Product | Source | Weight |
|---|---|---|
| Desktop app | `frontend/`, `tailwind.config.js`, `index.html`, `splash.css`, `backend/icons/`, `public/`, category seeds in `backend/src/database/common.rs` | source of truth |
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
- Durations `Nh Um Ps` with all three parts (`6h 9m 18s`); times 24h `HH:MM:SS`; percents one decimal in share bars, none in summaries.
- Emoji: category icons (💼 💬 🎥 🌐 🎮 🏠 ☕ 🧠 ❓, user editable), empty states, idle prompt 👋, splash/About ⏱️. Website marketing is louder ("Never Lose Billable Time Again").

## VISUAL FOUNDATIONS
- **Color**: Tailwind gray neutrals, blue primary (`#2563eb` action). Category hexes (Material) are data color. Green = productive/success, red = danger, yellow = warning/idle, orange = paused, cyan `#00BCD4` = thinking. Charts: `#22C55E` productive, `#6366F1` total, `#3B82F6` domains.
- **Themes**: light (default setting) and dark via `.dark` on `<html>`. Product screenshots are dark.
- **Type**: system UI stack, no webfonts, tracking -0.01em. Page title 24/700, card title 18/700 (dashboard) or 18/600 (settings, reports), body 14, meta 12, overline 12/600 uppercase wide.
- **Spacing and layout**: 4px scale. Fixed 256px sidebar + 64px header; only `<main>` scrolls, padding 16/24/32. Card grids `1fr 1fr` or `1fr 2fr`, gap 24; vertical rhythm 32 (dashboard), 24 (settings), 12 (lists). Sidebar becomes a drawer below 1024px.
- **Backgrounds**: flat. No images, patterns or textures. Gradients only on the splash (135deg `#2563eb`→`#1d4ed8`→`#1e40af`), the sidebar Today card, the Insights icon tile, the timeline track and a 4% tint on toasts.
- **Cards**: white / gray-800, 1px gray-200 / gray-700 border, radius 12, `shadow-sm`, hover `shadow-md`. Settings cards omit the border. List rows: radius 8, bordered (History) or gray-50 / gray-900 fill (Categories, Rules).
- **Radii**: 4 tags, 8 buttons and fields, 12 cards and nav, 16 modals, full for pills, toggles, bars.
- **Shadows**: Tailwind defaults; `lg` dropdown, `xl` tooltip, `2xl` modal; `inner` on the timeline track and checked toggle. No custom inner/outer system.
- **Borders**: 1px; 2px for selection (category pickers in category color, inline editors in blue).
- **Transparency and blur**: modal backdrop black 50% + `blur(4px)`; sticky History date header 95% + `blur`; dark-mode tints at 20-30% alpha; category chips = color + `20` alpha.
- **Hover / press**: solid buttons darken one step, lift 2px and gain `shadow-md`; press returns flat one step darker. Ghost and rows: gray-100 / gray-700 fill. Main nav nudges 4px right. Timeline blocks scale vertically.
- **Focus**: 2px primary ring with offset on buttons, toggles, fields. Other controls rely on the browser default.
- **Motion**: 150-200ms standard easing; bars fill 700ms ease-out; toast slides in from the right 300ms `cubic-bezier(.16,1,.3,1)`; `pulse` for skeletons and thinking mode. Bounce only on the splash. `animate-fade-in/slide-up/scale-in` appear in markup but are undefined, so nothing animates.
- **Fixed elements**: header, sidebar, toasts top-right at 80px/20px.
- **Imagery**: product screenshots only (website).

## ICONOGRAPHY
- Lucide (`lucide-react ^0.562.0`), outline, 2px stroke, 16/20/24px, `currentColor`. Mocks use `components/core/Icon.jsx` with the lucide UMD build of the same version from jsDelivr.
- Several dashboard and report headers use inline Heroicons-style path SVGs instead; the kit substitutes Lucide `ChartColumn` / `Clock` / `Download`.
- Category and empty-state icons are emoji. Unicode `✓ ✗ — → •` used as inline marks.
- Logo: no logo file is used in the UI; the mark is Lucide `Timer` in a tinted tile + "TimeTracker" in bold. `assets/` holds the binary app icon (green), favicon and timer glyph (blue); they do not match each other.

## Index
- `styles.css` → `tokens/{colors,typography,spacing,radius,shadows,motion,base}.css`, `components/components.css`
- `guidelines/` 19 cards: `color-*` (6), `type-*` (3), `spacing-*` (2), `radius`, `shadows`, `borders-focus`, `motion`, `brand-*` (4)
- `components/core/` Button, Card, Icon, SectionHeader, LoadingSpinner, SkeletonLoader, SkeletonCard
- `components/forms/` Toggle, Input, Select, SegmentedControl
- `components/navigation/` NavItem, Tabs
- `components/data/` Badge, StatTile, ProgressRow
- `components/feedback/` Modal, Toast, EmptyState, Callout, ErrorState
- `ui_kits/app/` Dashboard, History, Reports, Settings, Marketplace, Add Entry, Idle prompt; `ui_kits/website/` home
- `assets/` app icon png/ico, favicon, timer glyph, product screenshots
- `improvements.md`, `improvements.html` (proposals), `SKILL.md`, `_ds_preview.js`
- Preview: `npx serve design-system` or `python -m http.server` inside it (needs network for React/Babel/Lucide CDN).

## Intentional additions
The source library exports only Button, Card, Toggle, LoadingSpinner, SkeletonLoader, ErrorBoundary and the toaster (`components/Common/`).
- Input, Select, SegmentedControl, Tabs, NavItem, Badge, SectionHeader, StatTile, ProgressRow, Modal, EmptyState, Callout: not components in the source; named from markup repeated inline.
- ErrorState: the ErrorBoundary fallback UI. SkeletonCard: second export of `SkeletonLoader.tsx`, split because one component per file.
- Icon: preview helper standing in for `lucide-react`.
- Unused source code was not extracted: `components/Charts/`, `components/Categories/`, `components/Rules/`, `ManualEntry/ManualEntryForm.tsx` (the app renders `ManualEntryModal`).
