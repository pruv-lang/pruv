// Input decisions pinned to Lair b7af0679.

pub struct Tag {
    pub code: i64,
    pub start: usize,
    pub end: usize,
}

fn str_len(s: &str) -> i64 { s.len() as i64 }
fn byte(s: &str, i: usize) -> u8 { s.as_bytes()[i] }

pub fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }
pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}
pub fn id_ok(s: &str) -> bool {
    if str_len(s) != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: i64) -> bool {
    let n: i64 = str_len(s);
    if n <= max { return true; }
    if max < 0 { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n as usize {
        let w: i64 = width(byte(s, i));
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

fn string_eq(a: &str, b: &str) -> bool { return a == b; }

fn engine_ok(s: &str) -> bool {
    return string_eq(s, "codex")
        || string_eq(s, "claude")
        || string_eq(s, "agy")
        || string_eq(s, "grok")
        || string_eq(s, "opencode")
        || string_eq(s, "kiro")
        || string_eq(s, "qwen")
        || string_eq(s, "gemini")
        || string_eq(s, "copilot")
        || string_eq(s, "cursor");
}

fn risk_ok(s: &str) -> bool {
    return string_eq(s, "payment")
        || string_eq(s, "delete")
        || string_eq(s, "send")
        || string_eq(s, "account")
        || string_eq(s, "submit")
        || string_eq(s, "unknown")
        || string_eq(s, "credential")
        || string_eq(s, "upload");
}

fn mode_ok(s: &str) -> bool {
    return string_eq(s, "ask")
        || string_eq(s, "site")
        || string_eq(s, "allow");
}

fn path_cap() -> i64 { return 4096; }
fn attachments_cap() -> i64 { return 16; }
fn panes_cap() -> i64 { return 16; }
fn tag_cap() -> i64 { return 24; }
fn origin_cap() -> i64 { return 300; }
fn opaque_cap() -> i64 { return 200; }
fn model_cap() -> usize { return 128; }

fn path_ok(s: &str, fact: i64) -> bool {
    return fact == 6 && utf16_fits(s, path_cap());
}
fn opaque_id(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, opaque_cap());
}
fn scope_ok(s: &str) -> bool {
    return string_eq(s, "reply") || string_eq(s, "selection");
}
fn always_ask(_risk: &str) -> bool { return false; }

// Look ahead only within the borrowed string. Zero is not a UTF-8 continuation byte.
fn peek(s: &str, i: usize, offset: usize) -> u8 {
    if i < s.len() && offset < s.len() - i { return s.as_bytes()[i + offset]; }
    return 0;
}

fn js_space(s: &str, i: usize) -> usize {
    let a: u8 = peek(s, i, 0);
    if (a >= 9 && a <= 13) || a == 32 { return 1; }
    let b: u8 = peek(s, i, 1);
    if a == 194 && b == 160 { return 2; }
    let c: u8 = peek(s, i, 2);
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191) { return 3; }
    return 0;
}

fn control(s: &str, i: usize, a: u8) -> bool {
    let b: u8 = peek(s, i, 1);
    return a < 32 || a == 127 || (a == 194 && b >= 128 && b <= 159)
        || (a == 226 && b == 128 && (peek(s, i, 2) == 168 || peek(s, i, 2) == 169));
}

pub fn tag_name_clean(s: &str) -> Tag {
    let n: usize = s.len();
    let mut i: usize = 0;
    let mut start: usize = 0;
    let mut end: usize = 0;
    let mut span: i64 = 0;
    let mut pending: i64 = 0;
    let mut skip: usize = 0;
    while i < n {
        if skip > 0 {
            skip = skip - 1;
        } else {
            let a: u8 = s.as_bytes()[i];
            if control(s, i, a) { return Tag { code: 20, start: 0, end: 0 }; }
            let space: usize = js_space(s, i);
            if space > 0 {
                skip = space - 1;
                if end > 0 && pending <= tag_cap() { pending = pending + 1; }
            } else {
                if end == 0 { start = i; }
                let units: i64 = width(a);
                span = span + pending + units;
                if span > tag_cap() { return Tag { code: 20, start: 0, end: 0 }; }
                pending = 0;
                end = i + 1;
            }
        }
        i = i + 1;
    }
    if end == 0 { return Tag { code: 20, start: 0, end: 0 }; }
    return Tag { code: 0, start: start, end: end };
}

fn letter(a: u8, lower: u8, upper: u8) -> bool {
    return a == lower || a == upper;
}
pub fn origin_ok(s: &str) -> bool {
    if s.len() < 8 || !utf16_fits(s, origin_cap()) { return false; }
    if !letter(s.as_bytes()[0], 104, 72) || !letter(s.as_bytes()[1], 116, 84)
        || !letter(s.as_bytes()[2], 116, 84) || !letter(s.as_bytes()[3], 112, 80) { return false; }
    let mut prefix: usize = 4;
    if letter(s.as_bytes()[4], 115, 83) { prefix = 5; }
    if s.len() <= prefix + 3 || s.as_bytes()[prefix] != 58
        || s.as_bytes()[prefix + 1] != 47 || s.as_bytes()[prefix + 2] != 47 { return false; }
    let mut i: usize = prefix + 3;
    while i < s.len() {
        let a: u8 = s.as_bytes()[i];
        if a == 47 || a == 63 || a == 35 || a == 64 || a == 92 || js_space(s, i) > 0 { return false; }
        i = i + 1;
    }
    return true;
}

fn alnum(a: u8) -> bool {
    return (a >= 48 && a <= 57) || (a >= 65 && a <= 90) || (a >= 97 && a <= 122);
}
fn model_ok(s: &str) -> bool {
    if s.len() == 0 || s.len() > model_cap() || !alnum(s.as_bytes()[0]) { return false; }
    let mut i: usize = 1;
    while i < s.len() {
        let a: u8 = s.as_bytes()[i];
        if !alnum(a) && a != 46 && a != 95 && a != 58 && a != 47 && a != 91 && a != 93 && a != 45 { return false; }
        i = i + 1;
    }
    return true;
}

pub fn paths_verdict(array: bool, paths: &Vec<String>, facts: &[i64]) -> i64 {
    let n: usize = paths.len();
    if !array { return 5; }
    if n < 1 || n > attachments_cap() as usize { return 6; }
    if facts.len() != n { return 43; }
    let mut i: usize = 0;
    while i < n {
        if !path_ok(&paths[i], facts[i]) { return 7; }
        i = i + 1;
    }
    return 0;
}

fn duplicate(values: &Vec<String>) -> bool {
    let n: usize = values.len();
    let mut i: usize = 0;
    while i < n {
        let mut j: usize = 0;
        while j < i {
            if string_eq(&values[i], &values[j]) { return true; }
            j = j + 1;
        }
        i = i + 1;
    }
    return false;
}

fn budget_ok(budget: &str, fact: i64, value: i64) -> bool {
    return fact == 0 || (fact == 7 && (value == 1 || value == 2 || value == 4 || value == 8))
        || (fact == 1 && string_eq(budget, "unlimited"));
}

pub fn targets_verdict(array: bool, sessions: &Vec<String>, requests: &Vec<String>,
                       budgets: &Vec<String>, objects: &[i64], budget_facts: &[i64], budget_values: &[i64],
                       terminal: &[i64]) -> i64 {
    let n: usize = sessions.len();
    if !array { return 8; }
    if n < 1 || n > panes_cap() as usize { return 9; }
    if requests.len() != n || budgets.len() != n || objects.len() != n
        || budget_facts.len() != n || budget_values.len() != n || terminal.len() != n { return 43; }
    let mut i: usize = 0;
    while i < n {
        if objects[i] != 1 { return 10; }
        if !id_ok(&sessions[i]) { return 11; }
        if !id_ok(&requests[i]) { return 12; }
        if !budget_ok(&budgets[i], budget_facts[i], budget_values[i]) { return 13; }
        if terminal[i] != 0 && terminal[i] != 3 { return 14; }
        i = i + 1;
    }
    if duplicate(sessions) { return 15; }
    if duplicate(requests) { return 16; }
    return 0;
}

pub fn models_verdict(object: bool, engines: &Vec<String>, models: &Vec<String>) -> i64 {
    let n: usize = engines.len();
    if !object { return 30; }
    if models.len() != n { return 43; }
    let mut i: usize = 0;
    while i < n {
        if !engine_ok(&engines[i]) { return 31; }
        if !model_ok(&models[i]) { return 32; }
        i = i + 1;
    }
    return 0;
}

pub fn verdict(kind: i64, object: bool, a: &str, b: &str, c: &str, d: &str, e: &str, f: &str,
               t: &[i64], detail: i64) -> i64 {
    if kind == 13 { return 0; }
    if !object { return 1; }
    if t.len() != 6 || detail < 0 || detail > 43 { return 43; }
    if kind == 1 {
        if !id_ok(a) { return 2; }
        if detail != 0 { return detail; }
        return 0;
    }
    if kind == 2 {
        if !id_ok(a) { return 2; }
        if !id_ok(b) { return 3; }
        return 0;
    }
    if kind == 3 {
        if !id_ok(a) { return 2; }
        return 0;
    }
    if kind == 4 {
        if t[0] != 0 && !id_ok(a) { return 2; }
        if t[1] != 1 { return 4; }
        if detail != 0 { return detail; }
        return 0;
    }
    if kind == 5 {
        if t[0] != 1 { return 17; }
        if t[1] != 5 { return 18; }
        if t[2] != 0 && !id_ok(c) { return 19; }
        if tag_name_clean(a).code != 0 { return 20; }
        return 0;
    }
    if kind == 6 {
        if !id_ok(a) { return 21; }
        if t[1] != 0 && t[1] != 1 && t[1] != 2 { return 17; }
        if t[2] != 0 && t[2] != 5 { return 18; }
        if t[1] == 0 && t[2] == 0 { return 22; }
        if t[1] == 1 && tag_name_clean(b).code != 0 { return 20; }
        return 0;
    }
    if kind == 7 {
        if !id_ok(a) { return 21; }
        return 0;
    }
    if kind == 8 {
        if !id_ok(a) { return 19; }
        if t[1] != 2 && !id_ok(b) { return 21; }
        return 0;
    }
    if kind == 9 {
        if !id_ok(a) { return 19; }
        return 0;
    }
    if kind == 10 {
        if !id_ok(a) { return 19; }
        if !id_ok(b) { return 23; }
        return 0;
    }
    if kind == 11 {
        if !id_ok(a) { return 19; }
        if t[1] != 0 && !id_ok(b) { return 23; }
        if t[2] != 0 && !scope_ok(c) { return 24; }
        if t[3] != 0 && t[3] != 1 { return 25; }
        if t[4] != 0 && t[4] != 3 && t[4] != 4 { return 26; }
        if string_eq(c, "selection") && t[3] != 1 { return 27; }
        if !string_eq(c, "selection") && t[3] != 0 { return 28; }
        return 0;
    }
    if kind == 12 {
        if !id_ok(a) { return 19; }
        if !id_ok(b) { return 23; }
        if !id_ok(c) { return 29; }
        return 0;
    }
    if kind == 14 {
        if detail != 0 { return detail; }
        return 0;
    }
    if kind == 15 {
        if !path_ok(a, t[0]) { return 33; }
        if !origin_ok(b) { return 34; }
        if !string_eq(c, "once") && !string_eq(c, "project") { return 35; }
        if !opaque_id(d) { return 36; }
        if !opaque_id(e) { return 37; }
        if !opaque_id(f) { return 38; }
        return 0;
    }
    if kind == 16 {
        if t[0] != 0 && !path_ok(a, t[0]) { return 33; }
        return 0;
    }
    if kind == 17 {
        if t[0] != 0 && !path_ok(a, t[0]) { return 33; }
        if !risk_ok(b) { return 39; }
        if t[2] != 2 && !mode_ok(c) { return 40; }
        if always_ask(b) { return 41; }
        return 0;
    }
    if kind == 18 {
        if !path_ok(a, t[0]) { return 33; }
        return 0;
    }
    if kind == 19 {
        if !path_ok(a, t[0]) { return 33; }
        if !origin_ok(b) { return 34; }
        return 0;
    }
    if kind == 20 {
        if !path_ok(a, t[0]) { return 33; }
        if !origin_ok(b) { return 34; }
        if !risk_ok(c) { return 39; }
        return 0;
    }
    if kind == 21 {
        if !path_ok(a, t[0]) { return 33; }
        if t[1] != 3 && t[1] != 4 { return 42; }
        return 0;
    }
    return 44;
}
