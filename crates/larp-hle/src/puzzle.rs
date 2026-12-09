//! Puzzles with the mouse & keyboard (build 1.0.2.1; RVAs from the preferred
//! base `0x140000000`).
//!
//! The title's stick and trigger puzzles (lock picks, slim jims, hot-wiring,
//! drills) read actions of their own: `LOCKPICK_LEFT_LR/UD` (the left stick),
//! `LOCKPICK_RIGHT_LR/UD` (the right stick), `LOCKPICK_SINGLE_STICK_LR/UD`,
//! `MINIGAME_PUZZLE_LT/RT` (the triggers, part-way). With the virtual pad of
//! the mouse & keyboard layer the mouse turns the camera (`LARP_MOUSE_CAMERA=
//! direct`), the move keys push the left stick all the way in eight
//! directions and the mouse buttons press a trigger all the way: such a puzzle
//! gets nothing it can use.
//!
//! Every read of an action's value goes through `0x144db8640` (`rcx` the
//! action's state, `action + 0xd0`; ~440 callers: pressed, just pressed, the
//! value, the script natives). Its entry is hooked: a read of one of the
//! watched actions stamps it ([`SEEN_US`]); an action counts once it has
//! been read on and off for [`MIN_RUN_US`] (the title reads every action
//! once now and then, which is no puzzle). The actions' states come from the
//! player's control (`0x14ab778d0`: the actions at `+0x308`, the scheme at
//! `+0x2a45`, the binding of action `id` at `+0x2a50 + 4 * id`: `u16` index,
//! `u8` scheme; the action at `actions + index * 0x160`), as the title's
//! `0x14501bdd0` resolves them. Method and addresses as in truekeys
//! (github.com/FiveNine/truekeys, MIT), checked against the image here.
//!
//! The reads follow the input, not the screen: walking straight on reads
//! `SCRIPT_LEFT_AXIS_Y` alone, standing still nothing, and a menu's
//! `GAME_MENU_TAB_LEFT/RIGHT` only while their buttons are pressed (8
//! December, a wardrobe). So the reads tell no menu screen apart
//! (`promptsremap::menu_prompts_shown` does that, by the prompts drawn).
//!
//! While a puzzle reads them ([`poll`]): the mouse places the stick it reads
//! (as `right_stick_drag` does: it stays where the mouse leaves it), the move
//! keys keep the left stick, and the mouse buttons press the triggers part-way
//! ([`trigger_ramp`]: held, the trigger goes down over `puzzle_trigger_ms`;
//! let go, it comes back as slowly). The actions read now are logged when
//! they change (`puzzle: inputs read`), for finding the next puzzle's.
//! `LARP_PUZZLE=0` or `puzzle_assist = 0` in `controls.ini` turns this off.
//!
//! A stick puzzle reads its stick only off centre, so one that has just
//! opened reads nothing: its own prompt (`INPUTGROUP_LOCKPICK_SINGLE_STICK_ALL`
//! and the like, [`prompt_drawn`]) puts the mouse on its stick for
//! [`PROMPT_US`], and a stick puzzle stays on for [`LINGER_US`] after its
//! last read. A stick the mouse holds off centre that no puzzle reads ends it
//! ([`end_sticks`]). The single-stick puzzles (key cloner, slim jim, the
//! one-stick hot-wire, a safe's screwdriver) read the right stick in the
//! Classic scheme (the title's map has `LOCKPICK_SINGLE_STICK_LR` on the
//! right stick's X where the menus have the left one; 9 December: I/J/K/L
//! opened a safe, and the mouse on both sticks walked the player out of it),
//! so the mouse places the right stick only. The fishing sticks are sticks too,
//! and `SCRIPT_LT/RT` (a drill's "lightly hold", the gym's "gradually
//! release") go down part-way as the puzzle triggers do while no weapon is out.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use larp_loader::callhook::{self, Regs};

