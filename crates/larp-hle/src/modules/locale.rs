//! The player's language, `LARP_LOCALE` (added for the Turkish text patch, December 2026). Set to a
//! locale name such as `pl-PL`, the title is given that locale wherever it asks for the user's: the
//! system's default locale name here, and the package's user locale (`xpackage`). Unset, the host's
//! answer stands, as before. The Turkish patch puts its texts in the Polish tables, so `pl-PL` shows
//! Turkish while `en-US` (or no setting) shows English.

use super::files::host;
use crate::{HleModule, hle_export};

/// The locale `LARP_LOCALE` asks for, if any (said once).
pub(crate) fn asked() -> Option<&'static str> {
    static ASKED: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ASKED
        .get_or_init(|| {
            let v = std::env::var("LARP_LOCALE").ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
            if let Some(l) = &v {
                println!("locale         the player's locale given to the title: {l} (LARP_LOCALE)");
            }
            v
        })
        .as_deref()
}

/// `GetUserDefaultLocaleName`: `LARP_LOCALE` where set, the host's otherwise. Returns the characters
/// written with the terminating NUL, or 0 when the buffer is too small (as Windows does).
#[allow(non_snake_case)]
pub extern "system" fn GetUserDefaultLocaleName(name: *mut u16, size: i32) -> i32 {
    let Some(locale) = asked() else {
        return host!("kernel32.dll", "GetUserDefaultLocaleName": extern "system" fn(*mut u16, i32) -> i32)(name, size);
    };
    let wide: Vec<u16> = locale.encode_utf16().chain([0]).collect();
    if name.is_null() || size < wide.len() as i32 {
        return 0;
    }
    // SAFETY: the caller's buffer holds `size` characters, at least `wide.len()`.
    unsafe { std::ptr::copy_nonoverlapping(wide.as_ptr(), name, wide.len()) };
    wide.len() as i32
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "locale",
        dlls: &["api-ms-win-core-localization-*", "kernel32.dll", "kernelbase.dll"],
        exports: vec![hle_export!(GetUserDefaultLocaleName)],
    }
}
