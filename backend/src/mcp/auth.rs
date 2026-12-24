//! The per-install token a bridge must present. It lives in a file only this user can read.

use std::fs;
use std::io::Write;
use std::path::Path;

/// Writes a new token, replacing any old one: bridges holding the old one are refused from now on.
pub fn rotate(path: &Path) -> Result<(), String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| e.to_string())?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut options = fs::OpenOptions::new();
        options.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            options.mode(0o600);
            if path.exists() {
                fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
            }
        }
        // On Windows the file inherits the per-user ACL of the data directory.
        options.open(path)?.write_all(token.as_bytes())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

/// Compares in constant time. A missing or empty token file admits nobody.
pub fn verify(path: &Path, offered: &str) -> bool {
    let Ok(expected) = fs::read_to_string(path) else { return false };
    let expected = expected.trim().as_bytes();
    !expected.is_empty()
        && expected.len() == offered.len()
        && expected.iter().zip(offered.bytes()).fold(0, |diff, (&a, b)| diff | (a ^ b)) == 0
}
