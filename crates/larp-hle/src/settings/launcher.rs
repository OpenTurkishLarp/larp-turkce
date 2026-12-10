//! For a launcher outside the game (`larp launcher-info`, `larp launcher-set`):
//! the F10 menu's tabs, sections and rows ([`super::look`]'s layout), each row
//! with its name and what it does in the menu's language, every value it
//! offers, the value kept now, when a change takes effect, and the value
//! recommended for this PC with its reason ([`super::recommend`]); and the
//! writing of a row's value to the file the menu keeps it in (`settings.ini`,
//! the menu's own file, `controls.ini`). So a launcher shows what F10 shows
//! and writes where F10 writes: the two never disagree, and a row added to
//! the menu shows in the launcher too.
//!
//! Rows the menu acts on rather than keeps (its look, export and import,
//! the recommendation dialog, the restart, the shader heap, the performance
//! profile and the panel shown now) are left out.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use larp_game::settings::{Page, SETTINGS, Setting, Target, When};

use super::extra::{self, STARTS, Store};
use super::look::{LAYOUT, UNTESTED_TABS, untested_tab};
use super::recommend::{self, Guard, Place};
use super::{display_choice, file, menu_path, menu_values, read_text, save};

/// Start rows the launcher leaves out: acted on, not kept.
const LEFT_OUT: &[&str] = &["panel_shown", "graphics_preset"];

fn t(key: &str) -> &str {
    larp_core::i18n::text(key)
}

/// `text` as a JSON string.
fn js(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One row as the launcher gets it.
struct Row {
    key: String,
    /// `setting` (settings.ini), `start` (the menu's file or controls.ini), `console`.
    kind: &'static str,
    label: String,
    about: String,
    /// `now`, `reset` (at once, the renderer made again) or `start` (at the next start).
    when: &'static str,
    values: Vec<(String, String)>,
    current: String,
    recommended: Option<(String, String)>,
    /// The variable that wins over the file, if any.
    env: Option<&'static str>,
}

impl Row {
    fn json(&self) -> String {
        let values: Vec<String> =
            self.values.iter().map(|(v, n)| format!("{{\"value\":{},\"name\":{}}}", js(v), js(n))).collect();
        let recommended = match &self.recommended {
            Some((v, why)) => format!("{{\"value\":{},\"why\":{}}}", js(v), js(why)),
            None => "null".to_owned(),
        };
        format!(
            "{{\"key\":{},\"kind\":{},\"label\":{},\"about\":{},\"when\":{},\"current\":{},\"env\":{},\"recommended\":{},\"values\":[{}]}}",
            js(&self.key),
            js(self.kind),
            js(&self.label),
            js(&self.about),
            js(self.when),
            js(&self.current),
            self.env.map_or_else(|| "null".to_owned(), js),
            recommended,
            values.join(",")
        )
    }
}

fn when_word(when: When) -> &'static str {
    match when {
        When::Now => "now",
        When::Reset => "reset",
        When::Start(_) => "start",
    }
}

/// The name of an option's `default`: the layer's value named, or the title's.
fn default_name(def: &Setting) -> String {
    match def.target.layer_default() {
        Some(ours) => {
            let shown = match def.target {
                Target::Upscaler | Target::FrameGenerator => t("menu.default.dlss_or_fsr").to_owned(),
                _ => display_choice(def.target, ours),
            };
            format!("{} ({shown})", t("menu.value.default"))
        }
        None => t("menu.value.title").to_owned(),
    }
}

/// The recommended value of `key` in `place` and its reason, when the
/// recommendation for this PC has one that applies to what is kept now, or
/// what is kept now is that value (a line offered only while the option is
/// at its default still names the value it would set).
fn recommended(lines: &[recommend::Line], place: Place, key: &str, current: &str) -> Option<(String, String)> {
    let line = lines.iter().find(|l| l.place == place && l.key == key)?;
    let now = if current.trim().is_empty() { "default" } else { current.trim() };
    let applies = match line.guard {
        Guard::Always => true,
        Guard::AboveMb(mb) => now.parse::<u64>().is_ok_and(|n| n > mb),
        Guard::Is(v) => now.eq_ignore_ascii_case(v),
    };
    (applies || now.eq_ignore_ascii_case(line.value)).then(|| (line.value.to_owned(), t(line.why).to_owned()))
}

