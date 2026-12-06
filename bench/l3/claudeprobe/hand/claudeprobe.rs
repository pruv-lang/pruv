pub fn older(a:i64, b:i64, c:i64, x:i64, y:i64, z:i64) -> bool {
    a < x || (a == x && (b < y || (b == y && c < z)))
}

pub fn silent_turn_use(empty:bool) -> bool {
    !empty
}

pub fn env_drop(kind:i64, account:bool, local:bool) -> bool {
    kind == 1 || (kind == 2 && account) || (kind == 3 && account && local)
}

pub fn powershell_override(windows:bool, user_set:bool, bash:bool) -> bool {
    windows && !user_set && bash
}

pub fn handshake_reply(control:bool, request:bool, error:bool, error_text:bool) -> i64 {
    if !control || !request { return 0; }
    if !error { return 1; }
    if error_text { return 2; }
    3
}

pub fn handshake_keep(units:i64) -> bool {
    1 <= units && units <= 120
}

pub fn handshake_effort(units:i64) -> bool {
    1 <= units && units <= 40
}

pub fn inspect_version(parsed:bool, outdated:bool, provider:bool, api:bool, version_only:bool) -> i64 {
    if !parsed { return 0; }
    if outdated { return 1; }
    if provider && (!api || version_only) { return 2; }
    3
}

pub fn inspect_account(connected:bool, profile:bool, signed_out:bool, provider:i64, extra:bool, key:bool) -> i64 {
    if connected { return 1; }
    if profile && signed_out { return 5; }
    if profile { return 2; }
    if provider == 1 { return 3; }
    if provider == 2 { return 4; }
    if extra { return 6; }
    if key { return 1; }
    7
}

pub fn usage_reply(windows:bool, login:bool, failed:bool, text:bool) -> i64 {
    if windows { return 0; }
    if login { return 1; }
    if failed { return 2; }
    if !text { return 3; }
    4
}

pub struct Version {
    pub found: bool, pub a: i64, pub b: i64, pub c: i64,
    pub start: usize, pub end: usize,
}

fn full_end(s: &[u8], core_end: usize) -> usize {
    if core_end == s.len() || s[core_end] != b'-' { return core_end; }
    let mut i = core_end + 1;
    while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'.' || s[i] == b'-') {
        i += 1;
    }
    if i == core_end + 1 { core_end } else { i }
}
pub struct Span { pub start: usize, pub end: usize }

fn digits(s: &[u8], mut i: usize, end: usize) -> usize {
    while i < end && s[i].is_ascii_digit() { i += 1; }
    i
}

fn number(s: &[u8], mut i: usize, end: usize) -> i64 {
    let mut n = 0;
    while i < end {
        if n > 99999999999999 { return -1; }
        n = n * 10 + i64::from(s[i] - b'0');
        i += 1;
    }
    n
}

pub fn parse_version(text: &str) -> Version {
    let s = text.as_bytes();
    if s.len() < 5 { return Version { found: false, a: 0, b: 0, c: 0, start: 0, end: 0 }; }
    if s.len() == 5 && s[0].is_ascii_digit() && s[1] == b'.' && s[2].is_ascii_digit() && s[3] == b'.' && s[4].is_ascii_digit() {
        return Version { found: true, a: i64::from(s[0] - b'0'), b: i64::from(s[2] - b'0'), c: i64::from(s[4] - b'0'), start: 0, end: 5 };
    }
    let mut i = 0;
    while i < s.len() {
        let a = digits(s, i, s.len());
        if i < a && a < s.len() && s[a] == b'.' {
            let b = digits(s, a + 1, s.len());
            if a + 1 < b && b < s.len() && s[b] == b'.' {
                let c = digits(s, b + 1, s.len());
                if b + 1 < c {
                    let x = number(s, i, a);
                    let y = number(s, a + 1, b);
                    let z = number(s, b + 1, c);
                    if x >= 0 && y >= 0 && z >= 0 {
                        return Version { found: true, a: x, b: y, c: z, start: i, end: full_end(s, c) };
                    }
                    break;
                }
            }
        }
        i = if a == i { i + 1 } else { a };
    }
    Version { found: false, a: 0, b: 0, c: 0, start: 0, end: 0 }
}

