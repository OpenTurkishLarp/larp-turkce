//! Keyboard key caps or PlayStation symbols in place of the title's Xbox
//! button pictures.
//!
//! The title draws a control's prompt as an icon of one UI movie, picked by
//! an icon number, and has icons for gamepad controls only. [`key_caps`]
//! redraws that movie: each icon becomes the key that the keyboard's stand-in
//! gamepad binds to the icon's control. [`playstation`] redraws the letters
//! of the buttons as a PlayStation pad's symbols. [`hook`] hands the redrawn
//! movie to the title. The movie is recognised by its structure, and nothing
//! of it is kept here. Prompts do not follow rebinding, and the title's
//! animated prompts keep their own pictures.
//!
//! Where the mouse and keyboard layer presses other keys for a pad button (a
//! menu, the phone, the driver's or pilot's seat), the key caps add an icon
//! of their own for each such button and keys ([`ContextIcon`], numbered from
//! [`FIRST_CONTEXT_ICON`]): `larp_hle`'s prompt hook sends the prompt there.
//! In the other looks such an icon shows the title's icon it stands for, so
//! that it follows a device change like the rest ([`hook`]).

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use larp_core::pad::{
    PadControl, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
    fallback_key,
};
use larp_formats::abc::{Abc, Body, Code, SPRITE_ASSET_ANCESTRY};
use larp_formats::gfx::{
    self, Change, Contour, Depth, Edge, Movie, Placement, Point, ShapeBody, Sprite,
};

#[cfg(windows)]
mod font;
#[cfg(windows)]
pub mod hook;
mod playstation;

/// What the icon movie's button pictures become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Key caps of the keys the keyboard's stand-in gamepad binds.
    KeyCaps,
    /// A PlayStation pad's symbols, in the title's own button frames.
    PlayStation,
}

impl Style {
    /// `movie` redrawn in this style, its lettering from `glyph`.
    #[cfg_attr(
        not(windows),
        expect(dead_code, reason = "only the Windows hook redraws the movie")
    )]
    pub(crate) fn redraw(
        self,
        movie: &[u8],
        glyph: &dyn Fn(char) -> Option<Glyph>,
    ) -> Result<Vec<u8>, Refusal> {
        match self {
            Self::KeyCaps => key_caps(movie, glyph),
            Self::PlayStation => playstation::playstation(movie, glyph),
        }
    }
}

/// An offset from an image's base to an 8-byte pointer.
#[derive(Debug, Clone, Copy)]
pub struct PointerOffset(pub u32);

/// An offset from an image's base to a function's first instruction.
#[derive(Debug, Clone, Copy)]
pub struct CodeOffset(pub u32);

/// Where a build keeps what the hook needs.
#[derive(Debug, Clone, Copy)]
pub struct HookOffsets {
    /// The pointer through which the UI runtime calls the function that
    /// builds a movie's address from a request.
    pub movie_address_builder: PointerOffset,
    /// The function that assigns C text to a UI runtime string.
    pub string_assign: CodeOffset,
    /// The UI runtime's `ApplicationDomain.getDefinition(name)`, through
    /// which the title's movies look up each icon's class as they show it.
    pub class_lookup: CodeOffset,
    /// Its first instructions, whole, with no relative operand.
    pub class_lookup_entry: &'static [u8],
}

/// The icon numbers and the gamepad controls each one pictures: the
/// numbers in the class names of the icon movie's sprites (Series 1.0.2.1),
/// matched to the pictures the title's own icons show.
const ICONS: &[(u32, &[PadControl])] = {
    use PadControl as C;
    const LEFT: &[PadControl] = &[
        C::LeftStickUp,
        C::LeftStickLeft,
        C::LeftStickDown,
        C::LeftStickRight,
    ];
    const RIGHT: &[PadControl] = &[
        C::RightStickUp,
        C::RightStickLeft,
        C::RightStickDown,
        C::RightStickRight,
    ];
    const PAD: &[PadControl] = &[C::Up, C::Down, C::Left, C::Right];
    &[
        (4, &[C::Up]),
        (5, &[C::Down]),
        (6, &[C::Left]),
        (7, &[C::Right]),
        (8, PAD),
        (9, PAD),
        (10, &[C::Up, C::Down]),
        (11, &[C::Left, C::Right]),
        (12, &[C::LeftStickUp]),
        (13, &[C::LeftStickDown]),
        (14, &[C::LeftStickLeft]),
        (15, &[C::LeftStickRight]),
        (16, &[C::LeftStick]),
        (17, LEFT),
        (18, &[C::LeftStickUp, C::LeftStickDown]),
        (19, &[C::LeftStickLeft, C::LeftStickRight]),
        (20, LEFT),
        (21, &[C::RightStickUp]),
        (22, &[C::RightStickDown]),
        (23, &[C::RightStickLeft]),
        (24, &[C::RightStickRight]),
        (25, &[C::RightStick]),
        (26, RIGHT),
        (27, &[C::RightStickUp, C::RightStickDown]),
        (28, &[C::RightStickLeft, C::RightStickRight]),
        (29, RIGHT),
        (30, &[C::A]),
        (31, &[C::B]),
        (32, &[C::X]),
        (33, &[C::Y]),
        (34, &[C::LeftShoulder]),
        (35, &[C::LeftTrigger]),
        (36, &[C::RightShoulder]),
        (37, &[C::RightTrigger]),
        (38, &[C::Menu]),
        (39, &[C::View]),
        (58, LEFT),
        (59, RIGHT),
    ]
};

/// A movie with fewer icons than this is not the icon movie.
const FEWEST_ICONS: usize = 20;
/// Controls whose icons the icon movie has besides.
const FACE_BUTTONS: [PadControl; 4] = [PadControl::A, PadControl::B, PadControl::X, PadControl::Y];

/// One icon cell: 64 pixels of 20 twips, the size of the title's own icon
/// pictures (Series 1.0.2.1).
const CELL_TWIPS: i32 = 1280;
/// The cap's distance from the cell's edge and its corner radius.
const CAP_MARGIN_TWIPS: i32 = 50;
const CAP_RADIUS_TWIPS: i32 = 220;
/// The label's distance from the cell's edge.
const LABEL_MARGIN_TWIPS: i32 = 250;
/// The tallest a row of a label is drawn: half the cell, so that a letter
/// and a sign of one key are drawn the same height.
const TALLEST_ROW_TWIPS: f64 = 640.0;
/// The distance between a label's two rows, in ems.
const ROW_EMS: f64 = 1.05;

const WHITE: [u8; 4] = [0xFF; 4];
const BLACK: [u8; 4] = [0, 0, 0, 0xFF];

/// A position in ems, x right; y up from the baseline in a glyph, down from
/// the first row's baseline once placed in a label.
pub(crate) type EmPoint = [f64; 2];

/// A character's outline, outer contours clockwise, and how far the pen
/// moves after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) contours: Vec<Contour<EmPoint>>,
    pub(crate) advance_ems: f64,
}

/// What a key cap shows for a virtual key; `None` for a key without one.
/// Mouse buttons (virtual keys 1, 2, 4, 5 and 6) and the modifiers are there
/// for the mouse and keyboard bindings ([`use_bound_keys`]); the stand-in
/// pad binds none of them.
fn key_label(virtual_key: u8) -> Option<&'static str> {
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const DIGITS: &str = "0123456789";
    Some(match virtual_key {
        0x01 => "LMB",
        0x02 => "RMB",
        0x04 => "MMB",
        0x05 => "M4",
        0x06 => "M5",
        VK_BACK => "\u{232B}",
        VK_TAB => "Tab",
        VK_RETURN => "\u{21B5}",
        0x10 | 0xA0 | 0xA1 => "Shift",
        0x11 | 0xA2 | 0xA3 => "Ctrl",
        0x12 | 0xA4 | 0xA5 => "Alt",
        0x14 => "Caps",
        VK_ESCAPE => "Esc",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        VK_LEFT => "\u{2190}",
        VK_UP => "\u{2191}",
        VK_RIGHT => "\u{2192}",
        VK_DOWN => "\u{2193}",
        0x2D => "Ins",
        0x2E => "Del",
        0x60..=0x69 => {
            const NUMPAD: [&str; 10] =
                ["Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9"];
            NUMPAD[usize::from(virtual_key - 0x60)]
        }
        0x6B => "Num+",
        0x6D => "Num-",
        0x70 => "F1",
        0x71 => "F2",
        0x72 => "F3",
        0x73 => "F4",
        0x74 => "F5",
        0x75 => "F6",
        0x76 => "F7",
        0x77 => "F8",
        0x78 => "F9",
        0x79 => "F10",
        0x7A => "F11",
        0x7B => "F12",
        b'0'..=b'9' => {
            let at = usize::from(virtual_key - b'0');
            DIGITS.get(at..=at)?
        }
        b'A'..=b'Z' => {
            // As the player's keyboard prints it ([`use_printed_letters`]).
            let letter = PRINTED.get().map_or(virtual_key, |p| p[usize::from(virtual_key - b'A')]);
            let at = usize::from(letter.wrapping_sub(b'A'));
            LETTERS.get(at..=at)?
        }
        _ => return None,
    })
}

/// The letter the player's keyboard prints where the US layout has each of A to Z, for
/// the letters read by their place (`larp_core::pad::LETTER_POSITIONS`): on AZERTY the
/// prompt for forward shows Z, the key pressed, not W. Unset: the US letters.
static PRINTED: OnceLock<[u8; 26]> = OnceLock::new();

/// Has the prompts name letters as `printed` gives them (`gameinput::printed_letters`).
/// Called before the hook is placed; `false` when given already.
pub fn use_printed_letters(printed: [u8; 26]) -> bool {
    PRINTED.set(printed).is_ok()
}

/// The keys F1's MOUSE AND KEYBOARD binds to each control (`bindings.ini`),
/// when it is on: the prompts show those in place of the stand-in pad's.
static BOUND_KEYS: OnceLock<Vec<(PadControl, Vec<u8>)>> = OnceLock::new();

/// Has the prompts show `keys` (each control's keys, first choice first)
/// instead of the stand-in pad's. Called before the hook is placed; `false`
/// when keys were given already. A control that none of its keys can name
/// (bound to the mouse wheel, or not at all)
/// keeps its gamepad picture.
pub fn use_bound_keys(keys: Vec<(PadControl, Vec<u8>)>) -> bool {
    BOUND_KEYS.set(keys).is_ok()
}

/// A set of keys the prompts name: the mouse and keyboard layer presses
/// other keys for a pad button in a menu, at the wheel, with the item wheel's
/// key held, in the pilot's seat ... than on foot. `larp_hle` finds each set
/// by pressing every key through the very code that reads the keys, numbers
/// them ([`use_context_keys`]) and says which one is read now: 0 is play's
/// (on foot, [`use_bound_keys`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Context(pub u16);

