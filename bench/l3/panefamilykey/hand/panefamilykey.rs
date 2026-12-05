pub const fn storage_key() -> &'static str { "lair-next.paneSets.v1" }
pub const fn sets_max() -> i64 { 9 }
pub const fn import_max() -> i64 { 64 }
pub const fn name_max() -> i64 { 40 }
pub const fn record_max() -> i64 { 262144 }
pub const fn default_ko() -> &'static str { "세트 {n}" }
pub const fn default_en() -> &'static str { "Set {n}" }

fn js_space(c: u32) -> bool {
    (9 <= c && c <= 13) || c == 32 || c == 160 || c == 5760 ||
    (8192 <= c && c <= 8202) || c == 8232 || c == 8233 || c == 8239 ||
    c == 8287 || c == 12288 || c == 65279
}

pub fn clean_set_name(s: &str) -> String {
    let bytes = s.as_bytes();
    let limit = name_max() as usize;
    let mut out = String::with_capacity(3 * limit);
    let mut i = 0;
    let mut units = 0;
    let mut pending = false;
    while i < bytes.len() && units < limit {
        let first: u8 = bytes[i];
        let width = if first < 128 { 1 } else if first < 224 { 2 }
                    else if first < 240 { 3 } else { 4 };
        if width > bytes.len() - i { break; }
        let mut c = u32::from(if width == 1 { first } else if width == 2 { first % 32 }
                              else if width == 3 { first % 16 } else { first % 8 });
        let mut j = 1;
        while j < width {
            c = c * 64 + u32::from(bytes[i + j] % 64);
            j += 1;
        }
        i += width;
        if js_space(c) {
            pending = units > 0;
            continue;
        }
        if pending {
            out.push(' ');
            units += 1;
            pending = false;
        }
        let cost = if width == 4 { 2 } else { 1 };
        if units + cost > limit { break; }
        if let Some(ch) = char::from_u32(c) {
            out.push(ch);
        } else {
            break;
        }
        units += cost;
    }
    out
}

pub fn legacy_auto(name: &str) -> i64 {
    let bytes = name.as_bytes();
    if bytes.len() < 5 { return 0; }
    let mut i = if bytes.starts_with(b"Set ") { 4 }
                else if bytes.starts_with("세트 ".as_bytes()) { 7 }
                else { 0 };
    if i == 0 || i >= bytes.len() || bytes[i] < b'1' || bytes[i] > b'9' { return 0; }
    let mut n = 0;
    while i < bytes.len() {
        let b: u8 = bytes[i];
        if b < b'0' || b > b'9' { return 0; }
        let digit = i64::from(b - b'0');
        if n > (9007199254740991 - digit) / 10 { return 0; }
        n = 10 * n + digit;
        i += 1;
    }
    n
}

struct Builder { text: String }

fn push_text(text: &str, out: &mut Builder) -> bool {
    if text.len() > (1usize << 40) - out.text.len() { return false; }
    out.text.push_str(text);
    true
}

fn walk(kind: &[i64], left: &[i64], right: &[i64], dir: &[String],
        size: &[String], leaf: &[String], i: usize, emit: bool, out: &mut Builder) -> bool {
    if kind[i] == 2 {
        if emit { return push_text(&leaf[i], out); }
        return true;
    }
    if kind[i] != 1 { return false; }
    let a = left[i];
    let b = right[i];
    if a <= i as i64 || a >= kind.len() as i64 || b <= i as i64 || b >= kind.len() as i64 { return false; }
    if emit {
        if !push_text("[", out) { return false; }
        if !push_text(&dir[i], out) { return false; }
        if !push_text(",", out) { return false; }
        if !push_text(&size[i], out) { return false; }
        if !push_text(",", out) { return false; }
    }
    if !walk(kind, left, right, dir, size, leaf, a as usize, emit, out) { return false; }
    if emit { if !push_text(",", out) { return false; } }
    if !walk(kind, left, right, dir, size, leaf, b as usize, emit, out) { return false; }
    if emit { if !push_text("]", out) { return false; } }
    true
}

pub fn set_identity(id: &str, copy: bool, name: &str, layout_ok: bool, auto: i64,
                    kind: &[i64], left: &[i64], right: &[i64], dir: &[String],
                    size: &[String], leaf: &[String], root: i64) -> Option<String> {
    if id.is_empty() || copy || !layout_ok { return None; }
    let name = clean_set_name(name);
    if name.is_empty() { return None; }
    let n = kind.len();
    if left.len() != n || right.len() != n || dir.len() != n || size.len() != n ||
       leaf.len() != n || root < 0 || root as usize >= n { return None; }
    let auto = if 0 <= auto && auto <= 9007199254740991 { auto } else { legacy_auto(&name) };
    let prefix = if auto >= 1 { "auto:" } else { "name:" };
    let mut out = Builder { text: String::with_capacity(6 + name.len()) };
    out.text.push_str(prefix);
    if !push_text(&name, &mut out) { return None; }
    if auto >= 1 { out.text.push(':'); }
    if !walk(kind, left, right, dir, size, leaf, root as usize, auto >= 1, &mut out) { return None; }
    Some(std::mem::take(&mut out.text))
}