fn setting_row(def: &Setting, kept: &BTreeMap<String, String>, lines: &[recommend::Line]) -> Row {
    let current = kept.get(def.key).cloned().unwrap_or_else(|| "default".to_owned());
    let mut values = vec![("default".to_owned(), default_name(def))];
    values.extend(def.choices.iter().map(|c| (c.text.to_owned(), display_choice(def.target, c.text))));
    let label_key = format!("setting.{}.label", def.key);
    let about_key = format!("setting.{}.about", def.key);
    let label = larp_core::i18n::lookup(&label_key).unwrap_or(def.label).to_owned();
    let about = larp_core::i18n::lookup(&about_key).unwrap_or(def.about).to_owned();
    Row {
        key: def.key.to_owned(),
        kind: "setting",
        label,
        about,
        when: when_word(def.when),
        recommended: recommended(lines, Place::Settings, def.key, &current),
        current,
        values,
        env: def.env,
    }
}

fn start_row(i: usize, menu: &BTreeMap<String, String>, lines: &[recommend::Line]) -> Row {
    let o = &STARTS[i];
    // A `controls.ini` row as the mouse layer's live store reads it, as F10 shows it.
    let kept = match o.store {
        Store::Menu => menu.get(o.key).cloned(),
        Store::Controls => Some(o.values[extra::current_controls_index(o)].0.to_owned()),
    };
    let current = kept
        .filter(|k| o.values.iter().any(|(v, _)| v == k))
        .unwrap_or_else(|| o.values[extra::default_of(o)].0.to_owned());
    let place = match o.store {
        Store::Menu => Some(Place::Menu),
        Store::Controls => None,
    };
    Row {
        key: o.key.to_owned(),
        kind: "start",
        label: t(&format!("look.start.{}.label", o.key)).to_owned(),
        about: t(&format!("look.start.{}.about", o.key)).to_owned(),
        when: "start",
        recommended: place.and_then(|p| recommended(lines, p, o.key, &current)),
        values: o.values.iter().map(|(v, n)| ((*v).to_owned(), extra::name(n).to_owned())).collect(),
        current,
        env: o.first.filter(|f| !f.starts_with("--")),
    }
}

fn console_row(menu: &BTreeMap<String, String>, lines: &[recommend::Line]) -> Row {
    let current = menu.get("console").cloned().unwrap_or_else(|| "series-x".to_owned());
    Row {
        key: "console".to_owned(),
        kind: "console",
        label: t("look.console.label").to_owned(),
        about: t("look.console.about").to_owned(),
        when: "start",
        recommended: recommended(lines, Place::Menu, "console", &current),
        values: vec![
            ("series-x".to_owned(), "Xbox Series X".to_owned()),
            ("series-s".to_owned(), "Xbox Series S".to_owned()),
        ],
        current,
        env: None,
    }
}

/// The F10 menu's tabs as JSON for a launcher, with the values kept in the
/// files beside `settings` (the title's `settings.ini`) and `controls.ini`
/// (`LARP_CONTROLS_INI`, else where the layer looks for it), read and
/// written through the mouse layer's live store as F10 does.
pub fn info_json(settings: &Path) -> String {
    let text = read_text(settings).unwrap_or_else(|_| file::default_text());
    let parsed = file::File::parse(&text);
    let kept: BTreeMap<String, String> = parsed.entries().map(|e| (e.key.to_owned(), e.value.to_owned())).collect();
    let menu = menu_values(settings);
    let hw = recommend::hardware();
    let lines = recommend::propose(hw, None).lines;
    let setting = |key: &str| SETTINGS.iter().find(|s| s.key == key);

    let mut tabs = Vec::new();
    for (name, sections) in LAYOUT {
        let mut out = Vec::new();
        for (title, keys) in *sections {
            let rows: Vec<String> = keys
                .iter()
                .filter_map(|&k| {
                    if k == "*console" {
                        return Some(console_row(&menu, &lines).json());
                    }
                    if let Some(start) = k.strip_prefix('+') {
                        if LEFT_OUT.contains(&start) {
                            return None;
                        }
                        return extra::start(start).map(|i| start_row(i, &menu, &lines).json());
                    }
                    if k.starts_with('*') {
                        return None;
                    }
                    setting(k).map(|def| setting_row(def, &kept, &lines).json())
                })
                .collect();
            if !rows.is_empty() {
                out.push(format!("{{\"title\":{},\"rows\":[{}]}}", js(t(title)), rows.join(",")));
            }
        }
        tabs.push(format!("{{\"name\":{},\"untested\":false,\"sections\":[{}]}}", js(t(name)), out.join(",")));
    }
    for (n, name) in UNTESTED_TABS.iter().enumerate() {
        let rows: Vec<String> = SETTINGS
            .iter()
            .filter(|def| def.page == Page::Untested && untested_tab(def.key) == n)
            .map(|def| setting_row(def, &kept, &lines).json())
            .collect();
        if !rows.is_empty() {
            tabs.push(format!(
                "{{\"name\":{},\"untested\":true,\"sections\":[{{\"title\":{},\"rows\":[{}]}}]}}",
                js(t(name)),
                js(t("look.section.untested")),
                rows.join(",")
            ));
        }
    }
    format!(
        "{{\"hardware\":{},\"settings\":{},\"tabs\":[{}]}}",
        js(&recommend::hardware_line(hw)),
        js(&settings.display().to_string()),
        tabs.join(",")
    )
}

