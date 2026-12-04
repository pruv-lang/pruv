// LMAP-CE hand Rust: Lair cabeafa5 src/logic/terminal-settings.ts (the whole file): TERMINAL_SETTINGS_KEY,
// TERMINAL_SETTINGS_DEFAULTS, TERMINAL_FONT_SIZE_MIN / MAX, validTerminalFontSize, LEGACY_STYLE and
// readTerminalSettings. Constants are fns (LMAPAL-G2), one per default field. The host reads `saved` per field (LG-16)
// and passes a kind code and a value for each; the result struct has `String` fields (LMAPAH-G1), so there is one
// reader per field, each taking the same params. LEGACY_STYLE is a fixed table compared directly.
#![allow(unused_variables)]

// kind codes the host passes for a `saved` field (and for validTerminalFontSize's value)
const UNDEFINED: i64 = 0;
const STRING: i64 = 1;
const INTEGER: i64 = 2;
const BOOLEAN: i64 = 3;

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

// readTerminalSettings(...).shellId (l25)
pub fn read_terminal_shell_id(shell_kind: i64, shell: &str, font_kind: i64, font: i64, composer_kind: i64, composer: bool,
                              look_kind: i64, look: &str, theme_kind: i64, theme: &str, style_kind: i64, style: &str,
                              looks: &[String], themes: &[String]) -> String {
    if shell_kind == STRING {
        return shell.to_string();
    }
    String::new()
}

// readTerminalSettings(...).fontSize (l26)
pub fn read_terminal_font_size(shell_kind: i64, shell: &str, font_kind: i64, font: i64, composer_kind: i64, composer: bool,
                               look_kind: i64, look: &str, theme_kind: i64, theme: &str, style_kind: i64, style: &str,
                               looks: &[String], themes: &[String]) -> i64 {
    if valid_terminal_font_size(font_kind, font) {
        return font;
    }
    13
}

// readTerminalSettings(...).composer (l27)
pub fn read_terminal_composer(shell_kind: i64, shell: &str, font_kind: i64, font: i64, composer_kind: i64, composer: bool,
                              look_kind: i64, look: &str, theme_kind: i64, theme: &str, style_kind: i64, style: &str,
                              looks: &[String], themes: &[String]) -> bool {
    if composer_kind == BOOLEAN {
        return composer;
    }
    true
}

// readTerminalSettings(...).look (l28)
pub fn read_terminal_look(shell_kind: i64, shell: &str, font_kind: i64, font: i64, composer_kind: i64, composer: bool,
                          look_kind: i64, look: &str, theme_kind: i64, theme: &str, style_kind: i64, style: &str,
                          looks: &[String], themes: &[String]) -> String {
    if look_kind == STRING && includes(looks, look) {
        return look.to_string();
    }
    let l = legacy(look_kind, style_kind, style);
    if l >= 0 {
        return legacy_look(l);
    }
    "lair".to_string()
}

// readTerminalSettings(...).theme (l29)
pub fn read_terminal_theme(shell_kind: i64, shell: &str, font_kind: i64, font: i64, composer_kind: i64, composer: bool,
                           look_kind: i64, look: &str, theme_kind: i64, theme: &str, style_kind: i64, style: &str,
                           looks: &[String], themes: &[String]) -> String {
    if theme_kind == STRING && includes(themes, theme) {
        return theme.to_string();
    }
    let l = legacy(look_kind, style_kind, style);
    if l >= 0 {
        return legacy_theme(l);
    }
    "auto".to_string()
}