/// The title's read of an action's value (`rcx` the action's state).
const VALUE_READ_ENTRY: usize = 0x04db_8640;
/// `push rsi; push rdi; sub rsp, 0x28`.
const VALUE_READ_PROLOGUE: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28];
/// The player's control.
const PAD_ONE: usize = 0x0ab7_78d0;
const PAD_ACTIONS: usize = 0x308;
const PAD_SCHEME: usize = 0x2a45;
const PAD_BINDINGS: usize = 0x2a50;
const ACTION_SIZE: usize = 0x160;
const ACTION_STATE: usize = 0xd0;
/// Actions in the title's table.
const ACTIONS: usize = 0x35a;
/// A read this recent counts as the puzzle being on.
const RECENT_US: u64 = 300_000;
/// Reads closer than this belong to one run of reads.
const GAP_US: u64 = 100_000;
/// A run of reads this long is a puzzle; a single read is not (the title reads
/// every action at once now and then, e.g. when the player's controls change).
const MIN_RUN_US: u64 = 100_000;
/// How often the actions' states are looked up again.
const REFRESH_US: u64 = 250_000;
/// A stick puzzle stays on this long after its last read: a centred stick is
/// not read, and the mouse would go back to the camera between two pushes.
pub const LINGER_US: u64 = 1_000_000;
/// A puzzle's own stick prompt drawn this recently puts the mouse on its stick.
pub const PROMPT_US: u64 = 3_000_000;
/// A stick the mouse holds this far off centre is read by a puzzle that is on;
/// unread for [`RECENT_US`], the puzzle is over ([`end_sticks`]).
pub const STALE_DEFLECTION: f32 = 0.5;

/// What a watched action is to the puzzle help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A lock-pick stick on the left stick.
    LeftStick,
    /// A lock-pick stick on the right stick.
    RightStick,
    /// The single-stick lock pick (which pad stick it reads is not known: both get the mouse).
    SingleStick,
    /// A puzzle's trigger, held part-way.
    Trigger,
    /// A script's trigger (`SCRIPT_LT/RT`: drills, failsafes, the gym), held
    /// part-way while no weapon is out.
    ScriptTrigger,
    /// Only logged (script inputs a puzzle may read).
    Watch,
}

/// The watched actions: id in the title's table, name, kind.
pub const WATCHED: [(usize, &str, Kind); 19] = [
    (0x15f, "LOCKPICK_LEFT_LR", Kind::LeftStick),
    (0x160, "LOCKPICK_LEFT_UD", Kind::LeftStick),
    (0x161, "LOCKPICK_RIGHT_LR", Kind::RightStick),
    (0x162, "LOCKPICK_RIGHT_UD", Kind::RightStick),
    (0x348, "LOCKPICK_SINGLE_STICK_LR", Kind::SingleStick),
    (0x349, "LOCKPICK_SINGLE_STICK_UD", Kind::SingleStick),
    (0x2df, "MINIGAME_PUZZLE_LT", Kind::Trigger),
    (0x2e0, "MINIGAME_PUZZLE_RT", Kind::Trigger),
    (0x2c3, "SCRIPT_LT", Kind::ScriptTrigger),
    (0x2c4, "SCRIPT_RT", Kind::ScriptTrigger),
    (0x2b9, "SCRIPT_LEFT_AXIS_X", Kind::Watch),
    (0x2ba, "SCRIPT_LEFT_AXIS_Y", Kind::Watch),
    (0x2bb, "SCRIPT_RIGHT_AXIS_X", Kind::Watch),
    (0x2bc, "SCRIPT_RIGHT_AXIS_Y", Kind::Watch),
    (0x290, "MINIGAME_FISHING_LEFT_AXIS_X", Kind::LeftStick),
    (0x291, "MINIGAME_FISHING_LEFT_AXIS_Y", Kind::LeftStick),
    (0x292, "MINIGAME_FISHING_RIGHT_AXIS_X", Kind::RightStick),
    (0x293, "MINIGAME_FISHING_RIGHT_AXIS_Y", Kind::RightStick),
    (0x294, "MINIGAME_FISHING_RIGHT_AXIS_DOWN_ONLY", Kind::RightStick),
];
const N: usize = WATCHED.len();

