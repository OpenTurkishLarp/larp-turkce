//! Prompts that name the keys of where they are shown (build 1.0.2.1; RVAs
//! from the preferred base `0x140000000`), with key-cap prompts and mouse &
//! keyboard on.
//!
//! The key caps (`larp_game::prompts`) are drawn once into the title's one
//! icon movie, one icon per pad button: a prompt for A reads `Shift` in a
//! menu too, where Enter presses A. The mouse & keyboard layer reads keys
//! by where the player is (`gameinput::mouse`: a menu, the driver's seat,
//! the pilot's seat), so the prompts follow the same: the icon drawn with
//! that context's keys (`larp_game::prompts::ContextIcon`, an icon number of
//! its own past the title's) is shown instead. With `LARP_PROMPTS=auto` and
//! `LARP_CONTROLS=auto` it shows the button's PlayStation or Xbox picture
//! while the pad is the device used last.
//!
//! The title builds a prompt's icons in two steps, one caller each:
//! `0x141be3da0` (`param_2` points at the input's name, as the title's texts
//! write it: `INPUT_FRONTEND_ACCEPT`, `~INPUT_JUMP~`, ...) resolves the name
//! to up to six icon numbers in a list on its stack, then calls `0x142a52d80`
//! (at `0x141be3fc7`, the list in `rdx`), which makes each icon
//! `platform_xbsx.input_icons.Main_Button_<n>`. The first is hooked at its
//! entry to read the name; the call is redirected to hand `0x142a52d80` a
//! copy of the list with each icon replaced by the one to show. The title's
//! own list stays as it was (it keeps it to tell when a prompt changes).
//!
//! Context: the phone's inputs (`CELLPHONE_`) the phone's keys; menu inputs
//! (`FRONTEND_`, `GAME_MENU_`, `MAP_MENU_`, `SHOP_`) the menus' while a menu
//! is up, else the phone's (Enter / Backspace / arrows); any other input
//! the keys of where the player is now. Which keys those are is not kept
//! by hand: `gameinput::mouse` presses every key through the very code that
//! reads the keys, as they are read now (the seat, a menu, the cinematic
//! camera, the item wheel's key held, ...), and names the context whose keys
//! press each button there (`gameinput::mouse::prompt_context`).

use std::cell::{Cell, UnsafeCell};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use larp_game::prompts::{self, Context};
use larp_loader::callhook::{self, Regs};

use crate::modules::gameinput::mouse::{self, Mode, Prefer, Reading};

const PREFERRED: usize = 0x1_4000_0000;
/// Resolves an input's name to the icons of its prompt.
const RESOLVE_ENTRY: usize = 0x01be_3da0;
/// `push r15; push r14; push r13; push r12`.
const RESOLVE_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
/// Its one call of the function that makes the icons.
const ICONS_CALL: usize = 0x01be_3fc7;
const ICONS_MAKE: usize = 0x02a5_2d80;
/// The icon list: up to six icon numbers (u32), the count at `+0x18`; the
/// maker reads it to `+0x2f`.
const LIST_COUNT: usize = 0x18;
const LIST_BYTES: usize = 0x40;
const MOST_ICONS: usize = 6;
/// The longest input name read.
const LONGEST_NAME: usize = 128;
/// The text database's lookup of a label by hash in each bank (`r8d` the
/// hash): the function whose one call of `fwTextDatabase::FindInBank`
/// (`+0x3758453`) the Turkish text patch redirects; its entry is not that call.
const TEXT_LOOKUP_ENTRY: usize = 0x0375_8400;
/// `push r15; push r14; push r12; push rsi`.
const TEXT_LOOKUP_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57];

