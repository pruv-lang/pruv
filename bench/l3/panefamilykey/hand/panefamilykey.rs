pub const fn storage_key() -> &'static str { "lair-next.paneSets.v1" }
pub const fn last_chosen_key() -> &'static str { "lair-next.paneSets.lastChosen" }
pub const fn sets_max() -> usize { 9 }
pub const fn import_max() -> usize { 64 }
pub const fn name_max() -> usize { 40 }
pub const fn record_max() -> usize { 262144 }
pub const fn default_ko() -> &'static str { "세트 {n}" }
pub const fn default_en() -> &'static str { "Set {n}" }

// JS `\s`
fn js_space(c: u32) -> bool {
    (9 <= c && c <= 13) || c == 32 || c == 160 || c == 5760 ||
    (8192 <= c && c <= 8202) || c == 8232 || c == 8233 || c == 8239 ||
    c == 8287 || c == 12288 || c == 65279
}

// `\s+` to one space, trimmed, cut at 40 UTF-16 units
pub fn clean_set_name(s: &str) -> String {
    let bytes = s.as_bytes();
    let limit = name_max();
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
        let char_units = if width == 4 { 2 } else { 1 };
        if units + char_units > limit { break; }
        if let Some(ch) = char::from_u32(c) {
            out.push(ch);
        } else {
            break;
        }
        units += char_units;
    }
    out
}

// the number of a default name `Set N` / `세트 N` (N a safe integer >= 1)
pub fn legacy_auto(name: &str) -> Option<u64> {
    let bytes = name.as_bytes();
    if bytes.len() < 5 { return None; }
    let mut i = if bytes.starts_with(b"Set ") { 4 }
                else if bytes.starts_with("세트 ".as_bytes()) { 7 }
                else { return None; };
    if i >= bytes.len() || bytes[i] < b'1' || bytes[i] > b'9' { return None; }
    let mut n: u64 = 0;
    while i < bytes.len() {
        let b: u8 = bytes[i];
        if b < b'0' || b > b'9' { return None; }
        let digit = u64::from(b - b'0');
        if n > (9007199254740991 - digit) / 10 { return None; }
        n = 10 * n + digit;
        i += 1;
    }
    Some(n)
}

// A payload enum would be the natural shape; Pruv refuses it as a Vec element (GAPFIX11-D2), so both sides use a
// kind and a struct. `text` is the leaf's JSON; `dir` / `size` / `a` / `b` belong to a split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind { Leaf, Split, Broken }

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub text: String,
    pub dir: String,
    pub size: String,
    pub a: usize,
    pub b: usize,
}

// appends unless the key would pass 2^40 bytes
fn push_text(out: &mut String, text: &str) -> bool {
    if text.len() > (1usize << 40) - out.len() { return false; }
    out.push_str(text);
    true
}

fn walk(nodes: &[Node], i: usize, emit: bool, out: &mut String) -> bool {
    let n = &nodes[i];
    match n.kind {
        NodeKind::Leaf => {
            if emit { return push_text(out, &n.text); }
            true
        }
        NodeKind::Split => {
            let a = n.a;
            let b = n.b;
            if a <= i || a >= nodes.len() || b <= i || b >= nodes.len() { return false; }
            if emit {
                if !push_text(out, "[") { return false; }
                if !push_text(out, &n.dir) { return false; }
                if !push_text(out, ",") { return false; }
                if !push_text(out, &n.size) { return false; }
                if !push_text(out, ",") { return false; }
            }
            if !walk(nodes, a, emit, out) { return false; }
            if emit { if !push_text(out, ",") { return false; } }
            if !walk(nodes, b, emit, out) { return false; }
            if emit { if !push_text(out, "]") { return false; } }
            true
        }
        NodeKind::Broken => false,
    }
}

// `auto` is Some only for a safe integer >= 0 (host)
pub fn set_identity(id: &str, copy: bool, name: &str, layout_ok: bool, auto: Option<u64>, nodes: &[Node],
                    root: usize) -> Option<String> {
    if id.is_empty() || copy || !layout_ok { return None; }
    let name = clean_set_name(name);
    if name.is_empty() { return None; }
    if root >= nodes.len() { return None; }
    let number = match auto {
        Some(n) => n,
        None => match legacy_auto(&name) {
            Some(n) => n,
            None => 0,
        },
    };
    let emit = number >= 1;
    let tag = if emit { "auto:" } else { "name:" };
    let mut out = String::with_capacity(6 + name.len());
    out.push_str(tag);
    if !push_text(&mut out, &name) { return None; }
    if emit { if !push_text(&mut out, ":") { return None; } }
    if !walk(nodes, root, emit, &mut out) { return None; }
    Some(out)
}
