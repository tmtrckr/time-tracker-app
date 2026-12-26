// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod capture;
mod commands;
mod database;
mod idle;
mod idle_prompt;
mod mcp;
mod plugin_system;
mod speech;
mod tracker;
mod tray;
mod window;

use commands::AppState;
use database::Database;
use idle_prompt::CloseAction;
use plugin_system::{PluginRegistry, ExtensionRegistry};
use plugin_system::loader::PluginLoader;
use std::sync::{Arc, Mutex};
use tauri::Manager;

/// Registers what the `capture_*` and `agents_*` commands take as `State`. Tauri looks state up by type, so a
/// mismatch compiles and then panics on the first call.
fn manage_services<R: tauri::Runtime>(app: &impl Manager<R>, capture: Arc<capture::Manager>, server: Arc<mcp::Server>) {
    app.manage(capture);
    app.manage(server);
}

fn setting_on(window: &tauri::Window, key: &str) -> bool {
    window
        .try_state::<commands::AppState>()
        .is_some_and(|state| matches!(state.db.get_setting(key), Ok(Some(value)) if value == "true"))
}

fn main() {
    // Get data directory
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("timetracker");

    // Initialize database
    let db_path = data_dir.join("data.db");
    let db = Arc::new(
        Database::new(db_path).expect("Failed to initialize database"),
    );

    // Initialize plugin system
    let extension_registry = Arc::new(ExtensionRegistry::new());
    let plugin_registry = Arc::new(PluginRegistry::new(Arc::clone(&db)));
    
    // Get plugins directory
    let plugins_dir = data_dir.join("plugins");
    let plugin_loader = PluginLoader::new(plugins_dir);

    // Create app state
    let plugin_loader_arc = Arc::new(plugin_loader);
    let app_state = AppState {
        db: Arc::clone(&db),
        tracker: Arc::new(Mutex::new(None)),
        thinking_mode_entry_id: Arc::new(Mutex::new(None)),
        plugin_registry: Some(Arc::clone(&plugin_registry)),
        extension_registry: Some(Arc::clone(&extension_registry)),
        plugin_loader: Some(Arc::clone(&plugin_loader_arc)),
    };

    let tray_state = Arc::new(tray::TrayState::default());

    // Build Tauri application
    tauri::Builder::default()
        .manage(app_state)
        .manage(Mutex::new(idle_prompt::PromptQueue::default()))
        .manage(Arc::clone(&tray_state))
        .system_tray(tray::create_tray())
        .on_system_tray_event(|app, event| {
            tray::handle_tray_event(app, event);
        })
        .on_window_event(|event| {
            let window = event.window();
            match event.event() {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    match idle_prompt::close_action(window.label(), setting_on(window, "minimize_to_tray")) {
                        CloseAction::SkipPrompt => {
                            api.prevent_close();
                            idle_prompt::skip_shown(&window.app_handle());
                        }
                        CloseAction::HideToTray => {
                            window.hide().ok();
                            api.prevent_close();
                        }
                        CloseAction::Quit => {
                            // The app is closing: stop listening first
                            if let Some(capture) = window.try_state::<Arc<capture::Manager>>() {
                                capture.shutdown();
                            }
                            // Stop tracker before closing
                            if let Some(state) = window.try_state::<commands::AppState>() {
                                if let Ok(Some(tracker)) = state.tracker.lock().map(|t| t.clone()) {
                                    tracker.stop();
                                }
                            }
                            // An open prompt window would keep the stopped app alive.
                            if window.app_handle().get_window(idle_prompt::WINDOW).is_some() {
                                window.app_handle().exit(0);
                            }
                        }
                    }
                }
                // Minimizing has no event of its own; it arrives as a resize.
                tauri::WindowEvent::Resized(_) => {
                    if window.label() == "main" && window.is_minimized().unwrap_or(false) && setting_on(window, "minimize_to_tray") {
                        window.hide().ok();
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_activities,
            commands::get_activity,
            commands::update_activity_category,
            commands::delete_activity,
            commands::reapply_categorization_rules,
            commands::get_categories,
            commands::create_category,
            commands::update_category,
            commands::delete_category,
            commands::reset_system_category,
            commands::get_rules,
            commands::add_rule,
            commands::create_rule,
            commands::update_rule,
            commands::delete_rule,
            commands::add_manual_entry,
            commands::create_manual_entry,
            commands::update_manual_entry,
            commands::delete_manual_entry,
            commands::get_manual_entries,
            commands::start_manual_entry,
            commands::stop_manual_entry,
            commands::get_today_total,
            commands::get_setting,
            commands::set_setting,
            commands::get_settings,
            commands::update_settings,
            commands::enable_autostart,
            commands::disable_autostart,
            commands::is_autostart_enabled,
            commands::get_stats,
            commands::get_daily_stats,
            commands::get_top_apps,
            commands::get_category_usage,
            commands::get_hourly_activity,
            commands::get_productive_time,
            commands::pause_tracking,
            commands::resume_tracking,
            commands::get_tracking_status,
            commands::start_thinking_mode,
            commands::stop_thinking_mode,
            commands::get_idle_time,
            commands::check_idle_state,
            commands::classify_idle_time,
            commands::export_to_csv,
            commands::export_to_json,
            commands::show_main_window,
            commands::hide_main_window,
            commands::idle_prompt_state,
            commands::idle_prompt_save,
            commands::idle_prompt_skip,
            commands::idle_prompt_open_settings,
            // Domain commands
            commands::get_top_domains,
            // Plugin commands
            commands::get_plugin_registry,
            commands::search_plugins,
            commands::get_plugin_info,
            commands::discover_plugin,
            commands::install_plugin,
            commands::list_installed_plugins,
            commands::uninstall_plugin,
            commands::enable_plugin,
            commands::disable_plugin,
            commands::load_plugin,
            commands::unload_plugin,
            commands::invoke_plugin_command,
            commands::is_plugin_installed,
            commands::get_plugin,
            commands::get_plugin_ids,
            commands::is_plugin_loaded,
            commands::get_plugins_directory,
            commands::check_plugin_installed,
            commands::get_plugin_manifest_path,
            // Capture commands
            commands::capture_get_state,
            commands::capture_accept_consent,
            commands::capture_set_enabled,
            commands::capture_get_config,
            commands::capture_set_config,
            commands::capture_list_devices,
            commands::capture_list_models,
            commands::capture_select_model,
            commands::capture_download_model,
            commands::capture_cancel_download,
            commands::capture_delete_model,
            commands::capture_add_custom_model,
            commands::capture_get_transcripts,
            commands::capture_transcript_counts,
            commands::capture_delete_session,
            commands::capture_delete_all,
            // Agent (MCP) commands
            commands::agents_get_config,
            commands::agents_set_config,
            commands::agents_rotate_token,
            commands::agents_setup_info,
            commands::agents_test_connection,
            commands::agents_get_audit,
        ])
        .setup(move |app| {
            let app_handle = app.handle();
            let db_clone = Arc::clone(&db);

            // Start the tracker in a background thread (extension_registry for plugin data hooks)
            let extension_registry_for_tracker = app.state::<commands::AppState>().extension_registry.clone();
            let speech = Arc::new(speech::SpeechSignal::default());
            let tracker = Arc::new(tracker::Tracker::new(
                Arc::clone(&db_clone),
                extension_registry_for_tracker,
                Arc::clone(&speech),
            ));
            
            // Load settings from database and apply to tracker
            if let Ok(settings) = db_clone.get_all_settings() {
                let idle_threshold_secs = settings
                    .get("idle_threshold_seconds")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(120);
                let prompt_threshold_secs = settings
                    .get("idle_prompt_threshold_seconds")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(300);
                
                tracker.set_idle_threshold(idle_threshold_secs);
                tracker.set_prompt_threshold(prompt_threshold_secs);
            }
            
            // Store tracker reference in app state
            if let Ok(mut tracker_ref) = app.state::<commands::AppState>().tracker.lock() {
                *tracker_ref = Some(Arc::clone(&tracker));
            }
            
            // Clone app handle for the closure (needed because it's also used for tray)
            let app_handle_for_tracker = app_handle.clone();
            
            let prompt_tracker = Arc::clone(&tracker);
            tracker.start(move |duration_seconds, started_at| {
                if prompt_tracker.prompts_for(duration_seconds) {
                    let absence = idle_prompt::Absence { started_at, duration_seconds };
                    idle_prompt::present(&app_handle_for_tracker, absence);
                }
            });

            // Capture, and the MCP server that only its owner runs
            let tray_app = app_handle.clone();
            tracker.on_pause_change(move |paused| tray::set_paused(&tray_app, paused));

            let events = app_handle.clone();
            let emit: capture::Emit = Arc::new(move |event, payload| {
                if event == "capture-state" {
                    tray::set_capture(&events, &payload);
                }
                events.emit_all(event, payload).ok();
            });
            let capture = capture::Manager::spawn(capture::Deps {
                db: Arc::clone(&db_clone),
                tracker: Arc::clone(&tracker),
                speech,
                data_dir: data_dir.clone(),
                emit: Arc::clone(&emit),
                launch: capture::tt_hear_launch(data_dir.clone()),
            })?;
            let server = mcp::Server::new(mcp::Deps {
                db: Arc::clone(&db_clone),
                tracker: Arc::clone(&tracker),
                capture: Arc::clone(&capture),
                data_dir: data_dir.clone(),
                emit,
            });
            if let Err(e) = server.apply() {
                eprintln!("Warning: MCP server not started: {}", e);
            }
            manage_services(app, capture, Arc::new(server));

            // Load plugins asynchronously in background thread (non-blocking)
            let app_state = app.state::<commands::AppState>();
            if let (Some(plugin_registry), Some(extension_registry), Some(plugin_loader)) = (
                app_state.plugin_registry.as_ref(),
                app_state.extension_registry.as_ref(),
                app_state.plugin_loader.as_ref(),
            ) {
                let db_for_plugins = Arc::clone(&app_state.db);
                let plugin_registry_for_loading = Arc::clone(plugin_registry);
                let extension_registry_for_loading = Arc::clone(extension_registry);
                let plugin_loader_for_loading = Arc::clone(plugin_loader);

                std::thread::spawn(move || {
                    eprintln!("Starting async plugin loading...");

                    // Load and initialize all installed plugins dynamically
                    match plugin_loader_for_loading.load_all_installed_plugins(&db_for_plugins) {
                        Ok(dynamic_plugins) => {
                            for (plugin_id, plugin, manifest) in dynamic_plugins {
                                match plugin_system::activate::activate(
                                    &db_for_plugins,
                                    &extension_registry_for_loading,
                                    &plugin_registry_for_loading,
                                    &plugin_id,
                                    plugin,
                                    manifest.plugin.exposed_tables.as_deref().unwrap_or_default(),
                                ) {
                                    Ok(()) => eprintln!("Initialized and registered dynamic plugin: {}", plugin_id),
                                    Err(e) => {
                                        eprintln!("Warning: {}", e);
                                        plugin_loader_for_loading.unload_plugin_library(&plugin_id).ok();
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            eprintln!("Warning: Failed to load dynamic plugins: {}", e);
                        }
                    }

                    eprintln!("Plugin loading completed");
                });
            }

            // Start tray update timer
            let db_for_tray = Arc::clone(&db_clone);
            let app_handle_for_tray = app_handle.clone();
            
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    
                    if let Ok(total) = db_for_tray.get_today_total() {
                        tray::update_tray_time(&app_handle_for_tray, total);
                    }
                }
            });

            // The window is created hidden, so that starting in the tray never flashes it.
            if let Some(window) = app.get_window("main") {
                if !setting_on(&window, "start_in_tray") {
                    tray::show_window(&app_handle);
                }
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_and_agent_commands_find_their_state() {
        let data_dir = std::env::temp_dir().join(format!("tt-state-{}", std::process::id()));
        let db = Arc::new(Database::new(data_dir.join("data.db")).unwrap());
        let speech = Arc::new(speech::SpeechSignal::default());
        let tracker = Arc::new(tracker::Tracker::new(db.clone(), None, speech.clone()));
        let emit: capture::Emit = Arc::new(|_, _| {});
        let capture = capture::Manager::spawn(capture::Deps {
            db: db.clone(),
            tracker: tracker.clone(),
            speech,
            data_dir: data_dir.clone(),
            emit: emit.clone(),
            launch: capture::tt_hear_launch(data_dir.clone()),
        })
        .unwrap();
        let server = mcp::Server::new(mcp::Deps { db, tracker, capture: capture.clone(), data_dir: data_dir.clone(), emit });

        let app = tauri::test::mock_app();
        manage_services(&app, capture.clone(), Arc::new(server));

        // `state()` infers the type each command asks for and panics if nothing of that type is managed.
        assert!(!commands::capture::capture_get_state(app.state()).enabled);
        assert!(!commands::agents::agents_get_config(app.state()).unwrap().listening);

        capture.shutdown();
        drop(app);
        std::fs::remove_dir_all(&data_dir).ok();
    }
}