/// The labels only one page of the settings' control preview shows (the
/// title's layout data: `SETTINGS_CONTROLS_<action>`, joaat), and the
/// seat whose keys that page shows: the preview's icons are asked for by icon
/// number (`~INPUT_35~`), with nothing of the page they are on.
const PREVIEW_LABELS: [(u32, Mode); 45] = [
    // On foot, aiming, melee, swimming: play's keys.
    (0x9b1d_0643, Mode::Foot), // DUCK
    (0xdca4_4d5e, Mode::Foot), // ENTER_INTERACT
    (0x00e1_187d, Mode::Foot), // REST
    (0xf2d6_3575, Mode::Foot), // ACCURATE_AIM
    (0x98f1_19ea, Mode::Foot), // DUCK_AIM
    (0xc0d4_b98c, Mode::Foot), // QUICK_SWAP
    (0xbdb7_5297, Mode::Foot), // QUICK_THROW
    (0x7d3a_c448, Mode::Foot), // SCOPE_ZOOM_IN
    (0xe71e_276c, Mode::Foot), // SCOPE_ZOOM_OUT
    (0x5beb_fdf9, Mode::Foot), // SWITCH_SHOULDER
    (0x71d2_3a88, Mode::Foot), // MELEE_ATTACK
    (0xeebf_fdac, Mode::Foot), // MELEE_DODGE
    (0x7838_2728, Mode::Foot), // MELEE_GRAPPLE
    (0x89f5_5aeb, Mode::Foot), // MELEE_LOCK_ON
    (0xf0bd_4512, Mode::Foot), // SWIM_DIVE
    (0xb36e_f677, Mode::Foot), // SWIM_SPEED
    (0xe807_cb9b, Mode::Foot), // SWIM_STRAFE
    (0x02ca_ca68, Mode::Foot), // SWIM_SURFACE
    (0x73a0_f646, Mode::Parachute), // PARACHUTE_DETACH
    (0x7ae1_be30, Mode::Parachute), // PARACHUTE_LEFT
    (0x3e9a_1e2d, Mode::Parachute), // PARACHUTE_OPEN
    (0x03ef_0fb4, Mode::Parachute), // PARACHUTE_RIGHT
    (0xe52c_1832, Mode::Parachute), // PARACHUTE_TURN
    // Cars, boats, motorbikes.
    (0x3f2a_bfa4, Mode::Driver), // VEHICLE_ACCELERATE
    (0xc73c_3352, Mode::Driver), // VEHICLE_BRAKE
    (0x7b68_3684, Mode::Driver), // VEHICLE_DUCK
    (0x890c_db85, Mode::Driver), // VEHICLE_HANDBRAKE
    (0x8dff_7c9e, Mode::Driver), // VEHICLE_HEADLIGHTS
    (0x6ef0_68b2, Mode::Driver), // VEHICLE_HORN
    (0x4cf1_4125, Mode::Driver), // VEHICLE_INDICATE_LEFT
    (0xb874_a0bf, Mode::Driver), // VEHICLE_INDICATE_RIGHT
    (0x5ec3_b095, Mode::Driver), // VEHICLE_TURN
    // Bicycles.
    (0x3b24_ea6c, Mode::Cyclist), // CYCLE_BRAKE_BELL
    (0xdd98_de80, Mode::Cyclist), // CYCLE_BRAKE_FRONT
    (0x20e7_110d, Mode::Cyclist), // CYCLE_BRAKE_REAR
    (0x2d3e_e7db, Mode::Cyclist), // CYCLE_BUNNYHOP
    (0xf07f_d0d7, Mode::Cyclist), // CYCLE_DISMOUNT
    (0x9515_0fad, Mode::Cyclist), // CYCLE_PEDAL_SPRINT
    (0x6bc3_d628, Mode::Cyclist), // CYCLE_TURN
    // Aircraft.
    (0xb599_9298, Mode::Pilot), // AIRCRAFT_PITCH_ROLL
    (0x12ff_9821, Mode::Pilot), // AIRCRAFT_THROTTLE_DOWN
    (0xa853_3145, Mode::Pilot), // AIRCRAFT_THROTTLE_UP
    (0x651d_cf3e, Mode::Pilot), // AIRCRAFT_UNDERCARRIAGE
    (0x9d82_f526, Mode::Pilot), // AIRCRAFT_YAW_LEFT
    (0x762e_2279, Mode::Pilot), // AIRCRAFT_YAW_RIGHT
];

/// The per-frame update of a prompt's icon element: with bit 9 of its flags
/// (`+0x14c`) set it builds the element's icons again from the input name at
/// `+0x160` (calling [`RESOLVE_ENTRY`]). The title sets that bit only when
/// the element's input name changes; a row of the control preview whose
/// name stays (`~INPUT_36~` on two pages) keeps the icon it was built with.
const ICON_UPDATE_ENTRY: usize = 0x058c_9570;
/// `push r15; push r14; push rsi; push rdi; push rbp; push rbx`.
const ICON_UPDATE_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
const ELEMENT_FLAGS: usize = 0x14c;
const ELEMENT_REBUILD: u32 = 1 << 9;
const ELEMENT_NAME: usize = 0x160;
/// The most icon elements remembered (the oldest are dropped).
const MOST_ELEMENTS: usize = 4096;

/// The context each icon element was last built in.
static BUILT: Mutex<Vec<(usize, Context)>> = Mutex::new(Vec::new());

/// The icon update and the name hooks are in (else a menu screen's prompts are not seen).
static ICON_UPDATES: AtomicBool = AtomicBool::new(false);
/// When a menu screen's own prompt ([`MENU_SCREEN_INPUTS`]) was last drawn
/// (µs since [`clock`]'s start, 0: never), and its input (for the log).
static MENU_PROMPT_US: AtomicU64 = AtomicU64::new(0);
static MENU_PROMPT_INPUT: AtomicU32 = AtomicU32::new(0);
/// When a world lock-on prompt ([`LOCKON_INPUTS`]) was last drawn, and its input.
static LOCKON_PROMPT_US: AtomicU64 = AtomicU64::new(0);
static LOCKON_PROMPT_INPUT: AtomicU32 = AtomicU32::new(0);
/// When `shop_menu` was last seen hidden with no pause menu over it.
static SHOP_HIDDEN_US: AtomicU64 = AtomicU64::new(0);
/// The menu screen's prompts drawn together lately: when the run began, and
/// which of [`MENU_SCREEN_INPUTS`] (bit `number - 376`).
static BURST: Mutex<(u64, u128)> = Mutex::new((0, 0));
/// When a held item's screen opened (a run of [`HELD_OPENING_INPUTS`] menu prompts),
/// when it was left (its back key let go, a menu of the HUD), and when a
/// prompt of the player's (not a hint) was last drawn.
static HELD_OPEN_US: AtomicU64 = AtomicU64::new(0);
static HELD_LEFT_US: AtomicU64 = AtomicU64::new(0);
static PLAYER_PROMPT_US: AtomicU64 = AtomicU64::new(0);
/// Prompts drawn this close together belong to one screen's opening.
const BURST_US: u64 = 150_000;
/// A screen of menu prompts opens with this many of them at once (a book held
/// up: open, show text, turn, put back); a hint has one.
const HELD_OPENING_INPUTS: u32 = 3;
/// A held item put away draws its prompts once more as it goes (0.64 s after
/// Backspace was let go, a book, 8 December): no opening for this long after.
const HELD_REOPEN_US: u64 = 1_500_000;