impl Context {
    /// On foot: the bound keys ([`use_bound_keys`]).
    pub const PLAY: Context = Context(0);
}

/// Each context's keys but play's, as [`use_bound_keys`] takes them, and
/// whether it is a seat's (`true`) or a menu's: a seat's icon of several keys
/// keeps play's keys where those press its controls too.
static CONTEXT_KEYS: OnceLock<Vec<(Context, bool, Vec<(PadControl, Vec<u8>)>)>> = OnceLock::new();

/// Has the prompts of each context name that context's keys. Called before
/// the hook is placed; `false` when keys were given already.
pub fn use_context_keys(keys: Vec<(Context, bool, Vec<(PadControl, Vec<u8>)>)>) -> bool {
    CONTEXT_KEYS.set(keys).is_ok()
}

/// What a key cap shows for virtual key `vk`; `None` for a key without one
/// (a prompt cannot name it).
pub fn key_name(vk: u8) -> Option<&'static str> {
    key_label(vk)
}

/// The first number a context icon is exported under: past the title's
/// icon numbers, which are all below it. The title makes any number's class
/// name (`platform_xbsx.input_icons.Main_Button_%d`, `0x142a52d80`).
pub const FIRST_CONTEXT_ICON: u32 = 64;

/// The most icon numbers: the title's, then the context icons.
pub(crate) const MOST_NUMBERS: u32 = 256;

/// The most context icons.
const MOST_CONTEXT_ICONS: usize = (MOST_NUMBERS - FIRST_CONTEXT_ICON) as usize;

/// Icon numbers below [`MOST_NUMBERS`], as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Numbers(pub(crate) [u64; 4]);

impl Numbers {
    pub(crate) fn has(&self, number: u32) -> bool {
        number < MOST_NUMBERS && self.0[(number / 64) as usize] & (1 << (number % 64)) != 0
    }

    pub(crate) fn insert(&mut self, number: u32) {
        if number < MOST_NUMBERS {
            self.0[(number / 64) as usize] |= 1 << (number % 64);
        }
    }

    pub(crate) fn union(self, other: Self) -> Self {
        Self(std::array::from_fn(|at| self.0[at] | other.0[at]))
    }

    #[cfg(test)]
    pub(crate) fn count(&self) -> u32 {
        self.0.iter().map(|word| word.count_ones()).sum()
    }

    pub(crate) fn iter(self) -> impl Iterator<Item = u32> {
        (0..MOST_NUMBERS).filter(move |&number| self.has(number))
    }
}

/// An icon of its own for a context's keys: the title's icon `stands_for`
/// drawn with the keys `context` binds to its controls, exported under
/// `number` (from [`FIRST_CONTEXT_ICON`]). In the other looks it shows
/// `stands_for`'s picture.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextIcon {
    pub number: u32,
    pub stands_for: u32,
    pub context: Context,
    pub keys: Vec<&'static str>,
}

/// What each context's prompts show instead of the play icons: an icon
/// whose keys differ there is sent on to a context icon of its own, drawn
/// with that context's keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Per context (by its number), the icon shown for each icon asked for (below 64).
    shown: Vec<[u16; 64]>,
    /// The context icons, in number order.
    icons: Vec<ContextIcon>,
    /// What no icon could show: (context, icon asked for).
    unplaced: Vec<(Context, u32)>,
}

impl Plan {
    /// The icon to show for `icon`, asked for in `context`.
    pub fn shown(&self, context: Context, icon: u32) -> u32 {
        usize::try_from(icon)
            .ok()
            .and_then(|at| self.shown.get(usize::from(context.0))?.get(at))
            .map_or(icon, |&to| u32::from(to))
    }

    /// The context icon exported under `number`.
    pub fn context_icon(&self, number: u32) -> Option<&ContextIcon> {
        self.icons.iter().find(|icon| icon.number == number)
    }

    /// Each context icon's number and the title's icon it stands for.
    pub(crate) fn stands_for(&self) -> Vec<(u32, u32)> {
        self.icons.iter().map(|icon| (icon.number, icon.stands_for)).collect()
    }
}

/// The plan the icon movie was drawn with; none until it is drawn.
static PLAN: OnceLock<Plan> = OnceLock::new();

/// The icon to show for `icon` asked for in `context`: `icon` until the icon
/// movie is drawn with context keys, and in place of a context icon that the
/// movies served cannot show in the look picked now.
pub fn icon_for(context: Context, icon: u32) -> u32 {
    let Some(plan) = PLAN.get() else {
        return icon;
    };
    let shown = plan.shown(context, icon);
    #[cfg(windows)]
    if shown >= FIRST_CONTEXT_ICON && !hook::shows_context_icons() {
        return icon;
    }
    shown
}

/// The keys icon `shown` (as [`icon_for`] gives it) names, for the log.
pub fn shown_keys(shown: u32) -> String {
    if let Some(own) = PLAN.get().and_then(|plan| plan.context_icon(shown)) {
        return own.keys.join(" ");
    }
    controls(shown)
        .and_then(|cs| labels_for(BOUND_KEYS.get().map(Vec::as_slice), cs))
        .map_or_else(|| "(picture)".to_owned(), |keys| keys.join(" "))
}

/// Each context icon's number and the title's icon it stands for: none
/// until the icon movie is drawn with context keys.
pub(crate) fn context_icons() -> Vec<(u32, u32)> {
    PLAN.get().map(Plan::stands_for).unwrap_or_default()
}

/// For checking a plan off the title (a test with the title's icon movie and
/// a `controls.ini`): each context's icons as the plan shows them, one line
/// per icon whose keys differ from play's: `context: icon (controls) play
/// label -> shown icon label`, then the context icons and what is unplaced.
/// The labels are drawn with the host's fonts, as in play.
#[cfg(windows)]
pub fn describe_plan(
    movie: &[u8],
    play: &[(PadControl, Vec<u8>)],
    contexts: &[(Context, bool, Vec<(PadControl, Vec<u8>)>)],
) -> Result<String, String> {
    let fonts = font::Fonts::open();
    let glyph = |character| fonts.glyph(character);
    let (_, plan) = key_caps_planned(movie, &glyph, Some(play), Some(contexts))
        .map_err(|refusal| format!("{refusal:?}"))?;
    let plan = plan.ok_or("no plan")?;
    let label_of = |icon: u32| -> String {
        plan.context_icon(icon).map_or_else(
            || {
                controls(icon)
                    .and_then(|c| labels_for(Some(play), c))
                    .map_or_else(|| "(picture)".to_owned(), |l| l.concat())
            },
            |own| own.keys.concat(),
        )
    };
    let mut out = String::new();
    for &(context, _, ref keys) in contexts {
        for &(icon, controls) in ICONS {
            let shown = plan.shown(context, icon);
            let want = labels_for(Some(keys), controls).map(|l| l.concat());
            out.push_str(&format!(
                "{context:?}: {icon} {controls:?} play {} -> {shown} {} (want {})
",
                label_of(icon),
                label_of(shown),
                want.unwrap_or_else(|| "-".to_owned())
            ));
        }
    }
    for icon in &plan.icons {
        out.push_str(&format!(
            "context icon {} = {} for {} ({:?})
",
            icon.number,
            icon.keys.concat(),
            icon.stands_for,
            icon.context
        ));
    }
    for (context, icon) in &plan.unplaced {
        out.push_str(&format!("unplaced {context:?} {icon}
"));
    }
    Ok(out)
}

/// Short numpad names, for a label of more than one key.
fn short(label: &'static str) -> &'static str {
    match label {
        "Num0" => "N0",
        "Num1" => "N1",
        "Num2" => "N2",
        "Num3" => "N3",
        "Num4" => "N4",
        "Num5" => "N5",
        "Num6" => "N6",
        "Num7" => "N7",
        "Num8" => "N8",
        "Num9" => "N9",
        other => other,
    }
}

/// The plan for icons `drawable` (those whose play keys can be drawn), play
/// keys `play` and the other contexts' keys `contexts`; `can_draw` says
/// whether the font has every character of a label. An icon whose keys
/// differ in a context gets a context icon drawn with them, one for each
/// icon and keys however many contexts share them.
fn plan(
    play: Option<&[(PadControl, Vec<u8>)]>,
    contexts: &[(Context, bool, Vec<(PadControl, Vec<u8>)>)],
    drawable: &HashSet<u32>,
    can_draw: &dyn Fn(&[&str]) -> bool,
) -> Plan {
    let identity: [u16; 64] = std::array::from_fn(|at| at as u16);
    let rows = contexts.iter().map(|(context, _, _)| usize::from(context.0) + 1).max().unwrap_or(1);
    let mut plan = Plan {
        shown: vec![identity; rows],
        icons: Vec::new(),
        unplaced: Vec::new(),
    };
    let play_labels = |icon: u32| -> Option<Vec<&'static str>> {
        drawable.contains(&icon).then(|| labels_for(play, controls(icon)?)).flatten()
    };
    // Whether `label` names one of the keys that press `control` in `keys`.
    let accepts = |keys: &[(PadControl, Vec<u8>)], control: PadControl, label: &str| {
        keys.iter()
            .filter(|(bound_to, _)| *bound_to == control)
            .flat_map(|(_, list)| list)
            .filter_map(|&key| key_label(key))
            .any(|name| name == label || short(name) == label)
    };
    // Whether each of `labels` names a key of the matching control of `icon`.
    let all_accepted = |keys: &[(PadControl, Vec<u8>)], icon: u32, labels: &[&'static str]| {
        controls(icon).is_some_and(|cs| {
            cs.len() == labels.len() && cs.iter().zip(labels).all(|(&c, l)| accepts(keys, c, l))
        })
    };
    for (context, seat, keys) in contexts {
        for &(icon, icon_controls) in ICONS {
            let Some(want) = labels_for(Some(keys), icon_controls) else {
                continue;
            };
            let Some(have) = play_labels(icon) else {
                continue;
            };
            if want == have {
                continue;
            }
            // A seat's icon of several keys whose play keys act there as well
            // keeps them (the turning stick's W A S D at the wheel).
            if *seat && want.len() > 1 && all_accepted(keys, icon, &have) {
                continue;
            }
            let number = match plan.icons.iter().find(|own| own.stands_for == icon && own.keys == want) {
                Some(own) => own.number,
                None if can_draw(&want) && plan.icons.len() < MOST_CONTEXT_ICONS => {
                    let number = FIRST_CONTEXT_ICON + plan.icons.len() as u32;
                    plan.icons.push(ContextIcon {
                        number,
                        stands_for: icon,
                        context: *context,
                        keys: want,
                    });
                    number
                }
                None => {
                    plan.unplaced.push((*context, icon));
                    continue;
                }
            };
            if let (Ok(at), Ok(to)) = (usize::try_from(icon), u16::try_from(number))
                && let Some(slot) = plan.shown.get_mut(usize::from(context.0)).and_then(|row| row.get_mut(at))
            {
                *slot = to;
            }
        }
    }
    plan
}

#[cfg(test)]
fn input_labels(controls: &[PadControl]) -> Option<Vec<&'static str>> {
    labels_for(BOUND_KEYS.get().map(Vec::as_slice), controls)
}

/// [`input_labels`] with the bound keys given: with them, a control shows
/// the first of its keys that has a label; without, the stand-in pad's key.
fn labels_for(
    bound: Option<&[(PadControl, Vec<u8>)]>,
    controls: &[PadControl],
) -> Option<Vec<&'static str>> {
    controls
        .iter()
        .map(|&control| match bound {
            Some(bound) => bound
                .iter()
                .filter(|(bound_to, _)| *bound_to == control)
                .flat_map(|(_, keys)| keys)
                .find_map(|&key| key_label(key)),
            None => key_label(fallback_key(control)),
        })
        .collect()
}

