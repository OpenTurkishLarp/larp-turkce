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
/// The script commands' reads of a control by its hash, past the argument
/// unpacking of their natives (`ecx` the control type, `edx` the hash):
/// `GET_CONTROL_NORMAL` (`0x144bca980` -> `0x140a33560`),
/// `GET_DISABLED_CONTROL_NORMAL` (`0x144bca9e0` -> `0x144beb8a0`) and
/// `GET_CONTROL_VALUE` (`0x144bcaa40` -> `0x144beb800`). Each is called from
/// its native alone (10 December: one `call` each in the image), so a read
/// there is a script's.
const SCRIPT_READS: [usize; 3] = [0x00a3_3560, 0x04be_b8a0, 0x04be_b800];
/// `push rsi; push rdi; push rbx; sub rsp, 0x40`.
const SCRIPT_READ_PROLOGUE: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40];
/// The look inputs, by hash (`joaat`): `INPUT_LOOK_LR`, `INPUT_LOOK_UD` and
/// the one-way `INPUT_LOOK_LEFT_ONLY`, `_RIGHT_ONLY`, `_UP_ONLY`,
/// `_DOWN_ONLY`. A script that reads them steers something of its own with
/// the right stick (the pressure washer's hose, meditation, arcade games):
/// the direct mouse camera turns the title's camera and leaves the stick, and
/// so the script's value, at rest (10 December: the washer stopped turning
/// once its help text was gone).
pub const LOOK_INPUTS: [u32; 6] = [0xa987_235f, 0xd204_7988, 0x08f8_bc6d, 0xa1eb_1353, 0xc065_1d40, 0x8ed9_2e16];
/// When a script last read a look input, and when that run of reads began
/// (µs since [`clock`]'s start, 0: never).
static SCRIPT_LOOK_US: AtomicU64 = AtomicU64::new(0);
static SCRIPT_LOOK_RUN_US: AtomicU64 = AtomicU64::new(0);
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
/// A held trigger starts at once at this level and goes on down from there, so
/// a press counts the moment the button goes down (no wait while it fills).
pub const DEFAULT_TRIGGER_START: f32 = 0.5;
static TRIGGER_START_BITS: AtomicU32 = AtomicU32::new(0x3f00_0000); // 0.5

/// The title's help texts (the text database's label hashes, as
/// `promptsremap`'s text lookup hook sees them) that ask for a trigger's
/// pressure: the gym's "Hold LT and RT to lift ... and gradually release to
/// lower" (seven) and the safe drill's "Lightly hold ... and stay within the
/// indicated drill levels" (two). Only while one of them was shown do
/// `SCRIPT_LT/RT` go down part-way; every other script reading them (the
/// meditation's breathing, the failsafe, a couch, a gator's tail, a tire flip,
/// a kettlebell rhythm, the gym's press-to-toggle reps) gets a press at once.
pub const PRESSURE_TEXTS: [u32; 9] = [
    0x32b3_4ffc, // lift the bar and gradually release
    0xca92_63e3, // lift the weight and gradually release
    0x8ccb_5979, // lift yourself and gradually release
    0x5f2c_3c44, // pull the bar and gradually release
    0x428a_5bdb, // pull the handles and gradually release
    0xf224_2fec, // push the handles and gradually release
    0x9683_3a97, // lift a dumbbell and gradually release
    0x94cc_24b2, // lightly hold LT and RT, drill levels
    0x54c1_aba4, // lightly hold RT, drill levels
];