fn clock() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64 + 1
}

/// Stamps a prompt being drawn: a menu screen's own, or a world lock-on one.
fn prompt_drawn(name: &[u8]) {
    // A stick puzzle's own prompt puts the mouse on its stick (`crate::puzzle`).
    crate::puzzle::prompt_drawn(name);
    let Some(number) = name_hash(name).and_then(input_number) else {
        return;
    };
    let now = clock();
    if MENU_SCREEN_INPUTS.contains(&number) {
        MENU_PROMPT_US.store(now, Ordering::Relaxed);
        MENU_PROMPT_INPUT.store(u32::from(number), Ordering::Relaxed);
        let mut burst = BURST.lock().unwrap_or_else(|e| e.into_inner());
        *burst = burst_step(*burst, now, number);
        if burst.1.count_ones() >= HELD_OPENING_INPUTS {
            HELD_OPEN_US.store(now, Ordering::Relaxed);
        }
    } else if LOCKON_INPUTS.contains(&number) {
        LOCKON_PROMPT_US.store(now, Ordering::Relaxed);
        LOCKON_PROMPT_INPUT.store(u32::from(number), Ordering::Relaxed);
        PLAYER_PROMPT_US.store(now, Ordering::Relaxed);
    } else if kind_of_input(number) == Kind::Other && !is_hint(name) {
        PLAYER_PROMPT_US.store(now, Ordering::Relaxed);
    }
}

/// The run of menu prompts `burst` (begun at, inputs drawn) after `number`
/// is drawn at `now`: a new run once [`BURST_US`] has passed.
pub(crate) fn burst_step(burst: (u64, u128), now: u64, number: u16) -> (u64, u128) {
    let (start, inputs) = if burst.0 == 0 || now.saturating_sub(burst.0) > BURST_US { (now, 0) } else { burst };
    let bit = u32::from(number.saturating_sub(*MENU_SCREEN_INPUTS.start()));
    (start, if bit < 128 { inputs | 1u128 << bit } else { inputs })
}

/// A hint's prompt (`|Hint` among its options): drawn over play and over
/// menus alike, it tells neither.
fn is_hint(name: &[u8]) -> bool {
    name.windows(4).any(|w| w == b"Hint")
}

/// Whether a held item's screen is up: its menu prompts drawn together at
/// `open` (0: never), left at `left` (0: never; none opens again for
/// [`HELD_REOPEN_US`] after), a prompt of the player's drawn at `player`.
pub(crate) fn held_screen_of(open: u64, left: u64, player: u64) -> bool {
    let after_left = if left == 0 { 0 } else { left.saturating_add(HELD_REOPEN_US) };
    open != 0 && open > after_left && open > player
}

/// Whether the title shows a screen of menu prompts with no menu of the HUD
/// behind it: an item held up to read or look at (a book, a photo; 8
/// December). Its prompts ("Open" E, "Show text" Tab, "Turn" Space, "Put
/// back" Backspace; then "Previous / next page" Q / E) are the menu's
/// (`GAME_MENU_*`) and drawn with the menu's keys, but no HUD component shows
/// and the gameplay camera stays live, so only their drawing tells it: it
/// opens with [`HELD_OPENING_INPUTS`] of them at once. It is left when its
/// back key is let go ([`held_screen_left`]), when a prompt of the player's
/// is drawn, or while a menu of the HUD (`menu_hud`: a pause menu, the map, a
/// shop) is up, which have their own keys. Called each pad poll; `None` when
/// the prompts are not hooked.
pub fn held_screen(menu_hud: bool) -> Option<bool> {
    if !ICON_UPDATES.load(Ordering::Acquire) {
        return None;
    }
    if menu_hud {
        HELD_LEFT_US.store(clock(), Ordering::Relaxed);
    }
    let held = held_screen_of(
        HELD_OPEN_US.load(Ordering::Relaxed),
        HELD_LEFT_US.load(Ordering::Relaxed),
        PLAYER_PROMPT_US.load(Ordering::Relaxed),
    );
    static WAS: AtomicBool = AtomicBool::new(false);
    if WAS.swap(held, Ordering::Relaxed) != held {
        tracing::info!(
            held,
            menu_prompt = MENU_PROMPT_INPUT.load(Ordering::Relaxed),
            "prompts: a held item's screen of menu prompts (its keys the menu's) or not"
        );
    }
    Some(held)
}

/// The back key (B) was let go in a menu, or the player walks: a held item's
/// screen is put away.
pub fn held_screen_left() {
    HELD_LEFT_US.store(clock(), Ordering::Relaxed);
}

/// Whether the `shop_menu` shown is a menu screen: a menu screen's prompt
/// drawn last at `menu` (0: never), a world lock-on prompt at `lockon`,
/// `shop_menu` last hidden (outside a pause menu) at `hidden`. The screen's
/// prompts are drawn as it opens (0.03 to 0.15 s after `shop_menu` shows, a
/// gun shop's categories and a wardrobe, 8 December) and as its keys are
/// pressed, not each frame; so it stays a menu from then until `shop_menu`
/// goes or a lock-on prompt is drawn after them.
pub(crate) fn shop_screen_of(menu: u64, lockon: u64, hidden: u64) -> bool {
    menu != 0 && menu > hidden && menu > lockon
}

