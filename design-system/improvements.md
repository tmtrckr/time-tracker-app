# UI improvement proposals

Proposals only. Nothing here is part of the extracted system (`readme.md`, `tokens/`, `components/` record today's UI). Preview of 1-4: `improvements.html`. Paths are under `frontend/`. Effort: S < 0.5 day, M 1-2 days.

## Fix first (defects found while extracting)

| Defect | Evidence | Fix | Effort |
|---|---|---|---|
| Add Entry modal is white in dark theme (no `dark:` classes) | `components/ManualEntry/ManualEntryModal.tsx:97` | Use `--surface-card` / `--text-strong` equivalents (`dark:bg-gray-800`, fields `dark:bg-gray-700`) | S |
| Reports chart axes divide seconds by 3 600 000, so hour ticks read `0h` | `components/Reports/Reports.tsx:342`, `:58-59` | `v / 3600` | S |
| Chart tooltips use undefined `--tooltip-bg`/`--tooltip-border`: white in dark theme | `Dashboard/DailyTrend.tsx:157-158`, `Reports/Reports.tsx:314-315` | Define both: light `#fff`/`#e5e7eb`, dark `#1f2937`/`#374151` | S |
| `animate-fade-in`, `-slide-up`, `-scale-in` are used but defined nowhere | `ManualEntryModal.tsx:97`, `Dashboard/Dashboard.tsx:213`, `IdlePrompt.tsx:46` | Add 150ms keyframes in `tailwind.config.js`, or delete the classes | S |
| Below `md` the Pause button shows the Download icon | `components/Layout/Header.tsx:164` | Always `Pause` | S |

## Priorities

### 1. Quiet durations (S)
- Now: every number ticks in seconds, `6h 9m 18s` (`utils/format.ts:10`; `Layout/Sidebar.tsx:82`, Stats, Top Apps, History). `formatDurationCompact` already exists (`format.ts:29-41`).
- Change: compact form in summaries and lists; seconds only for the running History item and tooltips. Add `font-variant-numeric: tabular-nums` to all durations and times.

### 2. KPI row instead of the stacked stat card (M)
- Now: three 24px stats stacked in a 1/3 column beside Insights, which stretches to match (`Dashboard/Dashboard.tsx:226-240`, `StatsOverview.tsx:37-55`).
- Change: three equal cards, `grid-cols-3 gap-4`, padding 20px, value 30px/36px bold tabular, label sentence case 14px `--text-subtle`, no icon tile. Insights becomes a full-width row of callouts below, dismissible per item not required.

### 3. One flat surface recipe (S/M)
- Now: cards mix border + `shadow-sm` + hover shadow on non-clickable surfaces (`Common/Card.tsx:22`, `index.css:148-149`), Settings cards have shadow and no border (`Settings/GeneralSettings.tsx:24,80,151,192`), Reports cards have border and no shadow.
- Change: `Card` = `bg --surface-card; border 1px --border-card; radius 12px; shadow none; no hover`. Hover only on clickable cards: `border-color --border-field`, 150ms. Use `Card` everywhere.

### 4. Calm motion and accents (S)
- Now: buttons jump 2px (`Common/Button.tsx:20-24`), nav slides 4px (`Layout/Sidebar.tsx:123`), Today card is a gradient (`Sidebar.tsx:79`), Timeline blocks scale on hover (`Timeline/Timeline.tsx:136`).
- Change: hover = color only, `150ms cubic-bezier(.4,0,.2,1)`; Today card flat `--surface-row` + 1px `--border-card`; active nav `--accent-soft` without shadow; icon tiles removed from card headers (title 16px/600, icon 18px `--text-subtle`).

### 5. Keyboard focus everywhere (S)
- Now: `Button` has a ring, but nav items, header actions and settings tabs have none of their own (`Sidebar.tsx:120`, `Header.tsx:139-157`, `Settings/Settings.tsx:152,170`); History rows are clickable `div`s (`History/HistoryItem.tsx:47-53`).
- Change: `focus-visible: box-shadow 0 0 0 2px --surface-card, 0 0 0 4px --primary-500`; rows become buttons with `aria-expanded`.

### 6. One icon language (S)
- Now: inline path SVGs next to Lucide (`Dashboard/TopApps.tsx:17`, `CategoryChart.tsx:53`, `Timeline.tsx:53,170`, `Reports.tsx:216`); emoji empty states (`Timeline.tsx:62`, `RulesSettings.tsx:361`); a hand-rolled spinner (`RulesSettings.tsx:357`).
- Change: Lucide 2px only for chrome (emoji stay as user category icons); one EmptyState (48px Lucide `--text-faint`, one sentence, optional action); `LoadingSpinner` everywhere.

### 7. One brand mark (S, needs your choice)
- Now: green clock app icon (`backend/icons/icon.png`), blue favicon, Lucide Timer in the sidebar, stopwatch emoji on splash and About (`index.html:93`).
- Change: pick one (suggested: blue `#2563eb` Timer) and export it to all four.

### 8. Dark scrollbars (S)
- Now: track/thumb are light in both themes (`index.css:49-67`).
- Change: `.dark` track transparent, thumb `#4b5563`, hover `#6b7280`.

## Transcripts view and Transcription / Agents tabs (tech-plan section 8)

Build from what exists; no new visual language.

- **Nav**: `NavItem` after History, Lucide `ScrollText`. Settings tabs: `NavItem variant="sub"`, `Mic` and `Bot`.
- **Transcripts view**: title row as in Settings > Categories (24px bold + 14px muted subtitle), right side: date input (`Input type="date"`) and `Button variant="secondary" size="sm"` "Delete all". One `Card` per session: header time range + `Button size="sm" variant="secondary"` delete. Rows: time (`text-xs`, tabular, `--text-muted`, 64px column), `Badge tone="info"` `me` / `Badge tone="neutral"` `them`, text 14px/20px plain. 12px row gap. Delete uses a `Modal` with `Button variant="danger"`.
- **History**: `Button size="sm" variant="secondary"` "Transcript (n)" in the expanded row's action strip; the list expands inside the same row under the 1px divider.
- **Transcription tab**: stacked cards titled like General (18px/600): Status (`Toggle` + `Badge` Listening `success` / Off `neutral` / Starting `info` / Error `error`; warnings as `Callout type="warning"`), Devices (`Select` ×2), Model (rows on `--surface-row`, radius 8, as Categories rows: name, meta 14px muted, `Badge` recommended, actions `size="sm"`; progress = the 10px `ProgressRow` track with `role="progressbar"`), Behaviour (`Toggle`, `Input type="number"`), Data (`Button variant="danger"`). Consent = `Modal` max 512px, `secondary` "Not now" + `primary` "I understand, turn on".
- **Agents tab**: three `Toggle`s with descriptions; snippets in a mono read-only block (`--surface-sunken`, radius 8, 14px `--font-mono`) with a `secondary sm` Copy button; token path in mono; audit table 14px, header as `.tt-stat__label`, rows divided by 1px `--border-card`; empty state via `EmptyState`.
- Toasts for save/copy/delete; `SkeletonCard` while loading; every surface must have `dark:` variants (see the Add Entry defect).