/// The key cap: a rounded square, clockwise.
fn cap() -> Contour {
    let (low, high) = (CAP_MARGIN_TWIPS, CELL_TWIPS - CAP_MARGIN_TWIPS);
    let (near, far) = (low + CAP_RADIUS_TWIPS, high - CAP_RADIUS_TWIPS);
    let point = |x, y| Point { x, y };
    let corner = |cx, cy, x, y| Edge::Curve {
        control: point(cx, cy),
        to: point(x, y),
    };
    Contour {
        start: point(near, low),
        edges: vec![
            Edge::Line(point(far, low)),
            corner(high, low, high, near),
            Edge::Line(point(high, far)),
            corner(high, high, far, high),
            Edge::Line(point(near, high)),
            corner(low, high, low, far),
            Edge::Line(point(low, near)),
            corner(low, low, near, low),
        ],
    }
}

/// The labels of `keys` placed in the cell, from `glyphs`: in one row, or
/// in two rows of two keys for four. `None` when a character has no glyph.
fn label(keys: &[&str], glyphs: &HashMap<char, Glyph>) -> Option<Vec<Contour>> {
    let rows: Vec<String> = if keys.len() == 4 {
        keys.chunks(2).map(<[&str]>::concat).collect()
    } else {
        vec![keys.concat()]
    };
    // Each row's contours, x from the row's start, y down from the first
    // row's baseline.
    let mut placed: Vec<Vec<Contour<EmPoint>>> = Vec::new();
    let mut down = 0.0;
    for row in rows {
        let mut contours = Vec::new();
        let mut pen = 0.0;
        for character in row.chars() {
            let glyph = glyphs.get(&character)?;
            let place = |[x, y]: EmPoint| [x + pen, down - y];
            contours.extend(glyph.contours.iter().map(|contour| contour.map(place)));
            pen += glyph.advance_ems;
        }
        placed.push(contours);
        down += ROW_EMS;
    }
    let extent = |contours: &[Contour<EmPoint>], axis: usize| {
        contours
            .iter()
            .flat_map(Contour::points)
            .fold((f64::MAX, f64::MIN), |(low, high), point| {
                (low.min(point[axis]), high.max(point[axis]))
            })
    };
    let widths: Vec<(f64, f64)> = placed.iter().map(|row| extent(row, 0)).collect();
    let heights: Vec<(f64, f64)> = placed.iter().map(|row| extent(row, 1)).collect();
    let widest = widths
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0, f64::max);
    let tallest_row = heights
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0, f64::max);
    let (top, bottom) = heights
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), &(a, b)| {
            (low.min(a), high.max(b))
        });
    if !(widest > 0.0 && tallest_row > 0.0) {
        return None;
    }
    let room = f64::from(CELL_TWIPS - 2 * LABEL_MARGIN_TWIPS);
    let scale = (room / widest)
        .min(room / (bottom - top))
        .min(TALLEST_ROW_TWIPS / tallest_row);
    let middle = f64::from(CELL_TWIPS) / 2.0;
    let mut contours = Vec::new();
    for (row, (low, high)) in placed.iter().zip(&widths) {
        // Inside the cell by construction, so the conversion keeps the value.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a position inside one icon cell"
        )]
        let twips = |[x, y]: EmPoint| Point {
            x: (middle + (x - (low + high) / 2.0) * scale).round() as i32,
            y: (middle + (y - (top + bottom) / 2.0) * scale).round() as i32,
        };
        contours.extend(row.iter().map(|contour| contour.map(twips)));
    }
    Some(contours)
}

/// The icon number a class name ends in, after its last `_`.
fn icon_number(name: &[u8]) -> Option<u32> {
    let digits = name.get(name.iter().rposition(|&byte| byte == b'_')? + 1..)?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// The shapes a sprite places, back to front, when it is one still frame of
/// placements; `None` when it changes over time or masks.
fn still_shapes(sprite: &Sprite) -> Option<Vec<u16>> {
    let mut placed: Vec<(Depth, u16)> = sprite
        .placements
        .iter()
        .map(|placement| match placement.change {
            Change::Place(character) if placement.frame == 0 => Some((placement.depth, character)),
            Change::Place(_)
            | Change::Mask(_)
            | Change::Replace(_)
            | Change::Modify
            | Change::Remove
            | Change::Unread => None,
        })
        .collect::<Option<_>>()?;
    placed.sort_unstable();
    if placed.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return None;
    }
    Some(placed.into_iter().map(|(_, shape)| shape).collect())
}

/// The controls an icon number pictures.
fn controls(number: u32) -> Option<&'static [PadControl]> {
    ICONS
        .iter()
        .find(|(known, _)| *known == number)
        .map(|(_, controls)| *controls)
}

/// How many times each character is placed, anywhere in a movie. `None`
/// when a placement does not say what it places.
fn uses(sprites: &[Sprite], timeline: &[Placement]) -> Option<HashMap<u16, u32>> {
    let mut uses = HashMap::new();
    let placements = sprites
        .iter()
        .flat_map(|sprite| &sprite.placements)
        .chain(timeline);
    for placement in placements {
        match placement.change {
            Change::Place(character) | Change::Mask(character) | Change::Replace(character) => {
                *uses.entry(character).or_insert(0) += 1;
            }
            Change::Modify | Change::Remove => {}
            Change::Unread => return None,
        }
    }
    Some(uses)
}

/// Why a movie was not redrawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// It is not the icon movie.
    NotIconMovie,
    /// It is the icon movie, but it places something this module cannot read.
    Unreadable,
    /// It is the icon movie, but no icon of it could be drawn: a glyph is
    /// missing, or a shape is drawn elsewhere too.
    NothingDrawn,
}

/// The icon movie, read: the movie, and each icon that may be drawn anew,
/// as its number and its shapes back to front. An icon is left out when a
/// shape of it is drawn elsewhere too, or is not one shape this module
/// writes.
struct Icons<'a> {
    movie: Movie<'a>,
    icons: Vec<(u32, Vec<u16>)>,
}

/// Reads `movie` as the icon movie.
fn read_icons(movie: &[u8]) -> Result<Icons<'_>, Refusal> {
    let movie = Movie::parse(movie).ok_or(Refusal::NotIconMovie)?;
    // The class table first: it alone tells most movies apart. The first
    // class of each known number names that icon's sprite.
    let mut numbers = HashSet::new();
    let mut wanted: HashMap<u16, u32> = HashMap::new();
    for (sprite, name) in movie.classes().ok_or(Refusal::NotIconMovie)? {
        let Some(number) = icon_number(name).filter(|&n| controls(n).is_some()) else {
            continue;
        };
        if numbers.insert(number) {
            wanted.entry(sprite).or_insert(number);
        }
    }
    let has_icon = |button: PadControl| {
        ICONS
            .iter()
            .any(|&(number, controls)| controls == [button] && numbers.contains(&number))
    };
    if numbers.len() < FEWEST_ICONS || !FACE_BUTTONS.into_iter().all(has_icon) {
        return Err(Refusal::NotIconMovie);
    }
    if movie.defines_buttons() {
        return Err(Refusal::Unreadable);
    }
    let sprites = movie.sprites().ok_or(Refusal::Unreadable)?;
    let timeline = movie.timeline().ok_or(Refusal::Unreadable)?;
    let uses = uses(&sprites, &timeline).ok_or(Refusal::Unreadable)?;
    let mut icons: Vec<(u32, Vec<u16>)> = sprites
        .iter()
        .filter_map(|sprite| Some((wanted.remove(&sprite.id)?, still_shapes(sprite)?)))
        .collect();
    if icons.iter().filter(|(_, shapes)| shapes.len() >= 2).count() < FEWEST_ICONS {
        return Err(Refusal::NotIconMovie);
    }
    let definitions = movie.shape_counts();
    icons.retain(|(_, shapes)| {
        shapes
            .iter()
            .all(|shape| uses.get(shape) == Some(&1) && definitions.get(shape) == Some(&1))
    });
    Ok(Icons { movie, icons })
}

/// `movie` with each known icon drawn as a key cap, labelled with `glyph`'s
/// outlines, and with the context icons of the plan for the bound and
/// context keys ([`use_context_keys`]), as [`with_context_icons`] adds them.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only the Windows hook draws key caps")
)]
pub(crate) fn key_caps(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
) -> Result<Vec<u8>, Refusal> {
    let contexts = CONTEXT_KEYS.get().map(Vec::as_slice);
    let (drawn, plan) = key_caps_planned(movie, glyph, BOUND_KEYS.get().map(Vec::as_slice), contexts)?;
    let (Some(plan), Some(contexts)) = (plan, contexts) else {
        return Ok(drawn);
    };
    let Some(with) = with_context_icons(movie, &drawn, &plan, glyph, contexts) else {
        tracing::warn!("prompts: the context keys' icons could not be added; prompts name play's keys everywhere");
        return Ok(drawn);
    };
    let (count, unplaced) = (plan.icons.len(), plan.unplaced.len());
    if PLAN.set(plan).is_ok() {
        tracing::info!(
            context_icons = count,
            unplaced,
            contexts = CONTEXT_KEYS.get().map_or(0, Vec::len),
            "prompts: the keys of each way the keys are read (menus, the phone, each seat, the item wheel's key held, ...) drawn as icons of their own"
        );
    }
    Ok(with)
}