/// Whether the title's `shop_menu`, shown now (`shop_shown`), is a menu
/// screen (a gun shop's categories, a wardrobe, a clothes shop), as against
/// a gun shop's walls, where `shop_menu` comes and goes with a world prompt
/// ("E: assault rifles") and the keys are the player's; `paused`: a pause
/// menu is up (over a shop, which hides `shop_menu` and keeps the screen).
/// Called each pad poll. `None` when the prompts are not hooked. The title
/// reads a menu's inputs only while they are pressed (`crate::puzzle`) and
/// draws its prompts only when they change, so neither tells the screen
/// frame by frame; this holds what its opening told.
pub fn shop_screen(shop_shown: bool, paused: bool) -> Option<bool> {
    if !ICON_UPDATES.load(Ordering::Acquire) {
        return None;
    }
    if !shop_shown && !paused {
        SHOP_HIDDEN_US.store(clock(), Ordering::Relaxed);
    }
    let menu = MENU_PROMPT_US.load(Ordering::Relaxed);
    let lockon = LOCKON_PROMPT_US.load(Ordering::Relaxed);
    let screen = shop_shown && shop_screen_of(menu, lockon, SHOP_HIDDEN_US.load(Ordering::Relaxed));
    static WAS: AtomicBool = AtomicBool::new(false);
    if WAS.swap(screen, Ordering::Relaxed) != screen {
        tracing::info!(
            screen,
            menu_prompt = MENU_PROMPT_INPUT.load(Ordering::Relaxed),
            lockon_prompt = LOCKON_PROMPT_INPUT.load(Ordering::Relaxed),
            "prompts: shop_menu is a menu screen (its keys the menu's) or not (the player's)"
        );
    }
    Some(screen)
}

/// The context the icons of input `name` are shown in now: the keys that
/// press each button as the keys are read now (`mouse::reading_now`).
fn context_of(name: &[u8]) -> Context {
    let (reading, prefer) = reading_of(name);
    mouse::prompt_context(reading, prefer)
}

/// How the keys of input `name`'s prompt are read now, and which it names first.
fn reading_of(name: &[u8]) -> (Reading, Prefer) {
    let now = mouse::reading_now();
    if now.mode == Mode::Menu && is_icon_number(name) {
        // The control preview: the keys of the seat its page shows.
        let mode = Mode::from_u8(PREVIEW.load(std::sync::atomic::Ordering::Relaxed));
        (Reading::seated(mode), Prefer::Seat)
    } else {
        let kind = name_hash(name).and_then(input_number).map_or(Kind::Other, kind_of_input);
        classify(kind, now)
    }
}

unsafe extern "C" fn icon_updated(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let element = unsafe { (*regs).rcx } as usize;
    if !ptr_ok(element as u64) {
        return;
    }
    // SAFETY: the element the title updates now; its name pointer is checked.
    let text = unsafe { ((element + ELEMENT_NAME) as *const u64).read_unaligned() };
    let mut buffer = [0u8; LONGEST_NAME];
    // SAFETY: as `read_name` asks: the title reads this name when it builds the icons.
    let Some(len) = (unsafe { read_name(text, &mut buffer) }) else {
        return;
    };
    prompt_drawn(&buffer[..len]);
    let want = context_of(&buffer[..len]);
    let flags = (element + ELEMENT_FLAGS) as *mut u32;
    // SAFETY: the element's flags, which this very update reads next.
    let rebuilding = unsafe { flags.read_unaligned() } & ELEMENT_REBUILD != 0;
    let mut built = BUILT.lock().unwrap_or_else(|e| e.into_inner());
    match built.iter_mut().find(|(at, _)| *at == element) {
        Some((_, was)) if *was == want => {}
        Some((_, was)) => {
            *was = want;
            if !rebuilding {
                // SAFETY: as above: the title's own "build again" bit.
                unsafe { flags.write_unaligned(flags.read_unaligned() | ELEMENT_REBUILD) };
                if trace() {
                    tracing::info!(element = format_args!("{element:#x}"), ?want, "prompts trace: rebuild for the context");
                }
            }
        }
        None => {
            if built.len() >= MOST_ELEMENTS {
                built.remove(0);
            }
            built.push((element, want));
        }
    }
}

/// The seat of the preview page whose label was looked up last.
static PREVIEW: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(Mode::Foot as u8);

unsafe extern "C" fn text_looked_up(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let hash = unsafe { (*regs).r8 } as u32;
    // Activities' help texts for the puzzle help (trigger pressure, right stick).
    crate::puzzle::text_looked_up(hash);
    if let Some(&(_, mode)) = PREVIEW_LABELS.iter().find(|&&(label, _)| label == hash) {
        let before = PREVIEW.swap(mode as u8, std::sync::atomic::Ordering::Relaxed);
        if trace() {
            tracing::info!(label = format_args!("{hash:#010x}"), ?mode, changed = before != mode as u8, "prompts trace: preview label");
        }
    }
}

/// Whether `name` asks for an icon by its number (`~INPUT_35~`): the
/// settings' control preview does.
pub(crate) fn is_icon_number(name: &[u8]) -> bool {
    let name = name.strip_prefix(b"~").unwrap_or(name);
    name.strip_prefix(b"INPUT_").is_some_and(|rest| rest.first().is_some_and(u8::is_ascii_digit))
}