#[allow(clippy::declare_interior_mutable_const)]
const ZERO_USIZE: AtomicUsize = AtomicUsize::new(0);
#[allow(clippy::declare_interior_mutable_const)]
const ZERO_U64: AtomicU64 = AtomicU64::new(0);
/// The watched actions' states (0: not bound in the scheme now).
static STATES: [AtomicUsize; N] = [ZERO_USIZE; N];
/// When each was last read (µs since [`clock`]'s start, 0: never).
static SEEN_US: [AtomicU64; N] = [ZERO_U64; N];
/// When its current run of reads began.
static RUN_US: [AtomicU64; N] = [ZERO_U64; N];
/// When a stick puzzle's own prompt was last drawn: the left, right, single stick (0: never).
static PROMPT_SEEN_US: [AtomicU64; 3] = [ZERO_U64; 3];
static BASE: AtomicUsize = AtomicUsize::new(0);
static REFRESHED_US: AtomicU64 = AtomicU64::new(0);
static TRIGGER_MS: AtomicU32 = AtomicU32::new(DEFAULT_TRIGGER_MS);
/// Held, a trigger goes from released to all the way down in this long (and back as slowly).
pub const DEFAULT_TRIGGER_MS: u32 = 900;

fn clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u64 + 1
}

/// What the puzzle help does now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Puzzle {
    pub left_stick: bool,
    pub right_stick: bool,
    pub single_stick: bool,
    pub triggers: bool,
    /// `SCRIPT_LT/RT` are read: held part-way while no weapon is out.
    pub script_triggers: bool,
    /// A stick puzzle is on, but none of its sticks was read lately.
    pub stale: bool,
}

impl Puzzle {
    /// The mouse places the right stick (a single-stick puzzle's too).
    pub fn mouse_right(&self) -> bool {
        self.right_stick || self.single_stick
    }

    /// The mouse places the left stick (while no move key is held): only for a
    /// puzzle of the left stick alone. A single-stick puzzle reads the right
    /// one, and the left would walk the player out of it.
    pub fn mouse_left(&self) -> bool {
        self.left_stick && !self.right_stick && !self.single_stick
    }

    pub fn any(&self) -> bool {
        self.left_stick || self.right_stick || self.single_stick || self.triggers || self.script_triggers
    }
}

fn is_stick(kind: Kind) -> bool {
    matches!(kind, Kind::LeftStick | Kind::RightStick | Kind::SingleStick)
}

/// The puzzle the watched actions make at `now`: each last read at `seen`, in
/// a run of reads begun at `run`, and the stick prompts last drawn at
/// `prompts` (left, right, single). An action counts while it is read lately
/// (a stick within [`LINGER_US`]) and has been read on and off for
/// [`MIN_RUN_US`]; a stick prompt counts for [`PROMPT_US`].
pub fn puzzle_of(seen: &[u64; N], run: &[u64; N], prompts: &[u64; 3], now: u64) -> Puzzle {
    let mut p = Puzzle::default();
    let mut stick_read = false;
    for (i, &(_, _, kind)) in WATCHED.iter().enumerate() {
        let stick = is_stick(kind);
        stick_read |= stick && seen[i] != 0 && now.saturating_sub(seen[i]) <= RECENT_US;
        if !in_run(seen[i], run[i], now, if stick { LINGER_US } else { RECENT_US }) {
            continue;
        }
        match kind {
            Kind::LeftStick => p.left_stick = true,
            Kind::RightStick => p.right_stick = true,
            Kind::SingleStick => p.single_stick = true,
            Kind::Trigger => p.triggers = true,
            Kind::ScriptTrigger => p.script_triggers = true,
            Kind::Watch => {}
        }
    }
    let shown = |at: u64| at != 0 && now.saturating_sub(at) <= PROMPT_US;
    p.left_stick |= shown(prompts[0]);
    p.right_stick |= shown(prompts[1]);
    p.single_stick |= shown(prompts[2]);
    p.stale = (p.left_stick || p.right_stick || p.single_stick) && !stick_read;
    p
}

/// Whether an action last read at `seen`, in a run of reads begun at `run`, is
/// being read at `now`: within `window`, and on and off for [`MIN_RUN_US`].
fn in_run(seen: u64, run: u64, now: u64, window: u64) -> bool {
    seen != 0 && now.saturating_sub(seen) <= window && seen.saturating_sub(run) >= MIN_RUN_US
}

/// The stick prompts that open a puzzle, by the title's group names (these
/// come by name, not as `INPUTHC_0x` hashes): 0 the left stick, 1 the right,
/// 2 the single stick.
const STICK_GROUPS: [(&[u8], usize); 5] = [
    (b"INPUTGROUP_LOCKPICK_LSTICK_ALL", 0),
    (b"INPUTGROUP_MINIGAME_FISHING_LSTICK_ALL", 0),
    (b"INPUTGROUP_LOCKPICK_RSTICK_ALL", 1),
    (b"INPUTGROUP_MINIGAME_FISHING_RSTICK_ALL", 1),
    (b"INPUTGROUP_LOCKPICK_SINGLE_STICK_ALL", 2),
];

