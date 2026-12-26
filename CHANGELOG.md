# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0]

### Changed
- The idle prompt now opens in a small window of its own, on top of other windows and without taking keyboard focus. The main window stays as it was: open, minimized or hidden in the tray
- Unanswered idle prompts are asked one at a time, oldest first, instead of the newest replacing the one on screen. Closing the prompt or pressing `Esc` works like **Skip**
- The plugin SDK is versioned and published separately from the app; its current version is 0.5.0

### Fixed
- Coming back after a short absence no longer brings up the window with no prompt in it

## [0.5.1]

### Added
- Transcription (off by default): speech from the microphone and the computer's sound output is turned into text locally and stored for 30 days by default. Audio is saved only with **Save Audio** (off by default), and kept as long as transcripts. See [docs/transcription.md](docs/transcription.md)
- Speech counts as activity, so listening in a meeting no longer marks you idle (can be turned off)
- Downloadable speech models: Parakeet Ultra (default), Parakeet TDT 0.6B v3 and v2, Moonshine Base, SenseVoice Small, or your own local model
- **Start in Tray** setting: open in the system tray without showing the window
- Tray "Listening" indicator with "Stop listening"
- Agent access over MCP through the `tt-mcp` bridge (off by default), with separate switches for transcripts and for changes, a token, a rate limit and an access log. See [docs/agents-mcp.md](docs/agents-mcp.md)

### Changed
- **Minimize to Tray** now applies to the minimize button as well as to closing the window
- Transcription favours accuracy over speed: longer phrases (2 s pause, 30 s limit), and up to 10 minutes of audio can wait in memory instead of being dropped after 30 seconds
- Short phrases (under 4 s) are joined with the next one of the same source before recognition, so their language is guessed less often wrong; short lines can appear up to about 15 seconds later
- The database schema is now version 14; existing data is migrated on first start
- New app icon, also used in the sidebar, splash screen and Settings > About. The tray icon now shows its state: tracking or paused, plus a badge while transcription listens or has a problem
- Durations in summaries and lists show hours and minutes; seconds remain for the running History item and in tooltips
- Flat cards without shadows, one icon style and one empty-state style, a keyboard focus ring on every button, and dark scrollbars
- Saving Transcription and Agents settings, and deleting a speech model, now shows a confirmation

### Fixed
- The Add Entry dialog and chart tooltips were white in the dark theme
- Reports chart hour axes read `0h`
- In narrow windows the Pause button showed the Export icon

### Known limitations
- Whisper models are not available yet
- No transcription on Intel Macs
- macOS and Linux behaviour is unverified
- Transcription latency has not been measured

## [0.5.0]

**Plugins built with an SDK older than 0.5.0 are rejected and must be rebuilt.**

### Changed
- Plugins export their entry points with `export_plugin!`; the app loads a plugin only if its SDK ABI and compiler match
- Plugin `min_core_version` / `max_core_version` are now enforced at install and at load
- `get_activities` in the plugin API includes plugin-added columns
- A rejected plugin package no longer overwrites the installed version
- The Rust toolchain is pinned (`rust-toolchain.toml`, 1.100.1); the SDK pins `serde_json` (with `preserve_order`) and `indexmap`
- Plugins need version 1.1.0 (Billing, Goals, Pomodoro, Projects & Tasks) built against SDK 0.5.0

### Removed
- SDK constant `SDK_VERSION` (`ABI_VERSION` replaces it)

### Fixed
- Plugin tables with a `PRIMARY KEY` in the column type are created, and one plugin's schema error no longer blocks the others
- Foreign keys to tables of other plugins are omitted, so inserts work without that plugin
- Plugin tables exist right after install or enable, without a restart
- Uninstalling a loaded plugin unloads it first
- Goals plugin: goal commands, progress, alerts and its frontend work again

## [0.3.0] - 2026-02-14

### Added
- **Plugin System**: Complete plugin architecture overhaul
  - Plugin SDK for developing custom plugins
  - Plugin Marketplace for discovering and installing plugins from registries
  - Dynamic plugin loading and runtime management
  - Support for multiple plugin registries with custom URLs
  - Plugin installation, uninstallation, enable/disable functionality
  - Plugin author field and enhanced metadata support
  - Frontend plugin component loading system
- **Database Schema Versioning**: Robust migration system
  - Schema version tracking and incremental migrations
  - Migration system up to version 12
  - Automatic schema updates for existing databases
- **Performance Improvements**
  - Pagination support for activity retrieval
  - Enhanced loading state management in dashboard components
  - Improved splash screen with better loading logic and timeout handling

### Changed
- **Architecture Refactoring**: Major structural improvements
  - Removed built-in plugins (Pomodoro, Projects/Tasks, Goals, Billing) - now available as separate plugins
  - Refactored backend commands for better plugin integration
  - Enhanced plugin registry management and settings integration
  - Improved plugin command handling with PluginAPI for database interactions
- **Configuration Updates**
  - Streamlined Tauri configuration and Windows dependencies
  - Removed unused Tauri features for better performance
  - Updated Cargo.toml dependencies
- **Code Quality**
  - Refactored update functions to return updated entities directly
  - Enhanced code organization and maintainability
  - Improved error handling in plugin system

### Fixed
- Plugin loading and initialization issues
- Splash screen timeout handling
- Plugin registry URL management

## [0.2.0] - 2025-01-27

### Added
- **Pomodoro Timer**: Full Pomodoro timer implementation with work/break sessions
  - Timer UI with visual countdown
  - Focus session tracking integrated with projects and tasks
  - Session history and statistics
  - Dashboard Pomodoro widget
- **Projects Management**: Complete project management system
  - Create, edit, and archive projects
  - Project colors and client names
  - Billable hours and hourly rates per project
  - Project breakdown in dashboard and reports
- **Tasks Management**: Task tracking within projects
  - Create and manage tasks linked to projects
  - Task assignment for manual entries and Pomodoro sessions
  - Task filtering in reports
- **Goals System**: Goal setting and progress tracking
  - Daily, weekly, and monthly goals
  - Goal progress visualization
  - Goal alerts (80% warning, 100% completion)
  - Dashboard goal progress widget
- **Reports**: Comprehensive reporting system
  - Detailed reports with date range filtering
  - Filter by category, project, task, and domain
  - Billable vs non-billable breakdown
  - Charts and visualizations
  - Export functionality (CSV, JSON)

### Changed
- Fixed TypeScript errors in components
- Improved code organization and maintainability

## [0.1.0] - 2025-01-23

### Added
- Initial release of TimeTracker desktop application
- Automatic time tracking with activity monitoring
- Category management with custom colors and icons
- Manual time entry
- Activity timeline visualization
- Dashboard with basic statistics
- System tray integration
- Auto-start functionality
- Idle time detection and handling
- Dark mode support
- Domain and app usage statistics

### Technical Details
- Frontend: React 18 + TypeScript + Vite
- Backend: Rust + Tauri 1.5
- Database: SQLite with migrations
- UI: Tailwind CSS with dark mode
- State Management: Zustand
- Data Fetching: TanStack Query (React Query)

### Infrastructure
- GitHub Actions workflows for CI/CD
- Automated version bumping
- Release automation with changelog generation

[0.3.0]: https://github.com/your-username/time-tracker-app/releases/tag/v0.3.0
[0.2.0]: https://github.com/your-username/time-tracker-app/releases/tag/v0.2.0
[0.1.0]: https://github.com/your-username/time-tracker-app/releases/tag/v0.1.0
