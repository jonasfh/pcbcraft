//! Display language hint for the text crate on Windows and macOS.
//!
//! Linux keeps `LC_*` and `LANG` first, so this module sets no hint there.
//!
//! # Dependencies
//! - crates/text/src/lib.rs
//!
//! # Do not
//! - Set a hint on Linux from here.

/// Passes the operating system display language to the text crate when known.
pub fn apply_display_language_hint() {
    #[cfg(not(target_os = "linux"))]
    if let Some(locale) = sys_locale::get_locale() {
        if let Some(hint) = pcbcraft_text::system_language_hint_from_platform(Some(&locale)) {
            pcbcraft_text::set_system_language_hint(hint);
        }
    }
}