fn slot_of(kind: Kind) -> Option<usize> {
    match kind {
        Kind::LeftStick => Some(0),
        Kind::RightStick => Some(1),
        Kind::SingleStick => Some(2),
        _ => None,
    }
}

/// The stick slots a prompt's name opens: a group of [`STICK_GROUPS`], or a
/// stick action of [`WATCHED`] by name or `INPUTHC_0x` hash (a prompt may
/// name several, `A,B|options`).
pub fn prompt_slots(name: &[u8]) -> Vec<usize> {
    static HASHES: OnceLock<Vec<(u32, usize)>> = OnceLock::new();
    let hashes = HASHES.get_or_init(|| {
        WATCHED
            .iter()
            .filter_map(|&(_, n, kind)| {
                let hash = crate::promptsremap::name_hash(format!("INPUT_{n}").as_bytes())?;
                Some((hash, slot_of(kind)?))
            })
            .collect()
    });
    let name = name.strip_prefix(b"~").unwrap_or(name);
    let end = name.iter().position(|&b| b == b'~' || b == b'|').unwrap_or(name.len());
    name[..end]
        .split(|&b| b == b',')
        .filter_map(|part| {
            STICK_GROUPS.iter().find(|(g, _)| part.eq_ignore_ascii_case(g)).map(|&(_, s)| s).or_else(|| {
                let hash = crate::promptsremap::name_hash(part)?;
                hashes.iter().find(|&&(h, _)| h == hash).map(|&(_, s)| s)
            })
        })
        .collect()
}

/// A prompt the title draws (`promptsremap`'s hooks): a stick puzzle's own
/// puts the mouse on that stick for [`PROMPT_US`], before the puzzle reads it.
pub fn prompt_drawn(name: &[u8]) {
    if BASE.load(Ordering::Relaxed) == 0 {
        return;
    }
    for slot in prompt_slots(name) {
        let now = clock();
        let last = PROMPT_SEEN_US[slot].swap(now, Ordering::Relaxed);
        if last == 0 || now.saturating_sub(last) > PROMPT_US {
            let stick = ["left", "right", "single (the right)"][slot];
            tracing::info!(
                prompt = %String::from_utf8_lossy(name),
                stick,
                "puzzle: its prompt is drawn; the mouse places that stick"
            );
        }
    }
}

/// The stick puzzle is over (a stick the mouse holds off centre is not read):
/// its reads and prompts no longer count, and the mouse turns the camera again.
pub fn end_sticks() {
    for (i, &(_, _, kind)) in WATCHED.iter().enumerate() {
        if is_stick(kind) {
            SEEN_US[i].store(0, Ordering::Relaxed);
            RUN_US[i].store(0, Ordering::Relaxed);
        }
    }
    for p in &PROMPT_SEEN_US {
        p.store(0, Ordering::Relaxed);
    }
    tracing::info!("puzzle: over (the stick the mouse holds off centre is not read)");
}

/// # Safety
/// `callhook`'s saved registers at [`VALUE_READ_ENTRY`].
unsafe extern "C" fn value_read(regs: *mut Regs) {
    // SAFETY: the saved registers.
    let state = unsafe { (*regs).rcx } as usize;
    if state == 0 {
        return;
    }
    for (i, s) in STATES.iter().enumerate() {
        if s.load(Ordering::Relaxed) == state {
            let now = clock();
            let last = SEEN_US[i].swap(now, Ordering::Relaxed);
            if last == 0 || now.saturating_sub(last) > GAP_US {
                RUN_US[i].store(now, Ordering::Relaxed);
            }
            return;
        }
    }
}

fn ptr_ok(p: usize) -> bool {
    p > 0x1_0000 && (p >> 47) == 0
}

