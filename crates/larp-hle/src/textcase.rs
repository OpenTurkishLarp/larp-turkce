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
//!
//! Names the Turkish text keeps from the English one (Lucia, Vice City,
//! Leonida, Ambrosia, ...) keep their English capitals (`LUCIA`, not `LUCİA`):
//! the capitalising's entry is hooked too, and for each `i` it will hand the
//! letter function (it skips what is between `~` and `~`) the word around it is
//! looked up in [`NAMES`]; the letter hook takes those marks in order.

use larp_loader::callhook::{self, Regs};

/// The title's capital of a letter (`ecx`, the result in `eax`).
const CAPITAL_ENTRY: usize = 0x0166_a200;
/// `vmovd xmm1, ecx; mov eax, ecx`.
const CAPITAL_PROLOGUE: [u8; 6] = [0xc5, 0xf9, 0x6e, 0xc9, 0x89, 0xc8];
/// The title's capitalising (or lower-casing) of a label, letter by letter
/// (`.pdata`: `0x1669fc0`..`0x166a1f2`).
const CASE_MAP: std::ops::Range<usize> = 0x0166_9fc0..0x0166_a1f2;

/// The title's capitalising of a label: its entry (`rcx` the UTF-8 label,
/// `rdx` the output, `r8` its size, `r9` the letter function).
const CASE_MAP_ENTRY: usize = 0x0166_9fc0;
/// `push r15; push r14; push r13; push r12`.
const CASE_MAP_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
/// The longest label read at the capitalising's entry.
const LONGEST_LABEL: usize = 2048;

/// Words with a lower-case `i` that the Turkish text keeps from the English one
/// (names of people, places, brands): made from the title's English text and
/// the Turkish text patch's (words met capitalised in both, with an `i`, no
/// Turkish letter, and not met in lower case in the Turkish text, so `bile`,
/// `bir`, `silah` are not among them). One a line.
static NAMES: &str = include_str!("textcase_names.txt");

fn names() -> &'static std::collections::HashSet<&'static str> {
    static SET: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
    SET.get_or_init(|| NAMES.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
}

/// Whether `word` is one the Turkish text keeps from the English one.
pub fn is_foreign_name(word: &str) -> bool {
    names().contains(word)
}

/// For each `i` the title will hand its letter function while it capitalises
/// `label` (it skips what is between `~` and `~`, and hands the closing `~`),
/// in order: whether it is in a foreign name (the title's own capital, `I`).
/// A word is a run of letters; an apostrophe ends it (`City'nin`: `City`, `nin`).
pub fn foreign_i_marks(label: &str) -> Vec<bool> {
    let chars: Vec<char> = label.chars().collect();
    let mut word_of: Vec<Option<(usize, usize)>> = vec![None; chars.len()];
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            for slot in &mut word_of[start..i] {
                *slot = Some((start, i));
            }
        } else {
            i += 1;
        }
    }
    let mut marks = Vec::new();
    let mut in_token = false;
    for (at, &c) in chars.iter().enumerate() {
        if c == '~' {
            in_token = !in_token;
            continue;
        }
        if in_token {
            continue;
        }
        if c == 'i' {
            let foreign = word_of[at].is_some_and(|(s, e)| is_foreign_name(&chars[s..e].iter().collect::<String>()));
            marks.push(foreign);
        }
    }
    marks
}

thread_local! {
    /// The marks of the label being capitalised on this thread ([`foreign_i_marks`]).
    static FOREIGN_I: std::cell::RefCell<std::collections::VecDeque<bool>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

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
    if letter == 0x69 && FOREIGN_I.with(|q| q.borrow_mut().pop_front()).unwrap_or(false) {
        // In a name the Turkish text keeps from the English one: the title's `I`.
        return;
    }
    if let Some(capital) = turkish_capital(letter) {
        // SAFETY: as above; the function reads its letter from `ecx`.
        unsafe { (*regs).rcx = u64::from(capital) };
    }
}

/// The capitalising's entry: the marks of its label's `i`s, for the letter hook.
///
/// # Safety
/// `callhook`'s saved registers at [`CASE_MAP_ENTRY`].
unsafe extern "C" fn case_map_entered(regs: *mut Regs) {
    let base = BASE.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: the saved registers.
    let (label, letter_fn) = unsafe { ((*regs).rcx, (*regs).r9 as usize) };
    let marks = if letter_fn == base + CAPITAL_ENTRY && label >= 0x1_0000 && (label >> 47) == 0 {
        let mut bytes = Vec::new();
        for at in 0..LONGEST_LABEL as u64 {
            // SAFETY: the title's NUL-terminated label, read up to its NUL.
            let b = unsafe { ((label + at) as *const u8).read() };
            if b == 0 {
                break;
            }
            bytes.push(b);
        }
        foreign_i_marks(&String::from_utf8_lossy(&bytes))
    } else {
        Vec::new()
    };
    FOREIGN_I.with(|q| {
        let mut q = q.borrow_mut();
        q.clear();
        q.extend(marks);
    });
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
        Err(e) => {
            tracing::warn!(error = %e, "text case: Turkish capitals not placed (another build?)");
            return;
        }
    }
    // SAFETY: the caller's promise; `hook_entry` checks the prologue.
    match unsafe { callhook::hook_entry(base + CASE_MAP_ENTRY, &CASE_MAP_PROLOGUE, case_map_entered) } {
        Ok(()) => tracing::info!(names = names().len(), "text case: names kept from English keep English capitals (LUCIA)"),
        Err(e) => tracing::warn!(error = %e, "text case: names get Turkish capitals too (entry not placed)"),
    }
}

#[cfg(test)]
mod tests {
    use super::{foreign_i_marks, is_foreign_name, turkish_capital};

    #[test]
    fn names_kept_from_english_keep_their_english_capitals() {
        assert!(is_foreign_name("Lucia") && is_foreign_name("Vice") && is_foreign_name("City"));
        assert!(!is_foreign_name("bile") && !is_foreign_name("Bir") && !is_foreign_name("Silah"));
        // Lucia ile Vice City'nin: Lucia (name), ile (Turkish), Vice, City (names), nin (a Turkish ending).
        assert_eq!(foreign_i_marks("Lucia ile Vice City'nin"), vec![true, false, true, true, false]);
        // What is between `~` and `~` is not capitalised, so its `i`s are no marks.
        assert_eq!(foreign_i_marks("~input_x~ Lucia ~b~ile"), vec![true, false]);
        assert_eq!(foreign_i_marks("SİLAH"), Vec::<bool>::new());
    }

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
