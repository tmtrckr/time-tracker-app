use std::process::Command;

/// Exposes the exact compiler version to `abi::fingerprint()`: Rust has no stable ABI.
fn main() {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .arg("--version")
        .output()
        .expect("failed to run rustc --version");
    let version = String::from_utf8(output.stdout).expect("rustc --version is not UTF-8");
    println!("cargo:rustc-env=TT_RUSTC_VERSION={}", version.trim());
    println!("cargo:rerun-if-env-changed=RUSTC");
    println!("cargo:rerun-if-changed=build.rs");
}