fn space(c: u8) -> bool { c == 32 || (9..=13).contains(&c) }
fn word(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' }

fn trim(s: &[u8], end: usize) -> Span {
    let mut lo = 0;
    let mut hi = end;
    while lo < hi && space(s[lo]) { lo += 1; }
    while hi > lo && space(s[hi - 1]) { hi -= 1; }
    Span { start: lo, end: hi }
}

fn first(s: &[u8]) -> Span {
    let mut i = 0;
    while i + 3 < s.len() {
        if s[i] == 32 && s[i+1] == 194 && s[i+2] == 183 && s[i+3] == 32 {
            return trim(s, i);
        }
        i += 1;
    }
    trim(s, s.len())
}

fn family_end(s: &[u8], mut i: usize, end: usize) -> usize {
    while i < end && s[i].is_ascii_alphabetic() { i += 1; }
    i
}

// A dot can terminate the earlier run when a later run fails the suffix test.
fn version_end(s: &[u8], start: usize, end: usize, boundary: bool) -> usize {
    let mut i = start;
    let mut last = start;
    while i < end && s[i].is_ascii_digit() {
        let stop = digits(s, i, end);
        if stop == end || (boundary && !word(s[stop]))
            || (!boundary && (space(s[stop]) || s[stop] == b')')) { last = stop; }
        if stop == end || s[stop] != b'.' { break; }
        i = stop + 1;
    }
    last
}

fn named(s: &[u8], head: Span, fallback: bool) -> Span {
    let mut i = head.start;
    while i < head.end {
        if s[i].is_ascii_uppercase() && (i == head.start || !word(s[i - 1])) {
            let family = family_end(s, i, head.end);
            if family > i + 1 && family < head.end && s[family] == b' ' {
                let end = version_end(s, family + 1, head.end, true);
                if end > family + 1 { return Span { start: i, end }; }
            }
        }
        if !fallback { break; }
        i += 1;
    }
    Span { start: 0, end: 0 }
}

pub fn default_name(desc: &str) -> Span {
    let s = desc.as_bytes();
    if s.len() < 4 { return Span { start: 0, end: 0 }; }
    if s.len() == 4 && s[0].is_ascii_uppercase() && s[1].is_ascii_alphabetic() && s[2] == b' ' && s[3].is_ascii_digit() {
        return Span { start: 0, end: 4 };
    }
    named(s, first(s), true)
}

pub fn label_code(id: &str, desc: &str) -> i64 {
    if id == "default" && default_name(desc).end != 0 { 1 } else { 0 }
}

fn has_version(s: &[u8]) -> bool {
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i].is_ascii_alphabetic() && s[i + 1] == b' '
            && version_end(s, i + 2, s.len(), false) > i + 2 { return true; }
        i += 1;
    }
    false
}

fn family_at(s: &[u8], d: &[u8], start: usize, end: usize) -> usize {
    let width = end - start;
    let mut i = 0;
    while i + width <= s.len() {
        let mut j = 0;
        while j < width && s[i + j].to_ascii_lowercase() == d[start + j].to_ascii_lowercase() {
            j += 1;
        }
        if j == width { return i + width; }
        i += 1;
    }
    0
}

pub fn model_label(id: &str, display: &str, desc: &str) -> String {
    let span = trim(display.as_bytes(), display.len());
    let name = if span.start == span.end || !display.is_char_boundary(span.start)
        || !display.is_char_boundary(span.end) { id } else { &display[span.start..span.end] };
    let d = desc.as_bytes();
    let lead = named(d, first(d), false);
    if id == "default" || lead.end == 0 || has_version(name.as_bytes()) { return name.to_owned(); }
    let family = family_end(d, lead.start, lead.end);
    let at = family_at(name.as_bytes(), d, lead.start, family);
    if at == 0 || family >= lead.end || !name.is_char_boundary(at)
        || !desc.is_char_boundary(family) || !desc.is_char_boundary(lead.end) { return name.to_owned(); }
    let mut out = String::with_capacity(name.len() + lead.end - family);
    out.push_str(&name[..at]);
    out.push_str(&desc[family..lead.end]);
    out.push_str(&name[at..]);
    out
}

fn account_index(id: &str, home: &str, ids: &[String], homes: &[String]) -> i64 {
    let mut i = 0;
    while i < ids.len() {
        if id == ids[i] && home == homes[i] { return i as i64; }
        i += 1;
    }
    -1
}

pub fn run_model(model: &str, id: &str, home: &str, ids: &[String], homes: &[String]) -> i64 {
    if model == "default" { account_index(id, home, ids, homes) } else { -1 }
}

pub fn default_value(matches: &[i64]) -> i64 {
    let mut i = 0;
    while i < matches.len() {
        if matches[i] != 0 { return i as i64; }
        i += 1;
    }
    -1
}

pub fn remember_default(id: &str, home: &str, ids: &[String], homes: &[String], has_value: bool) -> Vec<i64> {
    let found = account_index(id, home, ids, homes);
    let first = if has_value && found < 0 && ids.len() == 16 { 1 } else { 0 };
    let mut result = Vec::with_capacity(16);
    let mut i = first;
    while i < ids.len() {
        if i as i64 != found { result.push(i as i64); }
        i += 1;
    }
    if has_value { result.push(-1); }
    result
}

pub fn git_bash(memo: i64, configured: bool, exists: bool, folders: &[i64]) -> bool {
    if memo >= 0 { return memo == 1; }
    if configured { return exists; }
    let mut i = 0;
    while i < folders.len() {
        if folders[i] != 0 { return folders[i] == 2; }
        i += 1;
    }
    false
}

pub fn env_configure(account: bool) -> bool { account }
pub fn env_provider(account: bool, provider: bool) -> bool { account && provider }
pub fn env_provider_model(account: bool, provider: bool, model: bool) -> bool { account && provider && model }
pub fn handshake_note(is_text: bool, nonempty: bool) -> bool { is_text && nonempty }
pub fn handshake_levels(supports: bool, is_array: bool) -> bool { supports && is_array }
pub fn handshake_fast(supports: bool) -> bool { supports }
