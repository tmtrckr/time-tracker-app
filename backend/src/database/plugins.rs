//! Plugin management database operations

use std::collections::HashSet;
use super::common::Database;
use crate::plugin_system::extensions::{AutoTimestamp, ExtensionRegistry, SchemaChange, TableColumn};
use rusqlite::{Connection, Result, params};

/// Core tables that plugin columns may reference.
const REFERENCEABLE_CORE_TABLES: &[&str] = &["categories", "activities", "manual_entries"];

/// `CREATE TABLE` statement for a plugin table.
///
/// Foreign keys are emitted only towards core tables and `own_tables` (the plugin's own):
/// with `foreign_keys=ON`, referencing the table of a plugin that is not installed would
/// make every insert fail.
pub(crate) fn create_table_sql(
    table: &str,
    columns: &[TableColumn],
    own_tables: &HashSet<&str>,
) -> String {
    let column_defs: Vec<String> = columns
        .iter()
        .map(|col| {
            let mut def = format!("{} {}", col.name, col.column_type);
            let column_type = col.column_type.to_ascii_uppercase();

            // The type may already spell out the key; SQLite rejects a second one.
            if col.primary_key && !column_type.contains("PRIMARY KEY") {
                def.push_str(" PRIMARY KEY");
                if column_type.trim() == "INTEGER" {
                    def.push_str(" AUTOINCREMENT");
                }
            }
            if !col.nullable {
                def.push_str(" NOT NULL");
            }
            if let Some(default_val) = &col.default {
                def.push_str(&format!(" DEFAULT {}", default_val));
            }
            if let Some(fk) = &col.foreign_key {
                let target = fk.table.as_str();
                if REFERENCEABLE_CORE_TABLES.contains(&target) || own_tables.contains(target) {
                    def.push_str(&format!(" REFERENCES {}({})", fk.table, fk.column));
                }
            }
            def
        })
        .collect();

    format!("CREATE TABLE IF NOT EXISTS {} ({})", table, column_defs.join(", "))
}

fn create_table(
    conn: &Connection,
    table: &str,
    columns: &[TableColumn],
    own_tables: &HashSet<&str>,
) -> Result<(), String> {
    let table_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
            params![table],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if table_exists {
        return Ok(());
    }

    conn.execute(&create_table_sql(table, columns, own_tables), [])
        .map_err(|e| format!("Failed to create table {}: {}", table, e))?;

    // Create indexes for foreign keys
    for col in columns.iter().filter(|c| c.foreign_key.is_some()) {
        let index_sql = format!(
            "CREATE INDEX IF NOT EXISTS idx_{}_{} ON {}({})",
            table, col.name, table, col.name
        );
        conn.execute(&index_sql, []).ok();
    }

    // Record auto-timestamp columns for this table
    let timestamp_column = |kind: AutoTimestamp| {
        columns
            .iter()
            .find(|c| c.auto_timestamp == Some(kind))
            .map(|c| c.name.as_str())
    };
    let created_col = timestamp_column(AutoTimestamp::Created);
    let updated_col = timestamp_column(AutoTimestamp::Updated);
    if created_col.is_some() || updated_col.is_some() {
        conn.execute(
            "INSERT OR REPLACE INTO plugin_auto_timestamps (table_name, created_at_col, updated_at_col) VALUES (?, ?, ?)",
            params![table, created_col, updated_col],
        )
        .map_err(|e| format!("Failed to record timestamps of {}: {}", table, e))?;
    }
    Ok(())
}

