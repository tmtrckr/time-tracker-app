# Time Tracker Plugin SDK

SDK for developing plugins for the Time Tracker application.

## Overview

This crate provides the core types and traits that plugins must implement to integrate with the Time Tracker application. It includes:

- **Plugin trait**: Core interface that all plugins must implement
- **Plugin API interface**: Abstract interface for plugins to interact with the core application
- **Schema extensions**: Support for plugins to extend the database schema
- **FFI bindings**: `export_plugin!` and the ABI fingerprint used for dynamic loading

## Usage

Add this to your `Cargo.toml`:

```toml
[dependencies]
time-tracker-plugin-sdk = "0.5.0"
```

## Example

```rust
use time_tracker_plugin_sdk::{Plugin, PluginInfo, PluginAPIInterface};

pub struct MyPlugin {
    info: PluginInfo,
}

impl Plugin for MyPlugin {
    fn info(&self) -> &PluginInfo {
        &self.info
    }
    
    fn initialize(&mut self, api: &dyn PluginAPIInterface) -> Result<(), String> {
        // Initialize your plugin
        Ok(())
    }
    
    fn invoke_command(&self, command: &str, params: serde_json::Value, api: &dyn PluginAPIInterface) -> Result<serde_json::Value, String> {
        // Handle plugin commands
        Ok(serde_json::json!({}))
    }
    
    fn shutdown(&self) -> Result<(), String> {
        // Cleanup resources
        Ok(())
    }
}

time_tracker_plugin_sdk::export_plugin!(MyPlugin::new());
```

## Binary compatibility

The app loads plugins as native libraries and Rust has no stable ABI, so a plugin is loaded only if its ABI fingerprint equals the app's: SDK `ABI_VERSION`, exact `rustc` version and the layout of `serde_json::Value`. `export_plugin!` exports the fingerprint; a library without a matching one is rejected before any plugin code runs.

- Use `export_plugin!`; do not hand-write the FFI functions.
- Pin the compiler with a `rust-toolchain.toml` matching the app's (`channel = "1.100.1"`).
- The SDK pins `serde_json` (with `preserve_order`) and `indexmap`; do not override them.
- Plugins built with SDK older than 0.5.0 must be rebuilt.

### Local SDK override

To build a plugin against a sibling checkout of the app, create `.cargo/config.toml` in the plugin repository (and git-ignore it):

```toml
[patch.crates-io]
time-tracker-plugin-sdk = { path = "../time-tracker-app/plugin-sdk" }
```

## Documentation

For more information, see the [Time Tracker documentation](https://github.com/bthos/time-tracker-app).

## License

MIT