/// `drawn` (`original` drawn with play's keys) with each context icon of
/// `plan` added under its own class (`platform_xbsx.input_icons.Main_Button_`
/// and its number): the icon it stands for as `original` drawn with its
/// context's keys has it, or as `drawn` has it when that context could not
/// draw the icon. `None` when a context's keys are not given or the movie
/// cannot take the copies.
fn with_context_icons(
    original: &[u8],
    drawn: &[u8],
    plan: &Plan,
    glyph: &dyn Fn(char) -> Option<Glyph>,
    contexts: &[(Context, bool, Vec<(PadControl, Vec<u8>)>)],
) -> Option<Vec<u8>> {
    if plan.icons.is_empty() {
        return Some(drawn.to_vec());
    }
    // The icons a key cap is drawn on: those of two shapes or more.
    let capped: HashSet<u32> = read_icons(original)
        .ok()?
        .icons
        .iter()
        .filter(|(_, shapes)| shapes.len() >= 2)
        .map(|&(number, _)| number)
        .collect();
    let mut movies: Vec<(Context, Vec<u8>)> = Vec::new();
    for own in &plan.icons {
        if movies.iter().any(|(context, _)| *context == own.context) {
            continue;
        }
        let (_, _, keys) = contexts.iter().find(|(context, _, _)| *context == own.context)?;
        let (movie, _) = key_caps_planned(original, glyph, Some(keys), None).ok()?;
        movies.push((own.context, movie));
    }
    let parsed: Vec<(Context, Movie)> = movies
        .iter()
        .map(|(context, movie)| Some((*context, Movie::parse(movie)?)))
        .collect::<Option<_>>()?;
    let base = Movie::parse(drawn)?;
    let mut copies = Vec::with_capacity(plan.icons.len());
    for own in &plan.icons {
        let from = parsed
            .iter()
            .find(|(context, _)| *context == own.context)
            .filter(|_| capped.contains(&own.stands_for))
            .map_or(&base, |(_, movie)| movie);
        let Some(sprite) = icon_sprite(from, own.stands_for) else {
            continue;
        };
        copies.push(gfx::SpriteCopy {
            from,
            sprite,
            class: icon_class(TITLE_PLATFORM, own.number),
        });
    }
    if copies.is_empty() {
        return Some(drawn.to_vec());
    }
    let mut abc = Abc::new();
    for copy in &copies {
        abc.sprite_asset(&copy.class)?;
    }
    base.with_sprite_copies(&copies, &abc.do_abc()?, &[])
}

/// The sprite `movie` exports as icon `number`: the first class of it.
fn icon_sprite(movie: &Movie, number: u32) -> Option<u16> {
    movie
        .classes()?
        .into_iter()
        .find(|(_, name)| name.starts_with(ICON_CLASS) && icon_number(name) == Some(number))
        .map(|(sprite, _)| sprite)
}

/// [`key_caps`] with each control labelled from `bound` (as [`labels_for`]),
/// and, when `contexts` are given, the plan of the context icons.
fn key_caps_planned(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
    bound: Option<&[(PadControl, Vec<u8>)]>,
    contexts: Option<&[(Context, bool, Vec<(PadControl, Vec<u8>)>)]>,
) -> Result<(Vec<u8>, Option<Plan>), Refusal> {
    // A label of more than one key names numpad keys short (N4 N6).
    let input_labels = |controls: &[PadControl]| {
        labels_for(bound, controls)
            .map(|keys| if keys.len() > 1 { keys.into_iter().map(short).collect() } else { keys })
    };
    let Icons { movie, icons } = read_icons(movie)?;
    // The font is asked for each character once.
    let glyphs: std::cell::RefCell<(HashSet<char>, HashMap<char, Glyph>)> = Default::default();
    let can_draw = |keys: &[&str]| {
        let mut cache = glyphs.borrow_mut();
        let mut all = !keys.is_empty();
        for character in keys.iter().flat_map(|key| key.chars()) {
            if cache.0.insert(character)
                && let Some(found) = glyph(character)
            {
                cache.1.insert(character, found);
            }
            all &= cache.1.contains_key(&character);
        }
        all
    };
    // The plan does not hang on the movie: every icon movie the title loads
    // gets the same context icons under the same numbers.
    let drawable: HashSet<u32> = ICONS
        .iter()
        .filter(|(_, controls)| input_labels(controls).is_none_or(|keys| can_draw(&keys)))
        .map(|&(number, _)| number)
        .collect();
    // A short numpad name has only characters of the long one: drawable with it.
    let plan = contexts.map(|contexts| plan(bound, contexts, &drawable, &can_draw));
    // The right stick is the mouse: its directions' icons name it ("Fare",
    // the word on Turkish keyboards' mouse) instead of picturing a stick whose
    // "R" reads as the R key. Only with bound keys (mouse and keyboard).
    let mouse: Option<Vec<&'static str>> =
        (bound.is_some() && can_draw(&["Fare"])).then(|| vec!["Fare"]);
    let right_stick_only = |number: u32| {
        controls(number).is_some_and(|cs| {
            cs.iter().all(|c| {
                matches!(
                    c,
                    PadControl::RightStickUp
                        | PadControl::RightStickDown
                        | PadControl::RightStickLeft
                        | PadControl::RightStickRight
                )
            })
        })
    };
    let mut bodies: Vec<ShapeBody> = Vec::new();
    let glyphs = glyphs.into_inner().1;
    for (number, shapes) in &icons {
        // The back shape becomes the cap, the next one the label, and any
        // further ones nothing.
        let [back, front, rest @ ..] = shapes.as_slice() else {
            continue;
        };
        let Some(keys) = controls(*number)
            .and_then(input_labels)
            .or_else(|| right_stick_only(*number).then(|| mouse.clone()).flatten())
        else {
            continue;
        };
        let Some(label) = label(&keys, &glyphs).and_then(|label| gfx::shape(*front, BLACK, &label))
        else {
            continue;
        };
        // Fill style 0, as the title's own shapes have it: with the cap's
        // colour as style 1, the first screen stayed black in one run.
        bodies.push(gfx::shape(*back, WHITE, &[cap()]).ok_or(Refusal::Unreadable)?);
        bodies.push(label);
        for &shape in rest {
            bodies.push(gfx::shape(shape, BLACK, &[]).ok_or(Refusal::Unreadable)?);
        }
    }
    if bodies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    Ok((movie.replace_shapes(&bodies).ok_or(Refusal::Unreadable)?, plan))
}

/// The start of the class name of each icon of the title's icon movie; the
/// icon number follows it.
pub(crate) const ICON_CLASS: &[u8] = b"platform_xbsx.input_icons.Main_Button_";

/// The package of the title's icon classes.
pub(crate) const TITLE_PLATFORM: &[u8] = b"platform_xbsx";

/// The package prefix the icon classes of a look are copied under, in
/// place of `platform_xbsx`: `None` for the title's own Xbox pictures.
pub(crate) fn alternate_platform(style: Option<Style>) -> &'static [u8] {
    match style {
        None => b"platform_xbox",
        Some(Style::KeyCaps) => b"platform_keys",
        Some(Style::PlayStation) => b"platform_ps5x",
    }
}

/// The looks in the order of [`LOOK_MARKERS`].
pub(crate) const LOOKS: [Option<Style>; 3] = [None, Some(Style::KeyCaps), Some(Style::PlayStation)];

/// The package prefix of the live icon classes, which show every look and
/// keep showing the one picked now.
pub(crate) const LIVE_PLATFORM: &[u8] = b"platform_live";

/// The class a live icon looks up each frame; the lookup hook answers it
/// with the marker of the look picked now ([`LOOK_MARKERS`]).
pub(crate) const LOOK_PROBE: &[u8] = b"larp_look.Current";

/// One empty class per look of [`LOOKS`], for the probe to answer with.
pub(crate) const LOOK_MARKERS: [&[u8]; 3] = [b"larp_look.L0", b"larp_look.L1", b"larp_look.L2"];

/// The base of the live icon classes.
const LIVE_BASE: &[u8] = b"larp_live.LiveIcon";

/// The class name of icon `number` under `platform`.
pub(crate) fn icon_class(platform: &[u8], number: u32) -> Vec<u8> {
    let mut class = platform.to_vec();
    class.extend(ICON_CLASS.get(b"platform_xbsx".len()..).unwrap_or_default());
    class.extend(number.to_string().bytes());
    class
}

/// The icon numbers of one look that a movie made by [`with_alternates`]
/// exports, as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Exported {
    pub(crate) style: Option<Style>,
    pub(crate) numbers: Numbers,
}

