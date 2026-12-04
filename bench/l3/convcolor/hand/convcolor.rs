// LMAP-CC hand Rust: Lair cabeafa5 src/backend/conversation-color.ts (`isConversationColor` l8-10,
// `normalizeConversationColor` l13-17) and the constants of src/shared/conversation-color.ts (l5-37), written first.
// `unknown` arrives as (is_string, text): the host passes `typeof value === 'string'` and the text ('' otherwise). The
// value is UTF-8 and read as bytes: every name and the hex pattern are ASCII. The check compares the 25 names directly
// (fixed table, STRCOPY-F1); the list fns serve the exported constants. The fns are in the same order as root.pruv.
#![allow(dead_code)]

// ---------------------------------------------------------------- constants (src/shared/conversation-color.ts)
// CONVERSATION_COLORS (l5)
fn color_at(i: i64) -> &'static str {
    if i == 0 {
        return "red";
    } else if i == 1 {
        return "orange";
    } else if i == 2 {
        return "amber";
    } else if i == 3 {
        return "yellow";
    } else if i == 4 {
        return "lime";
    } else if i == 5 {
        return "green";
    } else if i == 6 {
        return "emerald";
    } else if i == 7 {
        return "teal";
    } else if i == 8 {
        return "sky";
    } else if i == 9 {
        return "blue";
    } else if i == 10 {
        return "indigo";
    } else if i == 11 {
        return "violet";
    } else if i == 12 {
        return "purple";
    } else if i == 13 {
        return "pink";
    } else if i == 14 {
        return "brown";
    }
    return "gray";
}

pub fn conversation_colors() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(16);
    let mut i: i64 = 0;
    while i < 16 {
        let name: &str = color_at(i);
        out.push(name.to_string());
        i = i + 1;
    }
    return out;
}

// CONVERSATION_LEGACY_COLORS (l9)
fn legacy_color_at(i: i64) -> &'static str {
    if i == 0 {
        return "sand";
    } else if i == 1 {
        return "moss";
    } else if i == 2 {
        return "slate";
    } else if i == 3 {
        return "lavender";
    } else if i == 4 {
        return "rose";
    } else if i == 5 {
        return "stone";
    } else if i == 6 {
        return "clay";
    } else if i == 7 {
        return "olive";
    }
    return "plum";
}

pub fn conversation_legacy_colors() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(9);
    let mut i: i64 = 0;
    while i < 9 {
        let name: &str = legacy_color_at(i);
        out.push(name.to_string());
        i = i + 1;
    }
    return out;
}

// DEFAULT_CONVERSATION_COLOR (l16)
pub fn default_conversation_color() -> String {
    return "blue".to_string();
}

// CONVERSATION_TAG_NAME_MAX (l25)
pub fn conversation_tag_name_max() -> i64 {
    return 24;
}

// CONVERSATION_TAG_MAX (l28)
pub fn conversation_tag_max() -> i64 {
    return 64;
}

// CONVERSATION_COLOR_STYLES (l31)
fn color_style_at(i: i64) -> &'static str {
    if i == 0 {
        return "header";
    } else if i == 1 {
        return "background";
    } else if i == 2 {
        return "accent";
    }
    return "gradient";
}

pub fn conversation_color_styles() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(4);
    let mut i: i64 = 0;
    while i < 4 {
        let name: &str = color_style_at(i);
        out.push(name.to_string());
        i = i + 1;
    }
    return out;
}

// CONVERSATION_COLOR_STRENGTHS (l35)
fn color_strength_at(i: i64) -> &'static str {
    if i == 0 {
        return "mild";
    } else if i == 1 {
        return "medium";
    }
    return "strong";
}

pub fn conversation_color_strengths() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(3);
    let mut i: i64 = 0;
    while i < 3 {
        let name: &str = color_strength_at(i);
        out.push(name.to_string());
        i = i + 1;
    }
    return out;
}

// DEFAULT_CONVERSATION_COLOR_STRENGTH (l37)
pub fn default_conversation_color_strength() -> String {
    return "medium".to_string();
}

// ---------------------------------------------------------------- isConversationColor (l8-10)
// `PRESETS.includes(value)`, the 16 names compared directly
fn is_preset(v: &str) -> bool {
    return v == "red" || v == "orange" || v == "amber" || v == "yellow" || v == "lime" || v == "green"
        || v == "emerald" || v == "teal" || v == "sky" || v == "blue" || v == "indigo" || v == "violet"
        || v == "purple" || v == "pink" || v == "brown" || v == "gray";
}

// `LEGACY.includes(value)`, the 9 names compared directly
fn is_legacy(v: &str) -> bool {
    return v == "sand" || v == "moss" || v == "slate" || v == "lavender" || v == "rose" || v == "stone"
        || v == "clay" || v == "olive" || v == "plum";
}

fn is_lower_hex_digit(b: u8) -> bool {
    return (b >= 48 && b <= 57) || (b >= 97 && b <= 102);
}

fn is_hex_digit(b: u8) -> bool {
    return (b >= 48 && b <= 57) || (b >= 97 && b <= 102) || (b >= 65 && b <= 70);
}

// CONVERSATION_HEX_PATTERN `/^#[0-9a-f]{6}$/` (no m flag: no trailing newline)
fn is_lower_hex_color(t: &[u8]) -> bool {
    if t.len() != 7 || t[0] != 35 {
        return false;
    }
    let mut k: usize = 1;
    while k < 7 {
        if !is_lower_hex_digit(t[k]) {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// `/^#[0-9a-fA-F]{6}$/`
fn is_hex_color(t: &[u8]) -> bool {
    if t.len() != 7 || t[0] != 35 {
        return false;
    }
    let mut k: usize = 1;
    while k < 7 {
        if !is_hex_digit(t[k]) {
            return false;
        }
        k = k + 1;
    }
    return true;
}

pub fn is_conversation_color(is_string: bool, value: &str) -> bool {
    return is_string && (is_preset(value) || is_legacy(value) || is_lower_hex_color(value.as_bytes()));
}

// ---------------------------------------------------------------- normalizeConversationColor (l13-17)
// `value.toLowerCase()` of a `#` + 6 hex value (ASCII only)
fn lower_hex(t: &[u8]) -> String {
    let mut out: String = String::with_capacity(7);
    let mut k: usize = 0;
    while k < t.len() {
        let mut b: u8 = t[k];
        if b >= 65 && b <= 90 {
            b = b + 32;
        }
        out.push(b as char);
        k = k + 1;
    }
    return out;
}

pub fn normalize_conversation_color(is_string: bool, value: &str) -> Option<String> {
    if !is_string {
        return None;
    }
    if is_hex_color(value.as_bytes()) {
        let lower: String = lower_hex(value.as_bytes());
        if is_conversation_color(true, &lower) {
            return Some(lower);
        }
        return None;
    }
    if is_conversation_color(true, value) {
        return Some(value.to_string());
    }
    return None;
}
