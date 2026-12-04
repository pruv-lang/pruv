// LMAP-CE hand Rust: Lair cabeafa5 src/logic/terminal-settings.ts (the whole file): TERMINAL_SETTINGS_KEY,
// TERMINAL_SETTINGS_DEFAULTS, TERMINAL_FONT_SIZE_MIN / MAX, validTerminalFontSize, LEGACY_STYLE and
// readTerminalSettings. Constants are fns (LMAPAL-G2), one per default field. The host passes `saved` as a
// HashMap<String, Field> (LG-16 / R-6f-17): a missing key is an absent field, and a Field carries the value's kind code
// and the value. readTerminalSettings returns one TerminalSettings record. LEGACY_STYLE is a fixed table compared
// directly.
#![allow(unused_variables)]
use std::collections::HashMap;

// kind codes the host passes for a `saved` field (and for validTerminalFontSize's value)
const UNDEFINED: i64 = 0;
const STRING: i64 = 1;
const INTEGER: i64 = 2;
const BOOLEAN: i64 = 3;

// one `saved` field: its kind code and the value the kind carries (text for 1, num for 2, flag for 3)
pub struct Field { pub kind: i64, pub text: String, pub num: i64, pub flag: bool }

// TERMINAL_SETTINGS_KEY (l2)
pub fn terminal_settings_key() -> String {
    "lair-next.terminal.v1".to_string()
}

// TERMINAL_SETTINGS_DEFAULTS.shellId (l4)
pub fn default_shell_id() -> String {
    String::new()
}

// TERMINAL_SETTINGS_DEFAULTS.fontSize (l4)
pub fn default_font_size() -> i64 {
    13
}

// TERMINAL_SETTINGS_DEFAULTS.composer (l4)
pub fn default_composer() -> bool {
    true
}

// TERMINAL_SETTINGS_DEFAULTS.look (l4)
pub fn default_look() -> String {
    "lair".to_string()
}

// TERMINAL_SETTINGS_DEFAULTS.theme (l4)
pub fn default_theme() -> String {
    "auto".to_string()
}

// TERMINAL_FONT_SIZE_MIN (l6)
pub fn terminal_font_size_min() -> i64 {
    10
}

// TERMINAL_FONT_SIZE_MAX (l7)
pub fn terminal_font_size_max() -> i64 {
    24
}

// validTerminalFontSize (l10): an integer number in 10..=24
pub fn valid_terminal_font_size(kind: i64, value: i64) -> bool {
    kind == INTEGER && value >= terminal_font_size_min() && value <= terminal_font_size_max()
}

// LEGACY_STYLE key (l15): the entry's index, -1 when the style is not a key
fn legacy_style(style: &str) -> i64 {
    if style == "lair" {
        0
    } else if style == "editor" {
        1
    } else if style == "card" {
        2
    } else if style == "minimal" {
        3
    } else if style == "campbell" {
        4
    } else if style == "paper" {
        5
    } else if style == "d2coding" {
        6
    } else {
        -1
    }
}

// LEGACY_STYLE[style][0]
fn legacy_look(i: i64) -> String {
    if i == 0 {
        "lair".to_string()
    } else if i == 1 {
        "editor".to_string()
    } else if i == 2 || i == 5 {
        "card".to_string()
    } else if i == 3 {
        "minimal".to_string()
    } else if i == 4 {
        "wt".to_string()
    } else {
        "d2coding".to_string()
    }
}

// LEGACY_STYLE[style][1]
fn legacy_theme(i: i64) -> String {
    if i == 5 {
        "paper".to_string()
    } else {
        "auto".to_string()
    }
}

// l23 `legacy`: the LEGACY_STYLE index when look is undefined and style is a string key, else -1
fn legacy(look_kind: i64, style_kind: i64, style: &str) -> i64 {
    if look_kind == UNDEFINED && style_kind == STRING {
        legacy_style(style)
    } else {
        -1
    }
}

// `names.includes(t)`
fn includes(names: &[String], t: &str) -> bool {
    let mut i = 0;
    while i < names.len() {
        if names[i] == t {
            return true;
        }
        i += 1;
    }
    false
}

// readTerminalSettings(saved, looks, themes) (l21-31): the result object
pub struct TerminalSettings { pub shell_id: String, pub font_size: i64, pub composer: bool, pub look: String, pub theme: String }

// shellId (l25)
fn read_shell_id(saved: &HashMap<String, Field>) -> String {
    match saved.get("shellId") {
        Some(f) if f.kind == STRING => f.text.clone(),
        _ => String::new(),
    }
}

// fontSize (l26)
fn read_font_size(saved: &HashMap<String, Field>) -> i64 {
    match saved.get("fontSize") {
        Some(f) if valid_terminal_font_size(f.kind, f.num) => f.num,
        _ => 13,
    }
}

// composer (l27)
fn read_composer(saved: &HashMap<String, Field>) -> bool {
    match saved.get("composer") {
        Some(f) if f.kind == BOOLEAN => f.flag,
        _ => true,
    }
}

// l23 `legacy` over saved: look undefined (absent or set to undefined) and style a string
fn saved_legacy(saved: &HashMap<String, Field>) -> i64 {
    let look_kind = saved.get("look").map_or(UNDEFINED, |f| f.kind);
    match saved.get("style") {
        Some(f) => legacy(look_kind, f.kind, &f.text),
        None => -1,
    }
}

// look (l28)
fn read_look(saved: &HashMap<String, Field>, looks: &[String]) -> String {
    if let Some(f) = saved.get("look") {
        if f.kind == STRING && includes(looks, &f.text) {
            return f.text.clone();
        }
    }
    let l = saved_legacy(saved);
    if l >= 0 {
        return legacy_look(l);
    }
    "lair".to_string()
}

// theme (l29)
fn read_theme(saved: &HashMap<String, Field>, themes: &[String]) -> String {
    if let Some(f) = saved.get("theme") {
        if f.kind == STRING && includes(themes, &f.text) {
            return f.text.clone();
        }
    }
    let l = saved_legacy(saved);
    if l >= 0 {
        return legacy_theme(l);
    }
    "auto".to_string()
}

// readTerminalSettings (l21-31)
pub fn read_terminal_settings(saved: &HashMap<String, Field>, looks: &[String], themes: &[String]) -> TerminalSettings {
    TerminalSettings { shell_id: read_shell_id(saved), font_size: read_font_size(saved), composer: read_composer(saved),
                       look: read_look(saved, looks), theme: read_theme(saved, themes) }
}