/// The title's help texts of activities that steer with the right stick (the
/// look group, or aiming without a gun): with the direct mouse camera the mouse
/// turns the camera and never moves the stick these read, so while one of them
/// is shown the mouse is the right stick (as with Alt held). The meditation's
/// "Use LOOK (and MOVE) to center your attention", the pressure washer's "aim
/// ... begin washing", the ball throw's "aim, then ... throw the ball", the
/// arcade cabinets' and console games' legends ("Aim / Shoot: LOOK"), a heist's
/// "Use LOOK to rotate the hook", "Use MOVE to move, LOOK to turn", the
/// teller's "Use LOOK to aim at the teller" and pool's "... pull the cue back".
/// Not the plain "Use LOOK to look around" tips nor the radio wheel (the
/// wheel already gives the mouse to the stick).
pub const STICK_TEXTS: [u32; 17] = [
    0x3a90_2b5b, // meditation: Use LOOK to center your attention
    0x9b1f_f81c, // meditation: Use MOVE and LOOK to center your attention
    0xcf49_6cc2, // washer: Hold AIM to aim, hold ATTACK to begin washing
    0x42db_5671, // washer: Press AIM to aim, hold ATTACK to begin washing
    0x39f8_8a6e, // ball: hold AIM to aim, hold ATTACK for power
    0x297c_e508, // ball: hold AIM to aim, press ATTACK for power
    0x5d87_3c52, // ball: press AIM to aim, hold ATTACK for power
    0x3988_406e, // ball: press AIM to aim, press ATTACK for power
    0x7af8_75ff, // arcade / console legend: LOOK Aim
    0x5ea4_7ce1, // arcade / console legend: Aim LOOK
    0x9ed6_5316, // arcade legend: Aim/Shoot LOOK
    0xa0e1_cea6, // arcade legend: LOOK Shoot
    0x4930_f2a0, // heist: Use LOOK to rotate the hook
    0xa61b_6e87, // Use MOVE to move, LOOK to turn
    0xf1c3_8816, // Use LOOK to aim at the teller
    0x866f_3aea, // pool: press ATTACK to pull the cue back
    0xbdc2_05b9, // pool: MOVE_DOWN_ONLY or hold ATTACK to pull the cue back
];
/// When a pressure text / a stick text was last looked up, or its activity
/// last went on (µs since [`clock`]'s start; 0: never).
static PRESSURE_TEXT_US: AtomicU64 = AtomicU64::new(0);
static STICK_TEXT_US: AtomicU64 = AtomicU64::new(0);
/// A pressure activity stays on this long after its text or its last trigger
/// read (the text may be shown once, at the start of a set).
pub const PRESSURE_KEEP_US: u64 = 12_000_000;
/// A right-stick activity stays on this long after its text or the last read
/// of a script's right stick / triggers.
pub const STICK_KEEP_US: u64 = 4_000_000;

/// The text lookup hook's report of each label the title looks up.
pub fn text_looked_up(label: u32) {
    let pressure = PRESSURE_TEXTS.contains(&label);
    let stick = STICK_TEXTS.contains(&label);
    if !pressure && !stick {
        return;
    }
    let now = clock();
    let slot = if pressure { &PRESSURE_TEXT_US } else { &STICK_TEXT_US };
    let keep = if pressure { PRESSURE_KEEP_US } else { STICK_KEEP_US };
    let before = slot.swap(now, Ordering::Relaxed);
    if before == 0 || now.saturating_sub(before) > keep {
        tracing::info!(
            label = format_args!("{label:#010x}"),
            kind = if pressure { "trigger pressure" } else { "right stick" },
            "puzzle: an activity's help text shown"
        );
    }
}

/// Whether a text activity is on at `now`: its text or its last activity at
/// `at` (0: never), within `keep`.
pub fn text_on(at: u64, now: u64, keep: u64) -> bool {
    at != 0 && now.saturating_sub(at) <= keep
}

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
    /// `SCRIPT_LT/RT` are read: held part-way while no weapon is out, and only
    /// while a pressure activity is on ([`Puzzle::pressure`]).
    pub script_triggers: bool,
    /// A pressure activity's help text was shown ([`PRESSURE_TEXTS`]).
    pub pressure: bool,
    /// A right-stick activity's help text was shown ([`STICK_TEXTS`]), or a
    /// script reads the look input ([`Puzzle::script_look`]): the mouse is the
    /// right stick.
    pub look_stick: bool,
    /// A script reads the look input now ([`LOOK_INPUTS`]).
    pub script_look: bool,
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
        self.left_stick
            || self.right_stick
            || self.single_stick
            || self.triggers
            || self.script_triggers
            || self.look_stick
    }

    /// `SCRIPT_LT/RT` go down part-way: read now, in a pressure activity.
    pub fn script_part_way(&self) -> bool {
        self.script_triggers && self.pressure
    }
}