/// Applies an AddColumn, AddIndex or AddForeignKey change.
fn alter_schema(conn: &Connection, change: &SchemaChange) -> Result<(), String> {
    match change {
        SchemaChange::CreateTable { .. } => {}
        SchemaChange::AddColumn { table, column, column_type, default, foreign_key } => {
            // Check if column already exists
            let column_exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?) WHERE name = ?)",
                    params![table, column],
                    |row| row.get(0),
                )
                .map_err(|e| e.to_string())?;

            if !column_exists {
                let mut sql = format!("ALTER TABLE {} ADD COLUMN {} {}", table, column, column_type);
                if let Some(default_val) = default {
                    sql.push_str(&format!(" DEFAULT {}", default_val));
                }
                conn.execute(&sql, [])
                    .map_err(|e| format!("Failed to add column {} to {}: {}", column, table, e))?;

                // SQLite cannot add a foreign key via ADD COLUMN; index the column instead
                if foreign_key.is_some() {
                    let index_sql = format!(
                        "CREATE INDEX IF NOT EXISTS idx_{}_{} ON {}({})",
                        table, column, table, column
                    );
                    conn.execute(&index_sql, []).ok();
                }
            }
        }
        SchemaChange::AddIndex { table, index, columns } => {
            let sql = format!(
                "CREATE INDEX IF NOT EXISTS {} ON {}({})",
                index, table, columns.join(", ")
            );
            conn.execute(&sql, [])
                .map_err(|e| format!("Failed to create index {}: {}", index, e))?;
        }
        SchemaChange::AddForeignKey { table, column, .. } => {
            // SQLite doesn't support adding foreign keys after table creation
            // We'll just create an index for performance
            let sql = format!(
                "CREATE INDEX IF NOT EXISTS idx_{}_{}_fk ON {}({})",
                table, column, table, column
            );
            conn.execute(&sql, []).ok();
        }
    }
    Ok(())
}