/// The state of action `id` in the control at `pad`, as the title resolves it.
///
/// # Safety
/// `pad` is the title's control object (or memory laid out like one).
pub unsafe fn action_state(pad: usize, id: usize) -> Option<usize> {
    if id >= ACTIONS {
        return None;
    }
    // SAFETY: the caller's control object; plain reads.
    unsafe {
        let actions = std::ptr::read_unaligned((pad + PAD_ACTIONS) as *const usize);
        let scheme = std::ptr::read((pad + PAD_SCHEME) as *const u8);
        let binding = pad + PAD_BINDINGS + 4 * id;
        let index = std::ptr::read_unaligned(binding as *const u16);
        let binding_scheme = std::ptr::read((binding + 2) as *const u8);
        if !ptr_ok(actions) || index == 0 || binding_scheme == 0 || binding_scheme != scheme {
            return None;
        }
        Some(actions + usize::from(index) * ACTION_SIZE + ACTION_STATE)
    }
}

fn refresh(base: usize) {
    static BOUND: AtomicUsize = AtomicUsize::new(usize::MAX);
    let pad = base + PAD_ONE;
    let mut bound = 0;
    for (i, &(id, _, _)) in WATCHED.iter().enumerate() {
        // SAFETY: the mapped title image's control object; reads only.
        let state = unsafe { action_state(pad, id) }.unwrap_or(0);
        bound += usize::from(state != 0);
        STATES[i].store(state, Ordering::Relaxed);
    }
    if BOUND.swap(bound, Ordering::Relaxed) != bound {
        tracing::info!(bound, of = N, "puzzle: watched actions found in the player's controls");
    }
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var("LARP_PUZZLE").is_ok_and(|v| v.trim() == "0"))
}

/// What the puzzle help does now (called by each mouse & keyboard pad poll).
/// Looks the actions up again now and then and logs what puzzles read.
pub fn poll() -> Puzzle {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return Puzzle::default();
    }
    let now = clock();
    if now.saturating_sub(REFRESHED_US.load(Ordering::Relaxed)) >= REFRESH_US {
        REFRESHED_US.store(now, Ordering::Relaxed);
        refresh(base);
    }
    let seen: [u64; N] = std::array::from_fn(|i| SEEN_US[i].load(Ordering::Relaxed));
    let run: [u64; N] = std::array::from_fn(|i| RUN_US[i].load(Ordering::Relaxed));
    let prompts: [u64; 3] = std::array::from_fn(|i| PROMPT_SEEN_US[i].load(Ordering::Relaxed));
    let puzzle = puzzle_of(&seen, &run, &prompts, now);
    log_changes(&seen, now, puzzle);
    puzzle
}

fn log_changes(seen: &[u64; N], now: u64, puzzle: Puzzle) {
    static LAST: Mutex<(u32, Option<Puzzle>, u64)> = Mutex::new((0, None, 0));
    let read: u32 = (0..N)
        .filter(|&i| seen[i] != 0 && now.saturating_sub(seen[i]) <= RECENT_US)
        .fold(0, |m, i| m | 1 << i);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // Whether its sticks were read lately is not logged (it changes with every push).
    let shape = Puzzle { stale: false, ..puzzle };
    if last.1 != Some(shape) {
        last.1 = Some(shape);
        if puzzle.any() {
            tracing::info!(
                mouse_right_stick = puzzle.mouse_right(),
                mouse_left_stick = puzzle.mouse_left(),
                triggers_part_way = puzzle.triggers,
                script_triggers_part_way = puzzle.script_triggers,
                "puzzle: on (the mouse places the stick it reads; held mouse buttons press the triggers part-way)"
            );
        } else {
            tracing::info!("puzzle: off");
        }
    }
    // The inputs read, when that changes (at most every 2 s, so a flicker does not fill the log).
    if read != last.0 && now.saturating_sub(last.2) >= 2_000_000 {
        last.0 = read;
        last.2 = now;
        let names: Vec<&str> = (0..N).filter(|&i| read & 1 << i != 0).map(|i| WATCHED[i].1).collect();
        tracing::info!(inputs = names.join(", "), "puzzle: inputs read");
    }
}

/// The triggers' levels and when they were last stepped (µs, 0: not since a reset).
static LEVELS: Mutex<(f32, f32, u64)> = Mutex::new((0.0, 0.0, 0));

/// The triggers part-way: held, a trigger goes down over `puzzle_trigger_ms`;
/// let go, it comes back as slowly.
pub fn trigger_ramp(left_held: bool, right_held: bool) -> (f32, f32) {
    let now = clock();
    let mut l = LEVELS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dt = if l.2 == 0 { 0.0 } else { (now.saturating_sub(l.2) as f32 / 1e6).min(0.1) };
    l.2 = now;
    let per_second = 1000.0 / TRIGGER_MS.load(Ordering::Relaxed).max(1) as f32;
    l.0 = step(l.0, left_held, dt * per_second);
    l.1 = step(l.1, right_held, dt * per_second);
    (l.0, l.1)
}