/// Defines the live icon classes in `abc`: the markers, the base, and for
/// each number of `numbers` a live class whose instances hold an instance
/// of that icon in each look (`classes`: the class of each look of
/// [`LOOKS`]) and show the one whose marker the probe answers with, frame
/// by frame.
fn live_classes(
    abc: &mut Abc,
    numbers: &[(u32, [Vec<u8>; 3])],
    aliases: &[(u32, Vec<u8>)],
) -> Option<()> {
    let object = abc.ancestry(&SPRITE_ASSET_ANCESTRY[..1]);
    let sprite = abc.ancestry(&SPRITE_ASSET_ANCESTRY[..6]);
    let markers: Vec<u32> = LOOK_MARKERS
        .iter()
        .map(|marker| abc.class_name(marker))
        .collect::<Option<_>>()?;
    for &marker in &markers {
        let constructor = Body {
            parameters: 0,
            max_stack: 1,
            locals: 1,
            code: Code::new().getlocal(0).pushscope().getlocal(0).constructsuper(0).returnvoid(),
        };
        abc.class(marker, &object, constructor, &[], Vec::new())?;
    }
    let base = abc.class_name(LIVE_BASE)?;
    let slots = [abc.qname(b"", b"larpLook0"), abc.qname(b"", b"larpLook1"), abc.qname(b"", b"larpLook2")];
    let frame = abc.qname(b"", b"larpFrame");
    let add_child = abc.qname(b"", b"addChild");
    let remove_children = abc.qname(b"", b"removeChildren");
    let add_listener = abc.qname(b"", b"addEventListener");
    let enter_frame = abc.string(b"enterFrame");
    let domain = abc.qname(b"flash.system", b"ApplicationDomain");
    let current_domain = abc.qname(b"", b"currentDomain");
    let get_definition = abc.qname(b"", b"getDefinition");
    let probe = abc.string(LOOK_PROBE);
    let visible = abc.qname(b"", b"visible");

    // constructor(xbox, keys, playstation): an instance of each, added as
    // children; the frame handler run now and on every frame (a weak
    // listener, so the icon is not kept alive by it).
    let mut code = Code::new()
        .getlocal(0)
        .pushscope()
        .getlocal(0)
        .constructsuper(0)
        // Asset-linkage instances start with the original timeline's
        // pictures. Keep those pictures as a fallback for consumers that
        // do not execute AS3, but replace them before adding live children.
        .getlocal(0)
        .callpropvoid(remove_children, 0);
    for (index, &slot) in slots.iter().enumerate() {
        code = code.getlocal(0).getlocal(index as u8 + 1).construct(0).setproperty(slot);
    }
    for &slot in &slots {
        code = code.getlocal(0).getlocal(0).getproperty(slot).callpropvoid(add_child, 1);
    }
    code = code
        .getlocal(0)
        .pushstring(enter_frame)
        .getlocal(0)
        .getproperty(frame)
        .pushfalse()
        .pushbyte(0)
        .pushtrue()
        .callpropvoid(add_listener, 5)
        .getlocal(0)
        .pushnull()
        .callpropvoid(frame, 1)
        .returnvoid();
    let constructor = Body {
        parameters: 3,
        max_stack: 8,
        locals: 4,
        code,
    };
    // larpFrame(event): the look picked now is the marker the probe gives;
    // each look's instance is visible when it is that look's, the Xbox one
    // also when the probe gives neither other marker.
    let mut code = Code::new()
        .getlocal(0)
        .pushscope()
        .getlex(domain)
        .getproperty(current_domain)
        .pushstring(probe)
        .callproperty(get_definition, 1)
        .setlocal(2);
    for look in 1..3 {
        code = code
            .getlocal(0)
            .getproperty(slots[look])
            .getlocal(2)
            .getlex(markers[look])
            .strictequals()
            .setproperty(visible);
    }
    code = code
        .getlocal(0)
        .getproperty(slots[0])
        .getlocal(2)
        .getlex(markers[1])
        .strictequals()
        .not()
        .getlocal(2)
        .getlex(markers[2])
        .strictequals()
        .not()
        .bitand()
        .convert_b()
        .setproperty(visible)
        .returnvoid();
    let on_frame = Body {
        parameters: 1,
        max_stack: 6,
        locals: 3,
        code,
    };
    abc.class(base, &sprite, constructor, &slots, vec![(frame, on_frame)])?;

    let mut live_ancestry = sprite;
    live_ancestry.push(base);
    for (number, classes) in numbers {
        let live_name = icon_class(LIVE_PLATFORM, *number);
        for full in std::iter::once(live_name.as_slice()).chain(
            aliases
                .iter()
                .filter(|(n, _)| n == number)
                .map(|(_, name)| name.as_slice()),
        ) {
            let name = abc.class_name(full)?;
            let mut code = Code::new().getlocal(0).pushscope().getlocal(0);
            for class in classes {
                let class = abc.class_name(class)?;
                code = code.getlex(class);
            }
            code = code.constructsuper(3).returnvoid();
            let constructor = Body {
                parameters: 0,
                max_stack: 4,
                locals: 1,
                code,
            };
            abc.class(name, &live_ancestry, constructor, &[], Vec::new())?;
        }
    }
    Some(())
}

