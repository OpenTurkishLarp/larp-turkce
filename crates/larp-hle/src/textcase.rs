//! Turkish capitals in the title's capitalised labels (build 1.0.2.1; RVAs
//! from the preferred base `0x140000000`).
//!
//! The title shows many labels in capitals ("KONTROL ŞEMASI", the control
//! preview's actions, the prompts' names). It capitalises a label with
//! `0x141669fc0` (UTF-8 in, UTF-8 out, `~...~` tokens kept), which maps each
//! letter with the function it is given: `0x14166a200` for capitals. That
//! one works by ranges of letters (`a`-`z` and `à`-`þ` less 0x20, Latin
//! Extended-A pairs to the even one, ...) that leave out `İ` and `ı`
//! (U+0130 / U+0131): `i` becomes `I` and `ı` stays `ı` ("SILAHı KALDıR",
//! "ÖNIZLEME").
//!
//! With `LARP_TEXT_CASE=tr` (the launcher sets it for the Turkish text patch)
//! the letter handed to `0x14166a200` by `0x141669fc0` is changed at its entry:
//! `i` to `İ` and `ı` to `I`, which it gives back as they are (capitals of
//! no range). Its one other caller (`0x143e413c0`, a case-blind match of
//! links in texts) is left as it was.

use larp_loader::callhook::{self, Regs};

/// The title's capital of a letter (`ecx`, the result in `eax`).
const CAPITAL_ENTRY: usize = 0x0166_a200;
/// `vmovd xmm1, ecx; mov eax, ecx`.
const CAPITAL_PROLOGUE: [u8; 6] = [0xc5, 0xf9, 0x6e, 0xc9, 0x89, 0xc8];
/// The title's capitalising (or lower-casing) of a label, letter by letter
/// (`.pdata`: `0x1669fc0`..`0x166a1f2`).
const CASE_MAP: std::ops::Range<usize> = 0x0166_9fc0..0x0166_a1f2;

/// The Turkish capital of `letter` where it differs from the title's: `i` is
/// `İ` and `ı` is `I`.
pub fn turkish_capital(letter: u32) -> Option<u32> {
    match letter {
        0x69 => Some(0x130),
        0x131 => Some(0x49),
        _ => None,
    }
}

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_TEXT_CASE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("tr")))
}

static BASE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// # Safety
/// `callhook`'s saved registers at [`CAPITAL_ENTRY`].
unsafe extern "C" fn capital_asked(regs: *mut Regs) {
    let base = BASE.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: the saved registers.
    let (ret, letter) = unsafe { ((*regs).ret as usize, (*regs).rcx as u32) };
    if !CASE_MAP.contains(&ret.wrapping_sub(base)) {
        return;
    }
    if let Some(capital) = turkish_capital(letter) {
        // SAFETY: as above; the function reads its letter from `ecx`.
        unsafe { (*regs).rcx = u64::from(capital) };
    }
}

/// Places the hook when `LARP_TEXT_CASE=tr` and the image is build 1.0.2.1
/// (it checks its bytes and changes nothing otherwise).
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(base: usize) {
    if !on() {
        return;
    }
    BASE.store(base, std::sync::atomic::Ordering::Relaxed);
    // SAFETY: the caller's promise; `hook_entry` checks the prologue.
    match unsafe { callhook::hook_entry(base + CAPITAL_ENTRY, &CAPITAL_PROLOGUE, capital_asked) } {
        Ok(()) => tracing::info!("text case: Turkish capitals (i -> İ, ı -> I) in capitalised labels"),
        Err(e) => tracing::warn!(error = %e, "text case: Turkish capitals not placed (another build?)"),
    }
}

#[cfg(test)]
mod tests {
    use super::turkish_capital;

    #[test]
    fn dotted_and_dotless_i_take_their_turkish_capitals() {
        assert_eq!(turkish_capital('i' as u32), Some('İ' as u32));
        assert_eq!(turkish_capital('ı' as u32), Some('I' as u32));
    }

    #[test]
    fn other_letters_are_left_to_the_title() {
        for c in ['I', 'İ', 'a', 'ş', 'ğ', 'ç', 'ö', 'ü', '~', 'j'] {
            assert_eq!(turkish_capital(c as u32), None, "{c}");
        }
    }
}