/// The text activities on at `now` and whether each goes on: a pressure
/// activity while its script triggers are read, a right-stick one while a
/// script's right stick or triggers are read. Returns `(pressure, look_stick,
/// pressure_goes_on, stick_goes_on)`.
pub fn text_modes(texts: [u64; 2], now: u64, script_triggers: bool, script_right_stick: bool) -> (bool, bool, bool, bool) {
    let pressure = text_on(texts[0], now, PRESSURE_KEEP_US);
    let look_stick = text_on(texts[1], now, STICK_KEEP_US);
    (pressure, look_stick, pressure && script_triggers, look_stick && (script_right_stick || script_triggers))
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

/// A script's read of a control by hash ([`SCRIPT_READS`]): a look input's
/// read is timed, as [`value_read`] times a watched action's.
unsafe extern "C" fn script_read(regs: *mut Regs) {
    // SAFETY: the saved registers.
    let hash = unsafe { (*regs).rdx } as u32;
    if !LOOK_INPUTS.contains(&hash) {
        return;
    }
    let now = clock();
    let last = SCRIPT_LOOK_US.swap(now, Ordering::Relaxed);
    if last == 0 || now.saturating_sub(last) > GAP_US {
        SCRIPT_LOOK_RUN_US.store(now, Ordering::Relaxed);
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
    let mut puzzle = puzzle_of(&seen, &run, &prompts, now);
    let recent = |i: usize| seen[i] != 0 && now.saturating_sub(seen[i]) <= RECENT_US;
    let script_right_stick = WATCHED
        .iter()
        .enumerate()
        .any(|(i, &(id, _, _))| (id == SCRIPT_RIGHT_AXIS_X || id == SCRIPT_RIGHT_AXIS_Y) && recent(i));
    let texts = [PRESSURE_TEXT_US.load(Ordering::Relaxed), STICK_TEXT_US.load(Ordering::Relaxed)];
    let (pressure, look_stick, pressure_on, stick_on) =
        text_modes(texts, now, puzzle.script_triggers, script_right_stick);
    if pressure_on {
        PRESSURE_TEXT_US.store(now, Ordering::Relaxed);
    }
    if stick_on {
        STICK_TEXT_US.store(now, Ordering::Relaxed);
    }
    puzzle.pressure = pressure;
    puzzle.script_look = in_run(
        SCRIPT_LOOK_US.load(Ordering::Relaxed),
        SCRIPT_LOOK_RUN_US.load(Ordering::Relaxed),
        now,
        RECENT_US,
    );
    puzzle.look_stick = look_stick || puzzle.script_look;
    log_changes(&seen, now, puzzle);
    puzzle
}

/// `SCRIPT_RIGHT_AXIS_X/Y` in the title's action table.
const SCRIPT_RIGHT_AXIS_X: usize = 0x2bb;
const SCRIPT_RIGHT_AXIS_Y: usize = 0x2bc;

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
                script_triggers_part_way = puzzle.script_part_way(),
                script_triggers_read = puzzle.script_triggers,
                mouse_right_stick_for_activity = puzzle.look_stick,
                script_reads_look = puzzle.script_look,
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
    let start = f32::from_bits(TRIGGER_START_BITS.load(Ordering::Relaxed));
    l.0 = step_from(l.0, left_held, dt * per_second, start);
    l.1 = step_from(l.1, right_held, dt * per_second, start);
    (l.0, l.1)
}

/// One trigger's next level with a start: a held trigger is at once at least
/// `start` (the press counts as the button goes down), then goes on towards 1;
/// let go, it comes back towards 0 as slowly as before.
pub fn step_from(level: f32, held: bool, amount: f32, start: f32) -> f32 {
    if held { step(level.max(start), true, amount) } else { step(level, false, amount) }
}

/// Sets the level a held trigger starts at (`puzzle_trigger_start`, 0 to 1).
pub fn set_trigger_start(start: f32) {
    let start = if start.is_finite() { start.clamp(0.0, 1.0) } else { DEFAULT_TRIGGER_START };
    TRIGGER_START_BITS.store(start.to_bits(), Ordering::Relaxed);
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
    let mut placed = 0;
    for entry in SCRIPT_READS {
        // SAFETY: the caller's promise; `hook_entry` checks the prologue.
        match unsafe { callhook::hook_entry(base + entry, &SCRIPT_READ_PROLOGUE, script_read) } {
            Ok(()) => placed += 1,
            Err(e) => tracing::warn!(error = %e, entry = format_args!("{:#x}", 0x1_4000_0000 + entry), "puzzle: a script control read not watched (another build?)"),
        }
    }
    if placed > 0 {
        BASE.store(base, Ordering::Release);
        tracing::info!(placed, "puzzle: scripts' reads of the look input watched (the mouse is the right stick while one reads it)");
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
    fn the_look_inputs_are_the_hashes_of_their_names() {
        let joaat = |name: &str| {
            let mut h: u32 = 0;
            for b in name.to_ascii_lowercase().bytes() {
                h = h.wrapping_add(u32::from(b));
                h = h.wrapping_add(h << 10);
                h ^= h >> 6;
            }
            h = h.wrapping_add(h << 3);
            h ^= h >> 11;
            h.wrapping_add(h << 15)
        };
        let names = [
            "INPUT_LOOK_LR",
            "INPUT_LOOK_UD",
            "INPUT_LOOK_LEFT_ONLY",
            "INPUT_LOOK_RIGHT_ONLY",
            "INPUT_LOOK_UP_ONLY",
            "INPUT_LOOK_DOWN_ONLY",
        ];
        assert_eq!(names.map(joaat), LOOK_INPUTS);
    }

    /// 10 December, the pressure washer: its script reads `INPUT_LOOK_LR/UD`
    /// every frame; one read, or reads that stopped, leave the camera be.
    #[test]
    fn a_script_reading_the_look_input_on_and_on_counts_and_a_single_read_does_not() {
        let now = 10_000_000;
        assert!(in_run(now - 20_000, now - 500_000, now, RECENT_US), "read every frame for half a second");
        assert!(!in_run(now - 20_000, now - 20_000, now, RECENT_US), "one read");
        assert!(!in_run(now - RECENT_US - 1, now - 2_000_000, now, RECENT_US), "stopped reading");
        assert!(!in_run(0, 0, now, RECENT_US));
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
    fn a_held_trigger_counts_at_once_then_fills_and_lets_go_slowly() {
        // Pressed: at once at the start level, no wait.
        let mut level = step_from(0.0, true, 0.01, 0.5);
        assert!((level - 0.51).abs() < 1e-5, "{level}");
        // Held: it goes on down towards 1.
        for _ in 0..10 {
            level = step_from(level, true, 0.1, 0.5);
        }
        assert_eq!(level, 1.0);
        // Let go: it comes back as slowly (the gym's "gradually release").
        level = step_from(level, false, 0.2, 0.5);
        assert!((level - 0.8).abs() < 1e-5, "{level}");
        // Pressed again while still part-way down: from where it is, not lower.
        assert!((step_from(0.8, true, 0.1, 0.5) - 0.9).abs() < 1e-5);
        // A start of 0 is the old ramp.
        assert!((step_from(0.0, true, 0.1, 0.0) - 0.1).abs() < 1e-5);
    }

    #[test]
    fn script_triggers_go_part_way_only_in_a_pressure_activity() {
        let read = Puzzle { script_triggers: true, ..Puzzle::default() };
        assert!(!read.script_part_way(), "meditation, failsafe, a couch: a press at once");
        let gym = Puzzle { script_triggers: true, pressure: true, ..Puzzle::default() };
        assert!(gym.script_part_way());
        let text_only = Puzzle { pressure: true, ..Puzzle::default() };
        assert!(!text_only.script_part_way(), "no trigger read: nothing to press part-way");
    }

    #[test]
    fn a_help_texts_activity_lasts_while_it_goes_on() {
        let now = 100_000_000;
        // Never shown: nothing.
        assert_eq!(text_modes([0, 0], now, true, true), (false, false, false, false));
        // A pressure text shown 5 s ago, its triggers read: on, and it goes on.
        assert_eq!(text_modes([now - 5_000_000, 0], now, true, false), (true, false, true, false));
        // ... not read now: still on for a while, not renewed.
        assert_eq!(text_modes([now - 5_000_000, 0], now, false, false), (true, false, false, false));
        // Past its keep: over.
        assert_eq!(text_modes([now - PRESSURE_KEEP_US - 1, 0], now, true, false).0, false);
        // A stick text: on, renewed by a script's right stick or triggers.
        assert_eq!(text_modes([0, now - 1_000_000], now, false, true), (false, true, false, true));
        assert_eq!(text_modes([0, now - 1_000_000], now, true, false), (false, true, false, true));
        assert_eq!(text_modes([0, now - 1_000_000], now, false, false), (false, true, false, false));
        assert_eq!(text_modes([0, now - STICK_KEEP_US - 1], now, false, true).1, false);
    }

    #[test]
    fn the_help_text_lists_are_apart_and_without_repeats() {
        let mut all: Vec<u32> = PRESSURE_TEXTS.iter().chain(STICK_TEXTS.iter()).copied().collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
        // The meditation's breathing ("Hold LT and RT to breathe in") is no pressure text.
        assert!(!PRESSURE_TEXTS.contains(&0x11d0_0a58));
    }

    #[test]
    fn a_look_stick_activity_counts_as_on() {
        assert!(Puzzle { look_stick: true, ..Puzzle::default() }.any());
        assert!(!Puzzle { pressure: true, ..Puzzle::default() }.any());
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