/// `base` (an icon movie, as the title's or redrawn) with a copy of each
/// icon of every movie of `looks` (the title's icon movie and its redrawn
/// copies) exported again under that look's [`alternate_platform`], and a
/// live class for each icon ([`LIVE_PLATFORM`]) that shows the look picked
/// now, frame by frame. An icon is copied when it is one still frame of
/// shapes of its own; which were is returned, per look. `stands_for` names
/// each context icon ([`ContextIcon`]) and the title's icon it stands for: a
/// look that has a context icon exports it too, and the live class of one
/// shows, in a look without it, the icon it stands for.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only the Windows hook serves the icon movie")
)]
pub(crate) fn with_alternates(
    base: &[u8],
    looks: &[(Option<Style>, &[u8])],
    link_originals: bool,
    stands_for: &[(u32, u32)],
) -> Result<(Vec<u8>, Vec<Exported>), Refusal> {
    let movie = Movie::parse(base).ok_or(Refusal::NotIconMovie)?;
    let read: Vec<(Option<Style>, Icons)> = looks
        .iter()
        .map(|&(style, bytes)| Ok((style, read_icons(bytes)?)))
        .collect::<Result<_, Refusal>>()?;
    let mut copies = Vec::new();
    let mut exported = Vec::with_capacity(read.len());
    for (style, icons) in &read {
        let mut sprites: HashMap<u32, u16> = HashMap::new();
        for (sprite, name) in icons.movie.classes().ok_or(Refusal::Unreadable)? {
            if let Some(number) = name.strip_prefix(ICON_CLASS).and_then(|_| icon_number(name)) {
                sprites.entry(number).or_insert(sprite);
            }
        }
        let mut numbers = Numbers::default();
        let context_icons = stands_for.iter().map(|&(number, _)| number);
        for number in icons.icons.iter().map(|&(number, _)| number).chain(context_icons) {
            let Some(&sprite) = sprites.get(&number) else {
                continue;
            };
            if number >= MOST_NUMBERS || numbers.has(number) {
                continue;
            }
            let class = icon_class(alternate_platform(*style), number);
            copies.push(gfx::SpriteCopy { from: &icons.movie, sprite, class });
            numbers.insert(number);
        }
        exported.push(Exported { style: *style, numbers });
    }
    if copies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    let mut abc = Abc::new();
    for copy in &copies {
        abc.sprite_asset(&copy.class).ok_or(Refusal::Unreadable)?;
    }
    let live = live_looks(&exported, stands_for);
    let any = exported.iter().fold(Numbers::default(), |all, look| all.union(look.numbers));
    let aliases: Vec<(u32, Vec<u8>)> = if link_originals {
        movie
            .classes()
            .ok_or(Refusal::Unreadable)?
            .into_iter()
            .filter_map(|(_, name)| {
                name.strip_prefix(ICON_CLASS)?;
                let number = icon_number(name).filter(|&n| any.has(n))?;
                Some((number, name.to_vec()))
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    } else {
        Vec::new()
    };
    live_classes(&mut abc, &live, &aliases).ok_or(Refusal::Unreadable)?;
    let abc = abc.do_abc().ok_or(Refusal::Unreadable)?;
    let names: Vec<&[u8]> = aliases.iter().map(|(_, name)| name.as_slice()).collect();
    let combined = movie
        .with_sprite_copies(&copies, &abc, &names)
        .ok_or(Refusal::Unreadable)?;
    Ok((combined, exported))
}

/// The class each look of [`LOOKS`] shows for each icon some look of
/// `exported` has: its own; in a look without it, the icon it stands for
/// (a context icon's, `stands_for`), else the first look that has it.
fn live_looks(exported: &[Exported], stands_for: &[(u32, u32)]) -> Vec<(u32, [Vec<u8>; 3])> {
    let any = exported.iter().fold(Numbers::default(), |all, look| all.union(look.numbers));
    let has = |style: Option<Style>, number: u32| {
        exported.iter().any(|look| look.style == style && look.numbers.has(number))
    };
    any.iter()
        .map(|number| {
            let first = exported
                .iter()
                .find(|look| look.numbers.has(number))
                .map_or(None, |look| look.style);
            let instead = stands_for
                .iter()
                .find(|&&(own, _)| own == number)
                .map(|&(_, title)| title);
            let class = |style: Option<Style>| {
                if has(style, number) {
                    icon_class(alternate_platform(style), number)
                } else if let Some(title) = instead.filter(|&title| has(style, title)) {
                    icon_class(alternate_platform(style), title)
                } else {
                    icon_class(alternate_platform(first), number)
                }
            };
            (number, LOOKS.map(class))
        })
        .collect()
}

/// Hand-built movies for the tests of this module and of [`hook`].
#[cfg(test)]
pub(crate) mod fixtures {
    use super::ICONS;

    pub(crate) const END: u16 = 0;
    pub(crate) const SHOW_FRAME: u16 = 1;
    pub(crate) const PLACE_OBJECT_2: u16 = 26;
    pub(crate) const DEFINE_SHAPE_3: u16 = 32;
    pub(crate) const DEFINE_SPRITE: u16 = 39;
    pub(crate) const PLACE_OBJECT_3: u16 = 70;
    pub(crate) const SYMBOL_CLASS: u16 = 76;

    /// The first sprite id the fixtures give.
    pub(crate) const FIRST_SPRITE: u16 = 60_000;

    pub(crate) fn tag(code: u16, body: &[u8]) -> Vec<u8> {
        let mut bytes = ((code << 6) | 0x3F).to_le_bytes().to_vec();
        bytes.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
        bytes.extend(body);
        bytes
    }

    /// A placement of `shape` at `depth`, with a matrix.
    pub(crate) fn place(depth: u16, shape: u16) -> Vec<u8> {
        let mut body = vec![0b110];
        body.extend(depth.to_le_bytes());
        body.extend(shape.to_le_bytes());
        tag(PLACE_OBJECT_2, &body)
    }

    /// A placement of `shape` at `depth` as a mask over deeper ones.
    pub(crate) fn mask(depth: u16, shape: u16) -> Vec<u8> {
        let mut body = vec![0x46];
        body.extend(depth.to_le_bytes());
        body.extend(shape.to_le_bytes());
        tag(PLACE_OBJECT_2, &body)
    }

    /// The body a hand-built movie gives the shape `id`.
    pub(crate) fn picture(id: u16) -> Vec<u8> {
        [id.to_le_bytes(), [0xAB, 0xCD]].concat()
    }

    /// A movie of `shapes`, then sprites of their own tags, then a class
    /// table naming characters.
    pub(crate) fn movie(
        shapes: &[u16],
        sprites: &[(u16, Vec<Vec<u8>>)],
        classes: &[(u16, String)],
    ) -> Vec<u8> {
        let mut bytes = b"GFX\x0b\0\0\0\0\0\0\x1e\x01\0".to_vec();
        for &shape in shapes {
            bytes.extend(tag(DEFINE_SHAPE_3, &picture(shape)));
        }
        for (id, own) in sprites {
            let mut body = [id.to_le_bytes(), [0, 0]].concat();
            body.extend(own.concat());
            body.extend(tag(END, &[]));
            bytes.extend(tag(DEFINE_SPRITE, &body));
        }
        let mut table = u16::try_from(classes.len()).unwrap().to_le_bytes().to_vec();
        for (id, name) in classes {
            table.extend(id.to_le_bytes());
            table.extend(name.bytes());
            table.push(0);
        }
        bytes.extend(tag(SYMBOL_CLASS, &table));
        bytes.extend(tag(END, &[]));
        let len = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        bytes[4..8].copy_from_slice(&len);
        bytes
    }

    /// Every known icon with three shapes of its own, placed back to
    /// front: 100 times its number, and the two after it.
    pub(crate) fn known_icons() -> Vec<(u32, Vec<u16>)> {
        ICONS
            .iter()
            .map(|&(number, _)| {
                let first = 100 * u16::try_from(number).unwrap();
                (number, vec![first, first + 1, first + 2])
            })
            .collect()
    }

    /// The parts of a movie, for a test to change before it is built.
    pub(crate) struct Parts {
        pub(crate) shapes: Vec<u16>,
        pub(crate) sprites: Vec<(u16, Vec<Vec<u8>>)>,
        pub(crate) classes: Vec<(u16, String)>,
    }

    impl Parts {
        pub(crate) fn movie(&self) -> Vec<u8> {
            movie(&self.shapes, &self.sprites, &self.classes)
        }
    }

    /// The parts of a movie of `icons`, each a sprite placing its shapes at
    /// depths 1, 2 and so on, with a class named for its number.
    pub(crate) fn parts(icons: &[(u32, Vec<u16>)]) -> Parts {
        let mut shapes: Vec<u16> = icons
            .iter()
            .flat_map(|(_, shapes)| shapes.clone())
            .collect();
        shapes.sort_unstable();
        shapes.dedup();
        let sprite = |index: usize| FIRST_SPRITE + u16::try_from(index).unwrap();
        let sprites = icons
            .iter()
            .enumerate()
            .map(|(index, (_, shapes))| {
                let placed = (1..).zip(shapes).map(|(depth, &shape)| place(depth, shape));
                (sprite(index), placed.collect())
            })
            .collect();
        let classes = icons
            .iter()
            .enumerate()
            .map(|(index, (number, _))| (sprite(index), format!("platform_xbsx.input_icons.Main_Button_{number}")))
            .collect();
        Parts {
            shapes,
            sprites,
            classes,
        }
    }

    pub(crate) fn icon_movie(icons: &[(u32, Vec<u16>)]) -> Vec<u8> {
        parts(icons).movie()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use larp_core::pad::{PadControl, VK_BACK, VK_RETURN, fallback_key};
    use larp_formats::gfx::{Contour, Edge, Point};

    use super::fixtures::{
        DEFINE_SHAPE_3, PLACE_OBJECT_3, SHOW_FRAME, icon_movie, known_icons, mask, parts, picture,
        place, tag,
    };
    use super::{Glyph, ICONS, Refusal, controls, icon_number, input_labels, key_caps, key_label, label};

    /// Play keys like the Modern PC default, for the plan tests.
    fn play_keys() -> Vec<(PadControl, Vec<u8>)> {
        use PadControl as C;
        vec![
            (C::A, vec![0x10, VK_RETURN]),
            (C::B, vec![b'R', VK_BACK]),
            (C::X, vec![0x20]),
            (C::Y, vec![b'F']),
            (C::Up, vec![0x26]),
            (C::Down, vec![0x28]),
            (C::Left, vec![0x25]),
            (C::Right, vec![b'E', 0x27]),
            (C::LeftShoulder, vec![0x09]),
            (C::RightShoulder, vec![b'Q']),
            (C::LeftStick, vec![0x11]),
            (C::LeftTrigger, vec![0x02]),
            (C::RightTrigger, vec![0x01]),
            (C::LeftStickUp, vec![b'W']),
            (C::LeftStickDown, vec![b'S']),
            (C::LeftStickLeft, vec![b'A']),
            (C::LeftStickRight, vec![b'D']),
        ]
    }

    /// `keys` with `control`'s keys set to `to`.
    fn with(mut keys: Vec<(PadControl, Vec<u8>)>, control: PadControl, to: &[u8]) -> Vec<(PadControl, Vec<u8>)> {
        for (c, list) in &mut keys {
            if *c == control {
                *list = to.to_vec();
            }
        }
        keys
    }

    #[test]
    fn a_menu_prompt_names_enter_and_the_tab_keys_where_play_names_shift() {
        use super::{Context, FIRST_CONTEXT_ICON, plan};
        use PadControl as C;
        let play = play_keys();
        let menu = with(with(with(with(play.clone(), C::A, &[VK_RETURN, 0x10]), C::B, &[VK_BACK, b'R']), C::LeftShoulder, &[b'Q', 0x09]), C::RightShoulder, &[b'E']);
        let menu = with(menu, C::Right, &[0x27]);
        let drawable = ICONS.iter().map(|&(icon, _)| icon).collect();
        let p = plan(Some(&play), &[(Context(1), false, menu)], &drawable, &|_: &[&str]| true);
        // Each icon whose key differs in a menu shows an icon of its own,
        // drawn with the menu's key and standing for the title's icon: A
        // Enter, B Backspace, LB Q, RB E, D-pad Right the arrow.
        for (icon, key) in [(30, VK_RETURN), (31, VK_BACK), (34, b'Q'), (36, b'E'), (7, 0x27)] {
            let shown = p.shown(Context(1), icon);
            assert!(shown >= FIRST_CONTEXT_ICON, "{icon} -> {shown}");
            let own = p.context_icon(shown).unwrap();
            assert_eq!((own.stands_for, own.context), (icon, Context(1)));
            assert_eq!(own.keys, [key_label(key).unwrap()], "{icon}");
        }
        // Play is unchanged, and the numbers follow the title's, one each.
        assert_eq!(p.shown(Context::PLAY, 30), 30);
        let numbers: Vec<u32> = p.icons.iter().map(|own| own.number).collect();
        let expected: Vec<u32> = (FIRST_CONTEXT_ICON..).take(numbers.len()).collect();
        assert_eq!(numbers, expected);
        assert!(p.unplaced.is_empty());
    }

    #[test]
    fn a_seat_keeps_a_play_key_that_acts_there_and_draws_no_icon_for_it() {
        use super::{Context, plan};
        use PadControl as C;
        let play = play_keys();
        // At the wheel: Space the handbrake (A), R and H the headlights (B).
        let vehicle = with(with(play.clone(), C::A, &[0x20, VK_RETURN]), C::B, &[b'R', b'H']);
        let drawable = ICONS.iter().map(|&(icon, _)| icon).collect();
        let p = plan(Some(&play), &[(Context(3), true, vehicle)], &drawable, &|_: &[&str]| true);
        let a = p.shown(Context(3), 30);
        assert_eq!(p.context_icon(a).map(|own| own.keys.clone()), Some(vec![key_label(0x20).unwrap()]), "A shows Space");
        assert_eq!(p.shown(Context(3), 31), 31, "B keeps R");
        // Nothing else differs at the wheel: no other icon is drawn.
        assert!(p.icons.iter().all(|own| own.stands_for == 30), "{:?}", p.icons);
    }

    #[test]
    fn contexts_with_the_same_keys_share_an_icon_and_none_runs_out() {
        use super::{Context, plan};
        use PadControl as C;
        let play = play_keys();
        let enter = with(play.clone(), C::A, &[VK_RETURN]);
        // Every control bound to F1, in two contexts.
        let other: Vec<(PadControl, Vec<u8>)> = play.iter().map(|(c, _)| (*c, vec![0x70])).collect();
        let drawable = ICONS.iter().map(|&(icon, _)| icon).collect();
        let contexts = [
            (Context(1), false, enter.clone()),
            (Context(2), false, enter),
            (Context(4), true, other.clone()),
            (Context(6), true, other),
        ];
        let p = plan(Some(&play), &contexts, &drawable, &|_: &[&str]| true);
        assert_eq!(p.shown(Context(1), 30), p.shown(Context(2), 30), "one Enter icon for both");
        assert_eq!(p.shown(Context(4), 30), p.shown(Context(6), 30));
        assert_ne!(p.shown(Context(1), 30), p.shown(Context(4), 30));
        // More than the eleven twin icons the title has (what the context keys
        // were drawn on before), none left out.
        assert!(p.icons.len() > 11, "{}", p.icons.len());
        assert!(p.unplaced.is_empty(), "{:?}", p.unplaced);
    }

    #[test]
    fn a_key_the_font_cannot_draw_gets_no_icon() {
        use super::{Context, plan};
        use PadControl as C;
        let play = play_keys();
        let menu = with(play.clone(), C::A, &[VK_RETURN]);
        let drawable = ICONS.iter().map(|&(icon, _)| icon).collect();
        let enter = key_label(VK_RETURN).unwrap();
        let p = plan(Some(&play), &[(Context(1), false, menu)], &drawable, &|keys: &[&str]| keys != [enter]);
        assert_eq!(p.shown(Context(1), 30), 30);
        assert_eq!(p.unplaced, [(Context(1), 30)]);
    }

    #[test]
    fn numpad_keys_have_labels_and_short_ones_in_a_label_of_two() {
        assert_eq!(key_label(0x68), Some("Num8"));
        assert_eq!(key_label(0x60), Some("Num0"));
        assert_eq!(super::short("Num5"), "N5");
        assert_eq!(super::short("Shift"), "Shift");
    }

    #[test]
    fn look_prompts_match_the_stock_controls() {
        use PadControl as C;
        let move_right_stick = [C::RightStickUp, C::RightStickLeft];
        assert_eq!(input_labels(&move_right_stick), Some(vec!["I", "J"]));
        assert_eq!(input_labels(&[C::RightStick]), Some(vec!["H"]));
    }

    /// A square half an em wide on the baseline, clockwise with y up.
    fn square(_: char) -> Option<Glyph> {
        Some(Glyph {
            contours: vec![Contour {
                start: [0.0, 0.0],
                edges: [[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]]
                    .map(Edge::Line)
                    .to_vec(),
            }],
            advance_ems: 0.6,
        })
    }

    /// A square glyph for each character of `text`.
    fn squares(text: &str) -> HashMap<char, Glyph> {
        text.chars()
            .filter_map(|character| Some((character, square(character)?)))
            .collect()
    }

    /// `movie` with `tag` as its first tag, after its 13-byte header.
    fn with_first_tag(movie: &[u8], tag: &[u8]) -> Vec<u8> {
        let mut bytes = [&movie[..13], tag, &movie[13..]].concat();
        let len = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        bytes[4..8].copy_from_slice(&len);
        bytes
    }

    /// The tags of a fixture movie (all with long headers) after its
    /// 13-byte header: code and body.
    fn fixture_tags(movie: &[u8]) -> Vec<(u16, &[u8])> {
        let mut found = Vec::new();
        let mut at = 13;
        while at < movie.len() {
            let code = u16::from_le_bytes([movie[at], movie[at + 1]]) >> 6;
            let len = u32::from_le_bytes(movie[at + 2..at + 6].try_into().unwrap());
            let end = at + 6 + usize::try_from(len).unwrap();
            found.push((code, &movie[at + 6..end]));
            at = end;
        }
        found
    }

    /// The body of each shape tag of a fixture movie, by the shape's id.
    fn shape_bodies(movie: &[u8]) -> Vec<(u16, &[u8])> {
        fixture_tags(movie)
            .into_iter()
            .filter(|&(code, _)| code == DEFINE_SHAPE_3)
            .map(|(_, body)| (u16::from_le_bytes([body[0], body[1]]), body))
            .collect()
    }

    /// The fill a written shape has, after its id and 7 bytes of bounds.
    fn fill(body: &[u8]) -> &[u8] {
        &body[9..17]
    }

    const WHITE_FILL: [u8; 8] = [1, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0x10];
    const BLACK_FILL: [u8; 8] = [1, 0, 0, 0, 0, 0xFF, 0, 0x10];

    /// Checks that the shapes `redrawn` names were drawn anew and every
    /// other shape kept the fixtures' picture.
    fn redrawn_only(movie: &[u8], redrawn: impl Fn(u16) -> bool) {
        for (id, body) in shape_bodies(movie) {
            assert_eq!(body != picture(id), redrawn(id), "{id}");
        }
    }

    #[test]
    fn every_known_icon_becomes_a_white_cap_under_a_black_label() {
        let mut icons = known_icons();
        // An icon whose number is not a gamepad control keeps its picture.
        icons.push((3, vec![1, 2]));
        let original = icon_movie(&icons);

        let redrawn = key_caps(&original, &square).unwrap();

        let bodies = shape_bodies(&redrawn);
        assert_eq!(bodies.len(), 3 * ICONS.len() + 2);
        for (id, body) in bodies {
            let empty = [
                &id.to_le_bytes()[..],
                &[0x08, 0x00, 1, 0, 0, 0, 0, 0xFF, 0, 0x10, 0x00],
            ]
            .concat();
            match (id < 100, id % 100) {
                (true, _) => assert_eq!(body, picture(id), "{id}"),
                (false, 0) => assert_eq!(fill(body), WHITE_FILL, "{id}"),
                (false, 1) => assert_eq!(fill(body), BLACK_FILL, "{id}"),
                (false, _) => assert_eq!(body, empty, "{id}"),
            }
        }
        assert_eq!(
            redrawn[4..8],
            u32::try_from(redrawn.len()).unwrap().to_le_bytes()
        );
        // Sprites, classes and the end tag are as they were.
        let others = |movie| {
            fixture_tags(movie)
                .into_iter()
                .filter(|&(code, _)| code != DEFINE_SHAPE_3)
                .map(|(code, body)| (code, body.to_vec()))
                .collect::<Vec<_>>()
        };
        assert_eq!(others(&redrawn), others(&original));
    }

    #[test]
    fn a_movie_with_few_known_icons_is_not_the_icon_movie() {
        // 19 known numbers, the face buttons among them.
        let mut icons = known_icons();
        icons.retain(|&(number, _)| number >= 21);
        icons.truncate(19);
        icons.push((3, vec![1, 2]));

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
        assert_eq!(key_caps(b"GFX", &square), Err(Refusal::NotIconMovie));
    }

    #[test]
    fn a_movie_with_few_icons_of_two_shapes_is_not_the_icon_movie() {
        // Every number is known, but each icon is a single shape.
        let icons: Vec<(u32, Vec<u16>)> = known_icons()
            .into_iter()
            .map(|(number, shapes)| (number, shapes[..1].to_vec()))
            .collect();

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
    }

    #[test]
    fn a_movie_with_a_button_leaves_its_icons_alone() {
        // A button's records name characters too.
        let button = tag(34, &[1, 0, 0, 0, 0, 0]);
        let movie = with_first_tag(&icon_movie(&known_icons()), &button);

        assert_eq!(key_caps(&movie, &square), Err(Refusal::Unreadable));
    }

    #[test]
    fn a_movie_without_the_face_buttons_is_not_the_icon_movie() {
        let mut icons = known_icons();
        icons.retain(|&(number, _)| number != 33);

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
    }

    #[test]
    fn a_movie_where_no_icon_can_be_drawn_is_left_alone() {
        assert_eq!(
            key_caps(&icon_movie(&known_icons()), &|_| None),
            Err(Refusal::NothingDrawn)
        );
    }

    #[test]
    fn many_classes_and_sprites_are_looked_up_once_each() {
        // Classes that each named every sprite would take minutes here.
        let mut parts = parts(&known_icons());
        for id in 1..=59_999u16 {
            parts.classes.push((id, "extra_4".to_owned()));
            parts.sprites.push((id, Vec::new()));
        }

        let movie = parts.movie();

        let started = Instant::now();
        let redrawn = key_caps(&movie, &square);

        assert!(redrawn.is_ok());
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn an_icon_that_shares_a_shape_with_any_sprite_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // A sprite with no class draws icon 4's back shape too.
        parts.sprites.push((100, vec![place(1, 400)]));

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_placing_something_other_than_a_shape_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // Icon 4's label is no shape of the movie.
        parts.shapes.retain(|&shape| shape != 401);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_whose_shape_is_defined_twice_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        parts.shapes.push(400);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_with_a_mask_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        parts.sprites[0].1[2] = mask(3, 402);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn the_back_shape_is_found_by_depth_not_by_tag_order_or_id() {
        let icons = known_icons();
        let mut parts = parts(&icons);
        // Every icon places its shapes in id order, at depths 3, 2 and 1.
        for ((_, own), (_, shapes)) in parts.sprites.iter_mut().zip(&icons) {
            *own = (1..=3)
                .rev()
                .zip(shapes)
                .map(|(depth, &shape)| place(depth, shape))
                .collect();
        }

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        for (id, body) in shape_bodies(&redrawn) {
            match id % 100 {
                2 => assert_eq!(fill(body), WHITE_FILL, "{id}"),
                1 => assert_eq!(fill(body), BLACK_FILL, "{id}"),
                _ => assert_eq!(body.len(), 13, "{id}"),
            }
        }
    }

    #[test]
    fn an_icon_that_changes_over_frames_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // Icon 4 places its last shape in a second frame.
        parts.sprites[0].1.insert(2, tag(SHOW_FRAME, &[]));

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn a_placement_that_cannot_be_read_leaves_the_movie_alone() {
        let mut parts = parts(&known_icons());
        parts
            .sprites
            .push((100, vec![tag(PLACE_OBJECT_3, &[0, 0, 1, 0])]));

        assert_eq!(key_caps(&parts.movie(), &square), Err(Refusal::Unreadable));
    }

    #[test]
    fn a_second_icon_with_a_number_keeps_its_picture() {
        let mut icons = known_icons();
        icons.push((30, vec![1, 2]));

        let redrawn = key_caps(&icon_movie(&icons), &square).unwrap();

        redrawn_only(&redrawn, |id| id >= 100);
    }

    #[test]
    fn an_icon_whose_key_has_no_glyph_keeps_its_picture() {
        let no_arrows = |character: char| {
            if ('\u{2190}'..='\u{2193}').contains(&character) {
                None
            } else {
                square(character)
            }
        };

        let redrawn = key_caps(&icon_movie(&known_icons()), &no_arrows).unwrap();

        // Icons 4 to 11 are the direction pad's, on the arrow keys.
        redrawn_only(&redrawn, |id| !(4..=11).contains(&(id / 100)));
    }

    #[test]
    fn the_enter_key_labels_the_a_button_and_backspace_the_b_button() {
        let only = |wanted: char| {
            move |character: char| {
                if character == wanted {
                    square(character)
                } else {
                    None
                }
            }
        };

        let enter = key_caps(&icon_movie(&known_icons()), &only('\u{21B5}')).unwrap();
        let backspace = key_caps(&icon_movie(&known_icons()), &only('\u{232B}')).unwrap();

        redrawn_only(&enter, |id| id / 100 == 30);
        redrawn_only(&backspace, |id| id / 100 == 31);
        assert_eq!(key_label(VK_RETURN), Some("\u{21B5}"));
        assert_eq!(key_label(VK_BACK), Some("\u{232B}"));
        assert_eq!(controls(30), Some(&[PadControl::A][..]));
        assert_eq!(controls(31), Some(&[PadControl::B][..]));
    }

    #[test]
    fn each_character_is_asked_for_once() {
        let asked = Cell::new(0);
        let counting = |character| {
            asked.set(asked.get() + 1);
            square(character)
        };

        key_caps(&icon_movie(&known_icons()), &counting).unwrap();

        // Arrows 4, letters 16, "Esc" and "Tab" 5 more, Enter and Backspace 2.
        assert_eq!(asked.get(), 27);
    }

    #[test]
    fn every_key_of_the_stand_in_pad_has_a_label() {
        for control in ICONS.iter().flat_map(|(_, controls)| controls.iter()) {
            assert!(key_label(fallback_key(*control)).is_some(), "{control:?}");
        }
        assert_eq!(key_label(0x1B), Some("Esc"));
        assert_eq!(key_label(b'Q'), Some("Q"));
        assert_eq!(key_label(0x70), Some("F1"));
        assert_eq!(key_label(0xFF), None);
    }

    #[test]
    fn bound_keys_name_each_control_by_its_first_key_with_a_label() {
        use super::labels_for;
        let bound = vec![
            (PadControl::A, vec![0x0E, 0x10, 0x0D]),
            (PadControl::RightTrigger, vec![0x01]),
            (PadControl::X, vec![0x20]),
            (PadControl::Y, vec![b'5']),
            (PadControl::RightStickUp, vec![b'I']),
            (PadControl::RightStickDown, vec![b'K']),
            (PadControl::RightStickLeft, vec![b'J']),
            (PadControl::RightStickRight, vec![b'L']),
        ];
        assert_eq!(
            labels_for(Some(&bound), &[PadControl::A]),
            Some(vec!["Shift"])
        );
        assert_eq!(
            labels_for(Some(&bound), &[PadControl::RightTrigger]),
            Some(vec!["LMB"])
        );
        assert_eq!(
            labels_for(Some(&bound), &[PadControl::X, PadControl::Y]),
            Some(vec!["Space", "5"])
        );

        assert_eq!(
            labels_for(
                Some(&bound),
                &[
                    PadControl::RightStickUp,
                    PadControl::RightStickDown,
                    PadControl::RightStickLeft,
                    PadControl::RightStickRight,
                ],
            ),
            Some(vec!["I", "K", "J", "L"]),
        );
        // The stick itself has no keyboard key; keep its gamepad picture.
        assert_eq!(labels_for(Some(&bound), &[PadControl::RightStick]), None);
        // Without bindings, the stand-in pad's keys.
        assert_eq!(labels_for(None, &[PadControl::A]), Some(vec!["\u{21B5}"]));
    }

    fn line(x: i32, y: i32) -> Edge {
        Edge::Line(Point { x, y })
    }

    #[test]
    fn one_character_is_centred_at_the_tallest_size() {
        // Half an em drawn 640 twips tall, around the middle of a 1280-twip
        // cell.
        assert_eq!(
            label(&["A"], &squares("A")),
            Some(vec![Contour {
                start: Point { x: 320, y: 960 },
                edges: vec![
                    line(320, 320),
                    line(960, 320),
                    line(960, 960),
                    line(320, 960)
                ],
            }])
        );
    }

    #[test]
    fn four_keys_are_set_in_two_rows_inside_the_margin() {
        let contours = label(&["A", "B", "C", "D"], &squares("ABCD")).unwrap();

        // 1.55 ems of height fill the 780 twips between the margins.
        let starts: Vec<Point> = contours.iter().map(|contour| contour.start).collect();
        assert_eq!(
            starts,
            [
                Point { x: 363, y: 502 },
                Point { x: 665, y: 502 },
                Point { x: 363, y: 1030 },
                Point { x: 665, y: 1030 },
            ]
        );
        assert_eq!(
            contours[0].edges,
            [
                line(363, 250),
                line(615, 250),
                line(615, 502),
                line(363, 502)
            ]
        );
    }

    #[test]
    fn two_keys_of_four_characters_stay_in_one_row() {
        let contours = label(&["Esc", "\u{21B5}"], &squares("Esc\u{21B5}")).unwrap();

        assert_eq!(contours.len(), 4);
        assert!(
            contours
                .iter()
                .all(|contour| contour.start.y == contours[0].start.y)
        );
    }

    #[test]
    fn a_label_with_a_character_without_a_glyph_is_not_drawn() {
        assert_eq!(label(&["A", "B"], &squares("A")), None);
        assert_eq!(label(&[], &squares("A")), None);
    }

    #[test]
    fn a_class_name_gives_the_number_after_its_last_underscore() {
        assert_eq!(icon_number(b"icon_12"), Some(12));
        assert_eq!(icon_number(b"a_b_7"), Some(7));
        assert_eq!(icon_number(b"7"), None);
        assert_eq!(icon_number(b"icon_"), None);
        assert_eq!(icon_number(b"icon_1a"), None);
        assert_eq!(icon_number(b""), None);
        assert_eq!(icon_number(b"icon_99999999999"), None);
    }

    #[test]
    fn original_asset_linkage_gets_live_classes_and_stock_fallback_geometry() {
        use super::fixtures::tag;
        use super::{Abc, ICON_CLASS, Style, icon_class, live_classes, with_alternates};
        use larp_formats::gfx::Movie;
        let mut own = super::playstation::tests::title_like();
        let mut original_abc = Abc::new();
        original_abc
            .sprite_asset(&icon_class(b"platform_xbsx", 30))
            .unwrap();
        // Put a real original class definition into the fixture.
        own.truncate(own.len() - tag(0, &[]).len());
        own.extend(tag(82, &original_abc.do_abc().unwrap()));
        own.extend(tag(0, &[]));
        let len = own.len() as u32;
        own[4..8].copy_from_slice(&len.to_le_bytes());
        let keys = Style::KeyCaps.redraw(&own, &square).unwrap();
        let ps = Style::PlayStation.redraw(&own, &square).unwrap();
        let looks = [
            (None, own.as_slice()),
            (Some(Style::KeyCaps), &keys),
            (Some(Style::PlayStation), &ps),
        ];
        let (combined, exported) = with_alternates(&own, &looks, true, &[]).unwrap();
        let movie = Movie::parse(&combined).unwrap();
        let original = Movie::parse(&own).unwrap();
        assert!(exported.iter().all(|look| look.numbers.has(30)));
        assert!(
            combined
                .windows(b"LarpStored_Main_Button_30".len())
                .any(|s| s == b"LarpStored_Main_Button_30"),
            "old AS3 definition moved aside"
        );
        for (id, class) in original.classes().unwrap() {
            assert!(
                movie.classes().unwrap().contains(&(id, class)),
                "existing linkage and character ids retained"
            );
        }
        for id in [3000, 3001, 3002] {
            assert_eq!(
                movie.shape_look(id),
                original.shape_look(id),
                "non-AS3 consumers retain Xbox, not keyboard shapes"
            );
        }
        assert_ne!(
            movie.shape_look(3000),
            Movie::parse(&keys).unwrap().shape_look(3000)
        );

        // The replacement definitions include both dynamic-lookup and
        // original-linkage classes, sharing the same three-style base.
        let classes = super::LOOKS.map(|style| icon_class(super::alternate_platform(style), 30));
        let mut abc = Abc::new();
        live_classes(
            &mut abc,
            &[(30, classes)],
            &[(30, [ICON_CLASS, b"30"].concat())],
        )
        .unwrap();
        let body = abc.do_abc().unwrap();
        for word in [
            b"platform_xbsx.input_icons".as_slice(),
            b"platform_live.input_icons",
            b"removeChildren",
            b"enterFrame",
            b"larp_look.Current",
            b"larpLook2",
        ] {
            assert!(
                body.windows(word.len()).any(|s| s == word),
                "missing {}",
                String::from_utf8_lossy(word)
            );
        }
    }

    #[test]
    fn the_served_icon_movie_exports_every_look_under_its_own_classes() {
        use larp_formats::gfx::{Change, Movie};

        use super::playstation::tests::title_like;
        use super::{ICON_CLASS, Style, alternate_platform, with_alternates};

        let own = title_like();
        let keys = Style::KeyCaps.redraw(&own, &square).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];

        let (combined, exported) = with_alternates(&keys, &looks, false, &[]).unwrap();

        let movie = Movie::parse(&combined).expect("a whole movie, its length in its header");
        let classes = movie.classes().unwrap();
        let sprites = movie.sprites().unwrap();
        let counts = movie.shape_counts();
        for look in &exported {
            assert!(look.numbers.count() >= 20, "{look:?}");
            for number in look.numbers.iter() {
                let mut name = alternate_platform(look.style).to_vec();
                name.extend(&ICON_CLASS[b"platform_xbsx".len()..]);
                name.extend(number.to_string().bytes());
                let (sprite, _) = classes.iter().find(|(_, class)| *class == name.as_slice()).unwrap();
                // A sprite of its own, placing shapes of its own.
                let sprite = sprites.iter().find(|s| s.id == *sprite).unwrap();
                for placement in &sprite.placements {
                    if let Change::Place(shape) = placement.change {
                        assert_eq!(counts.get(&shape), Some(&1), "{name:?}");
                    }
                }
            }
        }
        // The title's own classes are kept, showing the base look.
        let base = Movie::parse(&keys).unwrap();
        for (id, class) in base.classes().unwrap() {
            assert!(classes.contains(&(id, class)));
        }
        assert_eq!(exported.iter().map(|look| look.style).collect::<Vec<_>>(), [None, Some(Style::KeyCaps)]);
    }

    #[test]
    fn a_context_icon_is_drawn_with_its_keys_and_shows_the_title_icon_in_other_looks() {
        use larp_core::pad::{PadControl, VK_RETURN};
        use larp_formats::gfx::{Change, Movie};

        use super::playstation::tests::title_like;
        use super::{
            Context, FIRST_CONTEXT_ICON, ICON_CLASS, LOOKS, Style, alternate_platform, icon_class,
            icon_sprite, key_caps_planned, live_looks, with_alternates, with_context_icons,
        };

        let own = title_like();
        let play: Vec<(PadControl, Vec<u8>)> = vec![(PadControl::A, vec![0x10]), (PadControl::B, vec![b'R'])];
        let menu: Vec<(PadControl, Vec<u8>)> = vec![(PadControl::A, vec![VK_RETURN]), (PadControl::B, vec![b'R'])];
        let contexts = [(Context(1), false, menu.clone())];
        let (drawn, plan) = key_caps_planned(&own, &square, Some(&play), Some(&contexts)).unwrap();
        let plan = plan.unwrap();
        let number = plan.shown(Context(1), 30);
        assert_eq!(number, FIRST_CONTEXT_ICON, "A gets the first context icon");
        assert_eq!(plan.shown(Context(1), 31), 31, "B keeps R");

        // The movie gains the icon under the title's class name, drawn as
        // the menu's keys draw A, not as play's.
        let with = with_context_icons(&own, &drawn, &plan, &square, &contexts).unwrap();
        let (in_menu, _) = key_caps_planned(&own, &square, Some(&menu), None).unwrap();
        let looks_of = |bytes: &[u8], number: u32| {
            let movie = Movie::parse(bytes).unwrap();
            let sprite = icon_sprite(&movie, number).unwrap();
            let sprite = movie.sprites().unwrap().into_iter().find(|s| s.id == sprite).unwrap();
            sprite
                .placements
                .iter()
                .filter_map(|placement| match placement.change {
                    Change::Place(shape) => Some(movie.shape_look(shape).unwrap()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(looks_of(&with, number), looks_of(&in_menu, 30));
        assert_ne!(looks_of(&with, number), looks_of(&drawn, 30));
        // The title's own icons are as play draws them.
        assert_eq!(looks_of(&with, 30), looks_of(&drawn, 30));
        let classes = Movie::parse(&with).unwrap().classes().unwrap().len();
        assert_eq!(classes, Movie::parse(&drawn).unwrap().classes().unwrap().len() + 1);

        // Served with the title's own look: key caps export the context icon,
        // and its live class shows A's picture in the title's look.
        let stands_for = plan.stands_for();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &with)];
        let (_, exported) = with_alternates(&with, &looks, false, &stands_for).unwrap();
        assert!(exported[1].numbers.has(number));
        assert!(!exported[0].numbers.has(number));
        let live = live_looks(&exported, &stands_for);
        let (_, classes) = live.iter().find(|(n, _)| *n == number).unwrap();
        for (look, class) in LOOKS.iter().zip(classes) {
            let expected = match look {
                Some(Style::KeyCaps) => icon_class(alternate_platform(Some(Style::KeyCaps)), number),
                None => icon_class(alternate_platform(None), 30),
                // No PlayStation look served here: the first look that has it.
                Some(Style::PlayStation) => icon_class(alternate_platform(Some(Style::KeyCaps)), number),
            };
            assert_eq!(class, &expected, "{look:?}");
        }
        let _ = ICON_CLASS;
    }

}