/// `LARP_PROMPTS_TRACE=1`: every icon request and preview page change is
/// logged (for checking the hooks against the title; off in play).
pub(crate) fn trace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_PROMPTS_TRACE").is_ok_and(|v| v.trim() == "1"))
}

thread_local! {
    /// The input the title resolves on this thread now (for the trace).
    static ASKED_NAME: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// The context of the input the title resolves on this thread now.
    static ASKED: Cell<Context> = const { Cell::new(Context::PLAY) };
    /// The copy of the icon list handed to the maker on this thread.
    static COPY: UnsafeCell<[u8; LIST_BYTES]> = const { UnsafeCell::new([0; LIST_BYTES]) };
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0
}

/// The title's input table: each input's joaat name hash, in input order
/// (`.rdata`; input 48 is `INPUT_SPRINT`, 396 `INPUT_FRONTEND_ACCEPT`).
const INPUT_TABLE: usize = 0x0619_1240;
const INPUTS_READ: usize = 1024;

/// Input numbers of the phone's inputs (363 to 375, `INPUT_CELLPHONE_CANCEL`
/// the last).
const PHONE_INPUTS: std::ops::RangeInclusive<u16> = 363..=375;
/// Input numbers of menu inputs, as the title's input table names them:
/// `INPUT_SHOP_MENU_*` (376 to 379), `INPUT_FRONTEND_*` and
/// `INPUT_GAME_MENU_*` (380 to 459, `INPUT_QUIT` 460), `INPUT_MAP_MENU_*`
/// (517 to 525), `INPUT_SHOP_*` (605 to 610). Not their neighbours, which
/// are the player's: `INPUT_INTERACT_LOCKON` (528, a gun shop wall's "E:
/// assault rifles"), `INPUT_LOOT2/3` (600, 601), `INPUT_FEED_INTERACT` (604),
/// `INPUT_QUICK_USE_ITEM` (611).
const MENU_INPUTS: [std::ops::RangeInclusive<u16>; 3] = [376..=459, 517..=525, 605..=610];
/// A menu screen's own inputs (`INPUT_SHOP_MENU_*`, `INPUT_FRONTEND_*`,
/// `INPUT_GAME_MENU_*`): their prompts are drawn on a menu's screen (a
/// shop's tabs, its accept and back), not among a shop's world prompts
/// (`INPUT_INTERACT_LOCKON` at a wall, `INPUT_SHOP_BUY` at a counter).
const MENU_SCREEN_INPUTS: std::ops::RangeInclusive<u16> = 376..=459;
/// The world lock-on prompts (`INPUT_INTERACT_LOCKON` 528 to
/// `INPUT_INTERACT_LOCKON_STUDY_BINOCULARS` 547): a gun shop's walls and
/// counter ("E: assault rifles"), where the keys are the player's.
const LOCKON_INPUTS: std::ops::RangeInclusive<u16> = 528..=547;

/// What a prompt's input is, by its number in the input table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Phone,
    Menu,
    /// A puzzle's own input (lock-pick sticks, puzzle triggers): the keys of
    /// the player on foot, where the puzzle help (`crate::puzzle`) puts them.
    Puzzle,
    Other,
}

/// Input numbers of the puzzles' own inputs: `LOCKPICK_LEFT/RIGHT_LR/UD`,
/// `LOCKPICK_L3/R3` (351 to 356), `MINIGAME_PUZZLE_LT/RT/RB/LB` (735 to 738),
/// `LOCKPICK_SINGLE_STICK_LR/UD` (840, 841).
const PUZZLE_INPUTS: [std::ops::RangeInclusive<u16>; 3] = [351..=356, 735..=738, 840..=841];

pub(crate) fn kind_of_input(number: u16) -> Kind {
    if PHONE_INPUTS.contains(&number) {
        Kind::Phone
    } else if MENU_INPUTS.iter().any(|range| range.contains(&number)) {
        Kind::Menu
    } else if PUZZLE_INPUTS.iter().any(|range| range.contains(&number)) {
        Kind::Puzzle
    } else {
        Kind::Other
    }
}

/// The image's base, once the hooks are in.
static BASE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The input number of name hash `hash` in the title's input table.
fn input_number(hash: u32) -> Option<u16> {
    static TABLE: std::sync::OnceLock<std::collections::HashMap<u32, u16>> = std::sync::OnceLock::new();
    let base = BASE.load(std::sync::atomic::Ordering::Acquire);
    if base == 0 {
        return None;
    }
    let table = TABLE.get_or_init(|| {
        (0..INPUTS_READ)
            .map(|at| {
                // SAFETY: the table lies in the known build's `.rdata`, well inside it
                // for `INPUTS_READ` entries.
                let hash = unsafe { ((base + INPUT_TABLE + at * 4) as *const u32).read_unaligned() };
                (hash, at as u16)
            })
            .rev() // the first of a hash that is there twice wins
            .collect()
    });
    table.get(&hash).copied()
}