/// Lets both triggers go (no puzzle reads them now).
pub fn reset_triggers() {
    *LEVELS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = (0.0, 0.0, 0);
}

/// One trigger's next level: towards 1 while held, towards 0 while not.
pub fn step(level: f32, held: bool, amount: f32) -> f32 {
    if held { (level + amount).min(1.0) } else { (level - amount).max(0.0) }
}

/// Sets how long a held trigger takes to go all the way (`puzzle_trigger_ms`).
pub fn set_trigger_ms(ms: u32) {
    TRIGGER_MS.store(ms.clamp(100, 5000), Ordering::Relaxed);
}

/// Places the hook when the image is build 1.0.2.1 and the help is on (it
/// checks its bytes and changes nothing otherwise).
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(base: usize) {
    if !on() {
        tracing::info!("puzzle: help off (LARP_PUZZLE=0)");
        return;
    }
    // SAFETY: the caller's promise; `hook_entry` checks the prologue.
    match unsafe { callhook::hook_entry(base + VALUE_READ_ENTRY, &VALUE_READ_PROLOGUE, value_read) } {
        Ok(()) => {
            BASE.store(base, Ordering::Release);
            tracing::info!("puzzle: the title's action reads watched (lock-pick sticks, puzzle triggers)");
        }
        Err(e) => tracing::warn!(error = %e, "puzzle: action reads not watched (another build?)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen_with(ids: &[usize], at: u64) -> [u64; N] {
        std::array::from_fn(|i| if ids.contains(&WATCHED[i].0) { at } else { 0 })
    }

    /// Read on and off since a second before `at`.
    fn of(ids: &[usize], at: u64, now: u64) -> Puzzle {
        puzzle_of(&seen_with(ids, at), &seen_with(ids, at - 1_000_000), &[0; 3], now)
    }

    #[test]
    fn a_puzzle_is_on_while_its_actions_are_read() {
        let now = 10_000_000;
        assert_eq!(puzzle_of(&[0; N], &[0; N], &[0; 3], now), Puzzle::default());
        let two = of(&[0x15f, 0x161], now - 1000, now);
        assert!(two.left_stick && two.right_stick && !two.triggers);
        assert!(two.mouse_right() && !two.mouse_left(), "two sticks: WASD left, the mouse right");
        let left = of(&[0x160], now, now);
        assert!(left.mouse_left() && !left.mouse_right());
        let trig = of(&[0x2e0], now, now);
        assert!(trig.triggers && !trig.mouse_right());
    }

    /// 9 December, a safe's screwdriver: I/J/K/L (the right stick) opened it,
    /// the mouse on both sticks walked the player out of it.
    #[test]
    fn a_single_stick_puzzle_gets_the_mouse_on_the_right_stick_only() {
        let now = 10_000_000;
        let single = of(&[0x348, 0x349], now, now);
        assert!(single.mouse_right() && !single.mouse_left());
        // A hot-wire reads all three: the mouse on the right, the move keys on the left.
        let all = of(&[0x15f, 0x161, 0x348], now, now);
        assert!(all.mouse_right() && !all.mouse_left());
    }

    #[test]
    fn script_axes_are_only_watched_and_old_reads_do_not_count() {
        let now = 10_000_000;
        assert_eq!(of(&[0x2b9, 0x2bb], now, now), Puzzle::default());
        assert_eq!(of(&[0x161], now - LINGER_US - 1, now), Puzzle::default());
        assert_eq!(of(&[0x2e0], now - RECENT_US - 1, now), Puzzle::default());
    }

    #[test]
    fn script_triggers_are_part_way_triggers_of_their_own() {
        let now = 10_000_000;
        let gym = of(&[0x2c3, 0x2c4], now, now);
        assert!(gym.script_triggers && !gym.triggers && !gym.mouse_right() && gym.any());
    }

    /// A centred stick is not read: the puzzle stays on a while after its last read.
    #[test]
    fn a_stick_puzzle_lingers_after_its_last_read_and_is_then_stale() {
        let now = 10_000_000;
        let fresh = of(&[0x348], now - 1_000, now);
        assert!(fresh.single_stick && !fresh.stale);
        let centred = of(&[0x348], now - RECENT_US - 1, now);
        assert!(centred.single_stick && centred.stale);
    }

    #[test]
    fn a_stick_prompt_puts_the_mouse_on_its_stick_before_any_read() {
        let now = 10_000_000;
        let p = puzzle_of(&[0; N], &[0; N], &[0, 0, now - 1_000], now);
        assert!(p.single_stick && p.mouse_right() && !p.mouse_left() && p.stale);
        let old = puzzle_of(&[0; N], &[0; N], &[0, 0, now - PROMPT_US - 1], now);
        assert_eq!(old, Puzzle::default());
        let fishing = puzzle_of(&[0; N], &[0; N], &[0, now, 0], now);
        assert!(fishing.right_stick && fishing.mouse_right());
    }

    #[test]
    fn prompts_name_their_sticks_by_group_name_hash_or_list() {
        assert_eq!(prompt_slots(b"INPUTGROUP_LOCKPICK_SINGLE_STICK_ALL"), vec![2]);
        assert_eq!(prompt_slots(b"~INPUTGROUP_LOCKPICK_LSTICK_ALL~"), vec![0]);
        // The title's hash of INPUT_LOCKPICK_SINGLE_STICK_LR (its action table).
        assert_eq!(prompt_slots(b"INPUTHC_0x8ca2e22a|PromptStyle=1"), vec![2]);
        assert_eq!(
            prompt_slots(b"INPUT_MINIGAME_FISHING_RIGHT_AXIS_X,INPUT_MINIGAME_FISHING_RIGHT_AXIS_Y|PromptId=CTX_REEL,Gutter"),
            vec![1, 1]
        );
        assert!(prompt_slots(b"INPUT_SCRIPT_RT").is_empty());
        assert!(prompt_slots(b"INPUTHC_0x9b995ae2|PromptStyle=1").is_empty());
    }

    /// The title now and then reads every action once (8 December, 13:14 UTC:
    /// all of them in one go, 0.3 s of "puzzle" each time); that is no puzzle.
    #[test]
    fn a_single_read_of_every_action_is_no_puzzle() {
        let now = 10_000_000;
        let all: Vec<usize> = WATCHED.iter().map(|w| w.0).collect();
        let once = seen_with(&all, now - 5_000);
        assert_eq!(puzzle_of(&once, &once, &[0; 3], now), Puzzle::default());
        // Read on and off for long enough: a puzzle.
        let run = seen_with(&all, now - 5_000 - MIN_RUN_US);
        assert!(puzzle_of(&once, &run, &[0; 3], now).any());
    }

    #[test]
    fn a_held_trigger_goes_down_part_way_and_comes_back() {
        let mut level = 0.0;
        for _ in 0..5 {
            level = step(level, true, 0.1);
        }
        assert!((level - 0.5).abs() < 1e-5, "{level}");
        level = step(level, false, 0.2);
        assert!((level - 0.3).abs() < 1e-5, "{level}");
        assert_eq!(step(0.95, true, 0.1), 1.0);
        assert_eq!(step(0.05, false, 0.1), 0.0);
    }

    #[test]
    fn an_action_resolves_through_the_controls_binding() {
        // A control laid out like the title's: actions at +0x308, scheme at
        // +0x2a45, bindings from +0x2a50.
        let mut pad = vec![0u8; 0x2a50 + 4 * ACTIONS + 16];
        let actions: usize = 0x1_0000_0000;
        pad[PAD_ACTIONS..PAD_ACTIONS + 8].copy_from_slice(&actions.to_le_bytes());
        pad[PAD_SCHEME] = 2;
        let id = 0x161;
        let b = PAD_BINDINGS + 4 * id;
        pad[b..b + 2].copy_from_slice(&7u16.to_le_bytes());
        pad[b + 2] = 2;
        let at = pad.as_ptr() as usize;
        // SAFETY: the buffer is laid out as the function reads it.
        unsafe {
            assert_eq!(action_state(at, id), Some(actions + 7 * ACTION_SIZE + ACTION_STATE));
            assert_eq!(action_state(at, 0x162), None, "not bound");
            pad[b + 2] = 1;
            assert_eq!(action_state(pad.as_ptr() as usize, id), None, "bound in another scheme");
        }
    }
}
