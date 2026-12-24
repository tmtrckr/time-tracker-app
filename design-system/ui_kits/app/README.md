# TimeTracker desktop app: UI kit

Click-through recreation of `frontend/`. Sidebar navigates; Add Entry opens the modal; Settings > General has the dark, marketplace and idle prompt controls.
`index.html?view=history&theme=light&modal=add` opens a given state; `view=settings&tab=transcription` (or `agents`) opens a Settings tab. Starts dark (the shipped default setting is light).

Screens: Dashboard, History (rows with transcripts), Transcripts, Reports, Settings (General, Categories, Rules, Transcription, Agents, About), Marketplace, Add Entry, Idle prompt.

Omitted: plugin dashboard widgets and plugin views (they belong to the plugin repos), Recharts tooltips (see `guidelines/color-tooltip.html`), date range dropdown, category/rule inline editors (see `guidelines/borders-focus.html` for their 2px blue frame), custom model form fields, mobile drawer.
Charts are static stand-ins for Recharts.