impl Database {
    /// Check if a plugin is installed
    pub fn is_plugin_installed(&self, plugin_id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM installed_plugins WHERE id = ?)",
                params![plugin_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("Failed to check plugin installation: {}", e))?;
        Ok(exists)
    }

    /// Install a plugin (simple version)
    pub fn install_plugin(
        &self,
        plugin_id: &str,
        name: &str,
        version: &str,
        description: Option<&str>,
    ) -> Result<(), String> {
        self.install_plugin_with_repo(
            plugin_id,
            name,
            version,
            description,
            None,
            None,
            None,
            None,
            None,
        )
    }

    /// Install a plugin with repository URL and manifest path
    pub fn install_plugin_with_repo(
        &self,
        plugin_id: &str,
        name: &str,
        version: &str,
        description: Option<&str>,
        repository_url: Option<&str>,
        manifest_path: Option<&str>,
        frontend_entry: Option<&str>,
        frontend_components: Option<&str>,
        author: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let installed_at = chrono::Utc::now().timestamp();
        
        conn.execute(
            "INSERT OR REPLACE INTO installed_plugins (id, name, version, description, repository_url, manifest_path, frontend_entry, frontend_components, author, installed_at, enabled) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![plugin_id, name, version, description, repository_url, manifest_path, frontend_entry, frontend_components, author, installed_at, true],
        )
        .map_err(|e| format!("Failed to install plugin: {}", e))?;
        
        Ok(())
    }

    /// Uninstall a plugin
    pub fn uninstall_plugin(&self, plugin_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM installed_plugins WHERE id = ?",
            params![plugin_id],
        )
        .map_err(|e| format!("Failed to uninstall plugin: {}", e))?;
        
        Ok(())
    }

    /// Enable/disable a plugin
    pub fn set_plugin_enabled(&self, plugin_id: &str, enabled: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE installed_plugins SET enabled = ? WHERE id = ?",
            params![enabled, plugin_id],
        )
        .map_err(|e| format!("Failed to update plugin status: {}", e))?;
        
        Ok(())
    }

    /// Get all installed plugins
    pub fn get_installed_plugins(&self) -> Result<Vec<(String, String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, bool)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, version, description, repository_url, manifest_path, frontend_entry, frontend_components, author, enabled FROM installed_plugins")
            .map_err(|e| format!("Failed to prepare query: {}", e))?;
        
        let plugins = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, bool>(9)?,
                ))
            })
            .map_err(|e| format!("Failed to query plugins: {}", e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Failed to collect plugins: {}", e))?;
        
        Ok(plugins)
    }

    /// Apply the schema changes one plugin registered, in a transaction of its own.
    pub fn apply_plugin_schema(
        &self,
        registry: &ExtensionRegistry,
        plugin_id: &str,
    ) -> Result<(), String> {
        let changes = registry.schema_changes_for(plugin_id);
        let own_tables: HashSet<&str> = changes
            .iter()
            .filter_map(|change| match change {
                SchemaChange::CreateTable { table, .. } => Some(table.as_str()),
                _ => None,
            })
            .collect();

        let apply = || -> Result<(), String> {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let tx = conn
                .unchecked_transaction()
                .map_err(|e| format!("Failed to start transaction: {}", e))?;

            // Tables first: the other changes may target them
            for change in &changes {
                if let SchemaChange::CreateTable { table, columns } = change {
                    create_table(&tx, table, columns, &own_tables)?;
                }
            }
            for change in &changes {
                alter_schema(&tx, change)?;
            }

            tx.commit().map_err(|e| format!("Failed to commit transaction: {}", e))
        };
        apply().map_err(|e| format!("Plugin {}: {}", plugin_id, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_system::extensions::{EntityType, Extension, ExtensionType, ForeignKey};
    use std::path::PathBuf;

    fn column(name: &str, column_type: &str) -> TableColumn {
        TableColumn {
            name: name.to_string(),
            column_type: column_type.to_string(),
            primary_key: false,
            nullable: true,
            default: None,
            foreign_key: None,
            auto_timestamp: None,
        }
    }

    fn references(name: &str, table: &str) -> TableColumn {
        TableColumn {
            foreign_key: Some(ForeignKey { table: table.to_string(), column: "id".to_string() }),
            ..column(name, "INTEGER")
        }
    }

    /// The shape the Goals and Pomodoro plugins declare.
    fn goals_columns() -> Vec<TableColumn> {
        vec![
            TableColumn {
                primary_key: true,
                nullable: false,
                ..column("id", "INTEGER PRIMARY KEY AUTOINCREMENT")
            },
            TableColumn { nullable: false, ..column("goal_type", "TEXT") },
            TableColumn {
                default: Some("TRUE".to_string()),
                ..column("active", "BOOLEAN DEFAULT TRUE")
            },
            references("category_id", "categories"),
            references("project_id", "projects"),
        ]
    }

    fn register(registry: &ExtensionRegistry, plugin_id: &str, table: &str, columns: Vec<TableColumn>) {
        registry
            .register(Extension {
                plugin_id: plugin_id.to_string(),
                entity_type: EntityType::Activity,
                extension_type: ExtensionType::DatabaseSchema,
                schema_changes: vec![SchemaChange::CreateTable { table: table.to_string(), columns }],
                model_fields: vec![],
                hook: None,
                query_filters: vec![],
            })
            .unwrap();
    }

    fn database() -> Database {
        Database::new(PathBuf::from(":memory:")).unwrap()
    }

    fn execute(db: &Database, sql: &str) -> rusqlite::Result<usize> {
        db.conn.lock().unwrap().execute(sql, [])
    }

    #[test]
    fn duplicate_primary_key_ddl_executes() {
        let db = database();
        execute(&db, &create_table_sql("goals", &goals_columns(), &HashSet::new())).unwrap();

        let plain = vec![
            TableColumn { primary_key: true, ..column("id", "INTEGER") },
            column("note", "TEXT"),
        ];
        let sql = create_table_sql("notes", &plain, &HashSet::new());
        assert_eq!(sql.matches("PRIMARY KEY").count(), 1, "{sql}");
        execute(&db, &sql).unwrap();
        execute(&db, "INSERT INTO notes (note) VALUES ('a')").unwrap();
        execute(&db, "INSERT INTO notes (note) VALUES ('b')").unwrap();
        assert_eq!(db.conn.lock().unwrap().last_insert_rowid(), 2);
    }

    #[test]
    fn missing_fk_target_is_omitted() {
        let db = database();
        let registry = ExtensionRegistry::new();
        register(&registry, "goals-plugin", "goals", goals_columns());

        db.apply_plugin_schema(&registry, "goals-plugin").unwrap();

        execute(&db, "INSERT INTO goals (goal_type, project_id) VALUES ('daily', 42)").unwrap();
        // The core reference is still enforced.
        assert!(execute(&db, "INSERT INTO goals (goal_type, category_id) VALUES ('daily', 999999)").is_err());
    }

    #[test]
    fn one_plugin_failure_does_not_block_others() {
        let db = database();
        let registry = ExtensionRegistry::new();
        register(&registry, "broken-plugin", "broken", vec![column("id", "INTEGER, ,")]);
        register(&registry, "good-plugin", "good", vec![column("id", "INTEGER")]);

        let error = db.apply_plugin_schema(&registry, "broken-plugin").unwrap_err();
        assert!(error.contains("broken-plugin"), "{error}");
        db.apply_plugin_schema(&registry, "good-plugin").unwrap();

        execute(&db, "INSERT INTO good (id) VALUES (1)").unwrap();
    }
}
