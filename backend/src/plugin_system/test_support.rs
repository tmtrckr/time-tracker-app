//! Helpers for tests that load real plugin libraries.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use crate::plugin_system::loader::PluginLoader;

/// A library whose `_plugin_create` kills the test run if the loader ever calls it.
pub const ABORTING_CREATE: &str = r#"
#[no_mangle]
pub extern "C" fn _plugin_create() -> *mut u8 { std::process::abort() }
"#;

pub fn fingerprint_export(fingerprint: &str) -> String {
    format!(
        "#[no_mangle]\npub extern \"C\" fn _plugin_abi_fingerprint() -> *const u8 {{ \"{fingerprint}\\0\".as_ptr() }}\n"
    )
}

/// A fresh directory, removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tt-test-{}-{name}", std::process::id()));
        fs::remove_dir_all(&path).ok();
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // A DLL still mapped into the process cannot be deleted on Windows.
        fs::remove_dir_all(&self.0).ok();
    }
}

/// Compiles `source` to a dynamic library in `dir`.
pub fn build_fixture(dir: &Path, source: &str) -> PathBuf {
    let source_path = dir.join("fixture.rs");
    fs::write(&source_path, source).unwrap();
    let library = dir.join(format!(
        "{}fixture{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    ));
    let status = Command::new("rustc")
        .args(["--edition", "2021", "--crate-type", "cdylib", "--crate-name", "fixture", "-o"])
        .arg(&library)
        .arg(&source_path)
        .status()
        .expect("failed to run rustc");
    assert!(status.success(), "fixture failed to compile");
    library
}

/// Writes a plugin package (manifest and library built from `source`) into `dir`.
pub fn write_package(dir: &Path, name: &str, source: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("plugin.toml"),
        format!(
            "[plugin]\nname = \"{name}\"\nversion = \"1.0.0\"\nauthor = \"acme\"\ndescription = \"\"\n\n[backend]\nlibrary_name = \"fixture\"\n"
        ),
    )
    .unwrap();
    build_fixture(dir, source)
}

/// Installs a fixture package where the loader looks for `author`/`name`.
pub fn install_fixture(loader: &PluginLoader, author: &str, name: &str, source: &str) -> PathBuf {
    write_package(&loader.get_plugin_dir(author, name), name, source)
}
