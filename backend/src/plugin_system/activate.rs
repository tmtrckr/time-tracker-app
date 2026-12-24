//! The single path by which a loaded plugin becomes active (startup, enable and install).

use std::sync::Arc;
use time_tracker_plugin_sdk::Plugin;
use crate::database::Database;
use crate::plugin_system::api::PluginAPI;
use crate::plugin_system::discovery::ExposedTable;
use crate::plugin_system::{ExtensionRegistry, PluginRegistry};

/// Initializes a loaded plugin, creates its schema and registers it.
/// On error the plugin instance is dropped; the caller unloads its library.
pub fn activate(
    db: &Arc<Database>,
    extensions: &Arc<ExtensionRegistry>,
    registry: &PluginRegistry,
    plugin_id: &str,
    mut plugin: Box<dyn Plugin>,
    exposed_tables: &[ExposedTable],
) -> Result<(), String> {
    extensions.register_exposed_tables(plugin_id, exposed_tables)?;

    let api = PluginAPI::new(Arc::clone(db), Arc::clone(extensions), plugin_id.to_string());
    plugin
        .initialize(&api)
        .map_err(|e| format!("Failed to initialize plugin {plugin_id}: {e}"))?;

    db.apply_plugin_schema(extensions, plugin_id)?;

    registry.register(plugin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_system::loader::PluginLoader;
    use crate::plugin_system::test_support::{install_fixture, TempDir, ABORTING_CREATE};
    use std::path::{Path, PathBuf};
    use time_tracker_plugin_sdk::extensions::TableColumn;
    use time_tracker_plugin_sdk::{EntityType, PluginAPIInterface, PluginInfo, SchemaChange};

    struct TablePlugin(PluginInfo);

    impl Plugin for TablePlugin {
        fn info(&self) -> &PluginInfo {
            &self.0
        }

        fn initialize(&mut self, api: &dyn PluginAPIInterface) -> Result<(), String> {
            api.register_schema_extension(
                EntityType::Activity,
                vec![SchemaChange::CreateTable {
                    table: "notes".to_string(),
                    columns: vec![TableColumn {
                        name: "id".to_string(),
                        column_type: "INTEGER".to_string(),
                        primary_key: true,
                        nullable: false,
                        default: None,
                        foreign_key: None,
                        auto_timestamp: None,
                    }],
                }],
            )
        }

        fn invoke_command(
            &self,
            _: &str,
            _: serde_json::Value,
            api: &dyn PluginAPIInterface,
        ) -> Result<serde_json::Value, String> {
            api.insert_own_table("notes", serde_json::json!({ "id": 5 }))
        }

        fn shutdown(&self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn activate_creates_tables() {
        let db = Arc::new(Database::new(PathBuf::from(":memory:")).unwrap());
        let extensions = Arc::new(ExtensionRegistry::new());
        let registry = PluginRegistry::new(Arc::clone(&db));
        let plugin = Box::new(TablePlugin(PluginInfo {
            id: "notes-plugin".to_string(),
            name: "Notes".to_string(),
            version: "1.0.0".to_string(),
            description: None,
        }));

        activate(&db, &extensions, &registry, "notes-plugin", plugin, &[]).unwrap();

        let api = PluginAPI::new(db, extensions, "notes-plugin".to_string());
        let inserted = registry
            .invoke_plugin_command("notes-plugin", "add", serde_json::Value::Null, &api)
            .unwrap();
        assert_eq!(inserted["id"], 5);
    }

    /// Loads the release builds of the four sibling plugin repositories. Run with
    /// `TT_PLUGIN_ROOT=<their parent directory>` after `cargo build --release` in each.
    #[test]
    #[ignore = "needs the plugin repositories built (TT_PLUGIN_ROOT)"]
    fn real_plugins_load_and_serve() {
        let root = PathBuf::from(std::env::var("TT_PLUGIN_ROOT").expect("TT_PLUGIN_ROOT"));
        let temp = TempDir::new("real-plugins");
        let loader = PluginLoader::new(temp.path().join("plugins"));
        let db = Arc::new(Database::new(PathBuf::from(":memory:")).unwrap());
        let install_row = |name: &str| {
            let manifest = loader.get_manifest_path("TimeTracker", name).unwrap();
            db.install_plugin_with_repo(
                name, name, "1.1.0", None, None, manifest.to_str(), None, None, Some("TimeTracker"),
            )
            .unwrap();
        };

        let repos = [
            ("plugin-billing", "billing-plugin", "billing_plugin"),
            ("plugin-goals", "goals-plugin", "goals_plugin"),
            ("plugin-pomodoro", "pomodoro-plugin", "pomodoro_plugin"),
            ("plugin-projects-tasks", "projects-tasks-plugin", "projects_tasks_plugin"),
        ];
        for (repo, name, library) in repos {
            let repo: &Path = &root.join(repo);
            let target = loader.get_plugin_dir("TimeTracker", name);
            std::fs::create_dir_all(&target).unwrap();
            let file = format!(
                "{}{library}{}",
                std::env::consts::DLL_PREFIX,
                std::env::consts::DLL_SUFFIX
            );
            std::fs::copy(repo.join("target/release").join(&file), target.join(&file)).unwrap();
            std::fs::copy(repo.join("plugin.toml"), target.join("plugin.toml")).unwrap();
            install_row(name);
        }
        install_fixture(&loader, "TimeTracker", "stale-plugin", ABORTING_CREATE);
        install_row("stale-plugin");

        let extensions = Arc::new(ExtensionRegistry::new());
        let registry = PluginRegistry::new(Arc::clone(&db));
        let loaded = loader.load_all_installed_plugins(&db).unwrap();
        let mut ids: Vec<&str> = loaded.iter().map(|(id, _, _)| id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, repos.map(|(_, name, _)| name));

        for (id, plugin, manifest) in loaded {
            let exposed = manifest.plugin.exposed_tables.unwrap_or_default();
            activate(&db, &extensions, &registry, &id, plugin, &exposed).unwrap();
        }

        let call = |plugin: &str, command: &str, params: serde_json::Value| {
            let api = PluginAPI::new(Arc::clone(&db), Arc::clone(&extensions), plugin.to_string());
            registry
                .invoke_plugin_command(plugin, command, params, &api)
                .unwrap_or_else(|e| panic!("{plugin} {command}: {e}"))
        };
        for table in ["goals", "focus_sessions", "projects", "tasks"] {
            assert!(extensions.get_table_owner(table).is_some(), "{table} not registered");
            db.plugin_select_table(table, None, None, None).unwrap();
        }
        let api = PluginAPI::new(Arc::clone(&db), Arc::clone(&extensions), "billing-plugin".into());
        let categories = api.get_categories().unwrap();
        assert!(categories[0].get("is_billable").is_some(), "{categories}");

        // A category filter and the Pomodoro table exposed to Goals are both exercised
        let now = chrono::Utc::now().timestamp();
        db.upsert_activity("editor", Some("main.rs"), None, now - 60).unwrap();
        let goal_id = call(
            "goals-plugin",
            "create_goal",
            serde_json::json!({ "goal_type": "daily", "target_seconds": 5, "start_date": now - 3600 }),
        );
        let progress = call(
            "goals-plugin",
            "get_goal_progress",
            serde_json::json!({ "goal_id": goal_id, "start": now - 3600, "end": now }),
        );
        assert_eq!(progress["current_seconds"], 5, "{progress}");
        let api = PluginAPI::new(Arc::clone(&db), Arc::clone(&extensions), "goals-plugin".into());
        api.query_plugin_table("pomodoro-plugin", "focus_sessions", None, None, None).unwrap();
        call("goals-plugin", "check_goal_alerts", serde_json::json!({}));
    }
}