/// Writes `pairs` (key, value) where the menu keeps each: an option of
/// `settings.ini`, the console or a start option of the menu's file, or a
/// line of `controls.ini`. Every value must be one the row offers (`default`
/// for an option of `settings.ini`); nothing is written when one is not. The
/// number of values written.
pub fn set_values(settings: &Path, pairs: &[(String, String)]) -> Result<usize, String> {
    let text = match read_text(settings) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => file::default_text(),
        Err(e) => return Err(format!("{}: {e}", settings.display())),
    };
    let mut parsed = file::File::parse(&text);
    let mut menu = menu_values(settings);
    let mut controls: Vec<(&'static str, String)> = Vec::new();
    let (mut file_changed, mut menu_changed) = (false, false);
    for (key, value) in pairs {
        if key == "console" {
            if value != "series-x" && value != "series-s" {
                return Err(format!("console: series-x or series-s, not {value}"));
            }
            menu.insert("console".to_owned(), value.clone());
            menu_changed = true;
        } else if let Some(def) = SETTINGS.iter().find(|s| s.key == key) {
            if value != "default" && !def.choices.iter().any(|c| c.text == value) {
                return Err(format!("{key}: {value} is not one of its values"));
            }
            parsed.set(def.key, value, def.page);
            file_changed = true;
        } else if let Some(o) = extra::start(key).map(|i| &STARTS[i]).filter(|o| !LEFT_OUT.contains(&o.key)) {
            if !o.values.iter().any(|(v, _)| v == value) {
                return Err(format!("{key}: {value} is not one of its values"));
            }
            match o.store {
                Store::Menu if value.is_empty() => {
                    menu.remove(o.key);
                    menu_changed = true;
                }
                Store::Menu => {
                    menu.insert(o.key.to_owned(), value.clone());
                    menu_changed = true;
                }
                Store::Controls => controls.push((o.key, value.clone())),
            }
        } else {
            return Err(format!("{key}: no such row in the menu"));
        }
    }
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if file_changed {
        save(settings, &parsed.text()).map_err(|e| format!("{}: {e}", settings.display()))?;
    }
    if menu_changed {
        let text: String = menu.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
        save(&menu_path(settings), &text).map_err(|e| format!("{}: {e}", menu_path(settings).display()))?;
    }
    for (key, value) in &controls {
        extra::set_controls(key, value).map_err(|e| format!("controls.ini {key}: {e}"))?;
    }
    Ok(pairs.len())
}

#[cfg(test)]
mod tests {
    use super::{info_json, js, set_values};

    #[test]
    fn json_strings_escape_quotes_backslashes_and_controls() {
        assert_eq!(js("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
    }

    /// The launcher gets every tab of the menu, and a value it writes is
    /// the one it reads back, where the menu keeps it.
    #[test]
    fn a_value_written_is_read_back_and_a_wrong_one_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("larp-launcher-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("settings.ini");
        let info = info_json(&settings);
        assert!(info.contains("\"key\":\"resolution\""), "{info}");
        assert!(info.contains("\"key\":\"console\""));
        assert!(info.contains("\"untested\":true"));
        let pairs = |list: &[(&str, &str)]| list.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect::<Vec<_>>();
        assert_eq!(set_values(&settings, &pairs(&[("resolution", "1280x720"), ("console", "series-s"), ("frame_rate", "60")])), Ok(3));
        let info = info_json(&settings);
        assert!(info.contains("\"key\":\"resolution\",\"kind\":\"setting\""));
        let row = |key: &str| {
            let at = info.find(&format!("\"key\":\"{key}\"")).unwrap();
            info[at..].split("\"values\"").next().unwrap().to_owned()
        };
        assert!(row("resolution").contains("\"current\":\"1280x720\""), "{}", row("resolution"));
        assert!(row("console").contains("\"current\":\"series-s\""));
        assert!(row("frame_rate").contains("\"current\":\"60\""));
        assert!(set_values(&settings, &pairs(&[("frame_rate", "61")])).is_err());
        assert!(set_values(&settings, &pairs(&[("no_such_row", "1")])).is_err());
        assert!(row("frame_rate").contains("\"current\":\"60\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