/// joaat, as the title hashes input names.
fn joaat(text: &[u8]) -> u32 {
    let mut hash: u32 = 0;
    for &byte in text {
        hash = hash.wrapping_add(u32::from(byte.to_ascii_lowercase()));
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash.wrapping_add(hash << 15)
}

/// The name hash an input's name stands for: `INPUTHC_0x<hash>` (how the
/// title asks for most prompts), or a name (`INPUT_JUMP`, `~INPUT_JUMP~`,
/// with any `|...` options after it).
pub(crate) fn name_hash(name: &[u8]) -> Option<u32> {
    let name = name.strip_prefix(b"~").unwrap_or(name);
    let end = name.iter().position(|&b| b == b'~' || b == b'|').unwrap_or(name.len());
    let name = &name[..end];
    if let Some(hex) = name.strip_prefix(b"INPUTHC_0x").or_else(|| name.strip_prefix(b"INPUTHC_0X")) {
        return u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok();
    }
    name.starts_with(b"INPUT_").then(|| joaat(name))
}

/// The context a prompt for an input of kind `kind` is shown in, `now`
/// being where the keys are read now (`mnk_pad`). A menu input names the
/// menus' keys even before the menu counts as up: the title builds a menu's
/// prompts as it opens it (the start screen's two seconds before
/// `boot_flow` shows), and in the menu those keys act.
pub(crate) fn classify(kind: Kind, now: Reading) -> (Reading, Prefer) {
    match kind {
        // The phone's and the menus' inputs: Enter, Backspace and the arrows
        // when they press the button as the keys are read now.
        Kind::Phone | Kind::Menu => (now, Prefer::Menu),
        // A puzzle's sticks and triggers: WASD, the mouse and its buttons, even
        // when it starts at the wheel (the first icons of 8 December read D / Num4).
        Kind::Puzzle => (Reading { mode: Mode::Foot, cinematic: false, lb_vk: 0, ..now }, Prefer::Foot),
        // Any other input in a menu: the on-foot keys where they press it there too.
        Kind::Other if now.mode == Mode::Menu => (now, Prefer::Foot),
        Kind::Other => (now, Prefer::Seat),
    }
}

/// The input's name at `text` (NUL-terminated, at most [`LONGEST_NAME`]
/// bytes read), or `None`.
///
/// # Safety
/// `text` is a pointer the title passes as a name.
unsafe fn read_name(text: u64, out: &mut [u8; LONGEST_NAME]) -> Option<usize> {
    if !ptr_ok(text) {
        return None;
    }
    for at in 0..LONGEST_NAME {
        // SAFETY: the title reads this name up to its NUL (`strlen`); we stop there.
        let byte = unsafe { ((text as usize + at) as *const u8).read() };
        if byte == 0 {
            return Some(at);
        }
        out[at] = byte;
    }
    None
}

/// Each distinct name logged once with its context (the first ones).
fn log_name(name: &[u8], context: Context) {
    const MOST: usize = 256;
    static SEEN: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
    {
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if seen.len() >= MOST || seen.iter().any(|known| known == name) {
            return;
        }
        seen.push(name.to_vec());
    }
    tracing::info!(
        input = %String::from_utf8_lossy(name),
        ?context,
        "prompts: an input's icons asked for"
    );
}

unsafe extern "C" fn resolve_entered(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let regs = unsafe { &mut *regs };
    let mut buffer = [0u8; LONGEST_NAME];
    let mut context = Context::PLAY;
    if ptr_ok(regs.rdx) {
        // SAFETY: `param_2` points at the name's pointer (`*param_2` is the
        // title's `char *` for the resolver).
        let text = unsafe { (regs.rdx as *const u64).read_unaligned() };
        // SAFETY: as `read_name` asks.
        if let Some(len) = unsafe { read_name(text, &mut buffer) } {
            let name = &buffer[..len];
            prompt_drawn(name);
            context = context_of(name);
            log_name(name, context);
            if trace() {
                ASKED_NAME.with(|n| *n.borrow_mut() = String::from_utf8_lossy(name).into_owned());
            }
        }
    }
    ASKED.with(|asked| asked.set(context));
}

unsafe extern "C" fn icons_called(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let regs = unsafe { &mut *regs };
    if !ptr_ok(regs.rdx) {
        return;
    }
    let context = ASKED.with(Cell::get);
    let list = regs.rdx as *const u8;
    // SAFETY: `rdx` is the caller's icon list on its stack, `LIST_BYTES` readable
    // (the list and the locals after it).
    let count = unsafe { list.add(LIST_COUNT).cast::<i32>().read_unaligned() };
    let Ok(count) = usize::try_from(count) else {
        return;
    };
    if count == 0 || count > MOST_ICONS {
        return;
    }
    let mut changed = false;
    let copy = COPY.with(|copy| copy.get());
    let mut seen: [(u32, u32); MOST_ICONS] = [(0, 0); MOST_ICONS];
    // SAFETY: our thread's buffer, `LIST_BYTES` long; the list as above.
    unsafe {
        std::ptr::copy_nonoverlapping(list, copy.cast::<u8>(), LIST_BYTES);
        for at in 0..count {
            let slot = copy.cast::<u8>().add(at * 4).cast::<u32>();
            let icon = slot.read_unaligned();
            let shown = prompts::icon_for(context, icon);
            seen[at] = (icon, shown);
            if shown != icon {
                slot.write_unaligned(shown);
                changed = true;
            }
        }
    }
    if trace() {
        let name = ASKED_NAME.with(|n| n.borrow().clone());
        let (reading, prefer) = reading_of(name.as_bytes());
        let keys: Vec<String> = seen[..count].iter().map(|&(_, shown)| prompts::shown_keys(shown)).collect();
        tracing::info!(input = %name, ?context, ?reading, ?prefer, icons = ?&seen[..count], ?keys, "prompts trace: icons");
    }
    if changed {
        regs.rdx = copy as u64;
    }
}

/// Places the two hooks when the image is build 1.0.2.1 (each checks its
/// bytes and changes nothing otherwise).
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(base: usize) {
    BASE.store(base, std::sync::atomic::Ordering::Release);
    // SAFETY: the caller's promise; `redirect_call` checks the call's bytes.
    if let Err(e) = unsafe { callhook::redirect_call(base + ICONS_CALL, base + ICONS_MAKE, icons_called) } {
        tracing::warn!(error = %e, "prompts: icons by context not placed (another build?)");
        return;
    }
    // SAFETY: the caller's promise; `hook_entry` checks the prologue. The Turkish
    // text patch checks other bytes (its call site in this function, and the
    // first bytes of `FindInBank`), which this leaves as they are.
    if let Err(e) =
        unsafe { callhook::hook_entry(base + TEXT_LOOKUP_ENTRY, &TEXT_LOOKUP_PROLOGUE, text_looked_up) }
    {
        tracing::warn!(error = %e, "prompts: the control preview's pages not told apart");
    }
    // SAFETY: the caller's promise; `hook_entry` checks the prologue.
    match unsafe { callhook::hook_entry(base + ICON_UPDATE_ENTRY, &ICON_UPDATE_PROLOGUE, icon_updated) } {
        Ok(()) => ICON_UPDATES.store(true, Ordering::Release),
        Err(e) => tracing::warn!(error = %e, "prompts: icons shown before a context change keep their keys"),
    }
    // SAFETY: the caller's promise; `hook_entry` checks the prologue.
    match unsafe { callhook::hook_entry(base + RESOLVE_ENTRY, &RESOLVE_PROLOGUE, resolve_entered) } {
        Ok(()) => tracing::info!(
            resolve = format_args!("{:#x}", PREFERRED + RESOLVE_ENTRY),
            call = format_args!("{:#x}", PREFERRED + ICONS_CALL),
            "prompts: icons by context (menu / phone / vehicle / flight) hooks installed"
        ),
        // The call stays redirected: without names every prompt is Play, as before.
        Err(e) => tracing::warn!(error = %e, "prompts: input names not read (another build?)"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Mode, Prefer, Reading, classify, joaat, kind_of_input, name_hash};

    #[test]
    fn a_prompt_names_its_input_by_hash_or_by_name() {
        // The start screen's PLAYER prompt (7 December, the log of a run).
        assert_eq!(name_hash(b"INPUTHC_0xc7b5340a"), Some(0xc7b5_340a));
        assert_eq!(joaat(b"INPUT_FRONTEND_ACCEPT"), 0xc7b5_340a);
        assert_eq!(name_hash(b"~INPUT_FRONTEND_ACCEPT~"), Some(0xc7b5_340a));
        assert_eq!(name_hash(b"INPUT_SPRINT|hold"), Some(0x8ffc_75d6));
        assert_eq!(name_hash(b"BLIP_12"), None);
    }

    #[test]
    fn the_control_preview_asks_for_icons_by_number() {
        use super::is_icon_number;
        assert!(is_icon_number(b"~INPUT_35~"));
        assert!(is_icon_number(b"~INPUT_25|PromptStyle=1~"));
        assert!(!is_icon_number(b"INPUTHC_0xc7b5340a"));
        assert!(!is_icon_number(b"~INPUT_FRONTEND_LB~"));
        // The preview's labels are the layout data's, hashed as the title does.
        assert_eq!(joaat(b"SETTINGS_CONTROLS_VEHICLE_HEADLIGHTS"), 0x8dff_7c9e);
        assert_eq!(joaat(b"SETTINGS_CONTROLS_AIRCRAFT_YAW_LEFT"), 0x9d82_f526);
        assert_eq!(joaat(b"SETTINGS_CONTROLS_CYCLE_PEDAL_SPRINT"), 0x9515_0fad);
        assert_eq!(joaat(b"SETTINGS_CONTROLS_DUCK"), 0x9b1d_0643);
    }

    #[test]
    fn inputs_are_told_apart_by_their_number() {
        assert_eq!(kind_of_input(396), Kind::Menu); // FRONTEND_ACCEPT
        assert_eq!(kind_of_input(433), Kind::Menu); // GAME_MENU_TAB_LEFT
        assert_eq!(kind_of_input(517), Kind::Menu); // MAP_MENU_ACCEPT
        assert_eq!(kind_of_input(605), Kind::Menu); // SHOP_BUY
        assert_eq!(kind_of_input(376), Kind::Menu); // SHOP_MENU_LEFT
        assert_eq!(kind_of_input(375), Kind::Phone); // CELLPHONE_CANCEL
        assert_eq!(kind_of_input(48), Kind::Other); // SPRINT
        assert_eq!(kind_of_input(177), Kind::Other); // VEH_HORN
        assert_eq!(kind_of_input(362), Kind::Other); // MAP
        // The menu inputs' neighbours are the player's (8 December, a gun shop's walls).
        assert_eq!(kind_of_input(528), Kind::Other); // INTERACT_LOCKON
        assert_eq!(kind_of_input(600), Kind::Other); // LOOT2
        assert_eq!(kind_of_input(604), Kind::Other); // FEED_INTERACT
        assert_eq!(kind_of_input(611), Kind::Other); // QUICK_USE_ITEM
    }

    /// 8 December: a gun shop's categories and a wardrobe draw their tabs,
    /// accept and back as they open and as their keys are pressed (not each
    /// frame); a gun shop's walls draw world lock-on prompts.
    #[test]
    fn a_menu_screen_is_told_by_its_own_prompts_and_held() {
        use super::{LOCKON_INPUTS, MENU_SCREEN_INPUTS, shop_screen_of};
        for number in [376, 396, 397, 425, 426, 433, 434] {
            assert!(MENU_SCREEN_INPUTS.contains(&number), "{number}");
            assert!(!LOCKON_INPUTS.contains(&number), "{number}");
        }
        for number in [528, 533, 537, 547] {
            assert!(LOCKON_INPUTS.contains(&number), "{number}"); // INTERACT_LOCKON, _POS, _Y, ...
        }
        for number in [528, 605, 534, 375] {
            assert!(!MENU_SCREEN_INPUTS.contains(&number), "{number}"); // walls, counters, the phone
        }
        let hidden = 10_000_000;
        // The wardrobe opens: its prompts drawn 0.15 s later; held however long it stays.
        assert!(shop_screen_of(hidden + 150_000, 0, hidden));
        // A wall: shop_menu shows with no menu prompt since it last went.
        assert!(!shop_screen_of(hidden - 2_000_000, 0, hidden));
        assert!(!shop_screen_of(0, 0, hidden), "never drawn");
        // Back from the categories to a wall's lock-on prompt.
        assert!(!shop_screen_of(hidden + 150_000, hidden + 900_000, hidden));
        // A wall's prompt, then E opens the categories.
        assert!(shop_screen_of(hidden + 900_000, hidden + 150_000, hidden));
    }

    /// 8 December: a book held up draws CANCEL, OPTION, EXTRA_OPTION and
    /// TAB_RIGHT in the same millisecond; a hint draws one menu prompt.
    #[test]
    fn a_held_item_screen_opens_with_its_prompts_together() {
        use super::{BURST_US, HELD_OPENING_INPUTS, burst_step, held_screen_of, is_hint};
        let t = 50_000_000;
        let mut burst = (0, 0);
        for number in [426, 427, 428, 434] {
            burst = burst_step(burst, t, number);
        }
        assert!(burst.1.count_ones() >= HELD_OPENING_INPUTS);
        // The same prompt again is one input; prompts far apart are runs of their own.
        let mut hint = burst_step((0, 0), t, 425);
        hint = burst_step(hint, t + 1_000, 425);
        hint = burst_step(hint, t + BURST_US + 1, 426);
        assert_eq!(hint.1.count_ones(), 1);
        // Open, then left (Backspace let go) or a prompt of the player's drawn.
        assert!(held_screen_of(t, 0, 0));
        assert!(!held_screen_of(t, t + 5_000_000, 0));
        assert!(!held_screen_of(t, 0, t + 5_000_000));
        assert!(!held_screen_of(0, 0, 0));
        // A page turned: its prompts drawn again keep it up.
        assert!(held_screen_of(t + 6_000_000, 0, t + 5_000_000));
        // Put away: the prompts drawn once more as it goes (0.64 s later) do not
        // open it again; another item picked up later does.
        let left = t + 10_000_000;
        assert!(!held_screen_of(left + 640_000, left, 0));
        assert!(held_screen_of(left + 4_000_000, left, 0));
        assert!(is_hint(b"INPUTHC_0xf2bb78bb|Hint"));
        assert!(is_hint(b"INPUT_GAME_MENU_ACCEPT|Hint,PromptId=INPUT_GAME_MENU_ACCEPT"));
        assert!(!is_hint(b"INPUTHC_0xf8982f00|PromptStyle=2"));
    }

    #[test]
    fn puzzle_inputs_take_the_keys_on_foot_wherever_the_player_is() {
        for number in [351, 354, 356, 735, 736, 840, 841] {
            assert_eq!(kind_of_input(number), Kind::Puzzle, "{number}");
            for mode in [Mode::Driver, Mode::Pilot, Mode::Menu, Mode::Foot] {
                let now = Reading { mode, cinematic: mode == Mode::Driver, lb_vk: 0x09, ..Reading::default() };
                let (r, prefer) = classify(Kind::Puzzle, now);
                assert_eq!((r.mode, r.cinematic, r.lb_vk, prefer), (Mode::Foot, false, 0, Prefer::Foot));
            }
        }
        assert_eq!(kind_of_input(350), Kind::Other);
        assert_eq!(kind_of_input(357), Kind::Other);
    }

    #[test]
    fn menu_and_phone_inputs_name_the_menu_keys_as_the_keys_are_read_now() {
        for mode in [Mode::Menu, Mode::Foot, Mode::Driver] {
            let now = Reading { mode, ..Reading::default() };
            assert_eq!(classify(Kind::Menu, now), (now, Prefer::Menu));
            assert_eq!(classify(Kind::Phone, now), (now, Prefer::Menu));
        }
    }

    #[test]
    fn other_inputs_take_the_keys_as_they_are_read_now() {
        // At the wheel with the item wheel's key (Tab) held: that reading, not the wheel's.
        let wheel_tab = Reading { mode: Mode::Driver, lb_vk: 0x09, ..Reading::default() };
        assert_eq!(classify(Kind::Other, wheel_tab), (wheel_tab, Prefer::Seat));
        let flight = Reading { mode: Mode::Pilot, ..Reading::default() };
        assert_eq!(classify(Kind::Other, flight), (flight, Prefer::Seat));
        let menu = Reading { mode: Mode::Menu, ..Reading::default() };
        assert_eq!(classify(Kind::Other, menu), (menu, Prefer::Foot));
    }
}
