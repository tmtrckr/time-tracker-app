//! Binary compatibility between the core and dynamically loaded plugins.
//!
//! Plugins hand the core a Rust trait object, and Rust has no stable ABI. The core therefore
//! loads a plugin only if its fingerprint equals its own, and checks it before calling any
//! other symbol of the library. Use [`export_plugin!`](crate::export_plugin) to export both.

use std::ffi::{c_char, CStr, CString};
use std::sync::OnceLock;

/// Bump on ANY change to a public SDK type, trait, or method order.
pub const ABI_VERSION: u32 = 1;

/// Symbol under which a plugin library exports its fingerprint.
pub const FINGERPRINT_SYMBOL: &[u8] = b"_plugin_abi_fingerprint";

/// Signature of the [`FINGERPRINT_SYMBOL`] export: a NUL-terminated static string.
pub type PluginAbiFingerprintFn = unsafe extern "C" fn() -> *const c_char;

/// Fingerprint of the SDK build linked into this binary: ABI version, exact compiler
/// version and the size of `serde_json::Value` (which depends on enabled features).
pub fn fingerprint() -> &'static CStr {
    static FINGERPRINT: OnceLock<CString> = OnceLock::new();
    FINGERPRINT.get_or_init(|| {
        CString::new(format!(
            "abi={ABI_VERSION};{};json={}",
            env!("TT_RUSTC_VERSION"),
            std::mem::size_of::<serde_json::Value>()
        ))
        .expect("fingerprint contains no NUL")
    })
}

/// Exports the FFI entry points of a dynamically loaded plugin.
///
/// ```ignore
/// time_tracker_plugin_sdk::export_plugin!(MyPlugin::new());
/// ```
#[macro_export]
macro_rules! export_plugin {
    ($ctor:expr) => {
        #[no_mangle]
        pub extern "C" fn _plugin_abi_fingerprint() -> *const ::std::ffi::c_char {
            $crate::abi::fingerprint().as_ptr()
        }

        #[allow(improper_ctypes_definitions)]
        #[no_mangle]
        pub extern "C" fn _plugin_create() -> *mut dyn $crate::Plugin {
            ::std::boxed::Box::into_raw(::std::boxed::Box::new($ctor))
        }

        /// # Safety
        /// `plugin` must come from `_plugin_create` of this library and not be used again.
        #[allow(improper_ctypes_definitions)]
        #[no_mangle]
        pub unsafe extern "C" fn _plugin_destroy(plugin: *mut dyn $crate::Plugin) {
            drop(::std::boxed::Box::from_raw(plugin));
        }
    };
}

#[cfg(test)]
mod tests {
    /// Guards the `preserve_order` feature: the host has it (through tauri), so must plugins.
    #[test]
    fn json_objects_keep_insertion_order() {
        let source = r#"{"b":1,"a":2}"#;
        let value: serde_json::Value = serde_json::from_str(source).unwrap();
        assert_eq!(value.to_string(), source);
    }
}
