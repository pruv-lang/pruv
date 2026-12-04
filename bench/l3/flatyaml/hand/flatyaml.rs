// LMAP-BF hand Rust: Lair 7afd7290 src/backend/migrate/other-tool-rules.ts (RULE_PLACES rows, lowerLast, the four
// derived rule tables, pointsAtToolRule, splitInline, stripComment, scalar, parseFlatYaml, splitFrontmatter, textOf,
// listOf, flagOf, DETAIL_LIMIT, detailOf, aiderReads). Same behaviour as the TS, written first; root.pruv follows it fn
// by fn. Text is UTF-8; every JS test in these pieces is on ASCII chars, so a byte walk gives the same cuts. `trim()`,
// `trimStart()` and `\s` are ASCII here (README KD-1), `toLowerCase()` is ASCII (KD-2), and `__proto__` is a plain key
// (KD-3). A front value is (kind, text, items): kind -1 undefined, 0 text, 1 list.
#![allow(dead_code, unused_assignments)]

// Texts shorter than this (Pruv vec_push / string_push_str room); only the list join checks it.
pub const LIST_LIMIT: i64 = 1073741824;

// ---------------------------------------------------------------- RULE_PLACES (path and shape columns)
// shape codes: 0 file, 1 tree, 2 file-or-tree, 3 mode-tree, 4 mode-file, 5 aider
pub fn place_count() -> i64 {
    30
}

pub fn place_path(k: i64) -> String {
    let p = match k {
        0 => ".cursor/rules",
        1 => ".cursorrules",
        2 => ".cursor/rules",
        3 => ".windsurf/rules",
        4 => ".windsurfrules",
        5 => ".codeium/windsurf/memories/global_rules.md",
        6 => ".devin/rules",
        7 => ".devin/global_rules.md",
        8 => ".devin/rules",
        9 => ".devin/global_rules.md",
        10 => "AGENTS.md",
        11 => "GEMINI.md",
        12 => ".gemini/GEMINI.md",
        13 => ".github/copilot-instructions.md",
        14 => ".github/instructions",
        15 => "copilot-instructions.md",
        16 => "instructions",
        17 => ".aider.conf.yml",
        18 => ".aider.conf.yml",
        19 => ".clinerules",
        20 => ".cline/rules",
        21 => "Documents/Cline/Rules",
        22 => ".cline/rules",
        23 => "Cline/Rules",
        24 => ".roo/rules",
        25 => ".roorules",
        26 => ".roo/rules-",
        27 => ".roorules-",
        28 => ".roo/rules",
        _ => ".roo/rules-",
    };
    p.to_string()
}

pub fn place_shape(k: i64) -> i64 {
    match k {
        1 | 4 | 5 | 7 | 9 | 10 | 11 | 12 | 13 | 15 | 25 => 0,
        17 | 18 => 5,
        19 => 2,
        26 | 29 => 3,
        27 => 4,
        _ => 1,
    }
}

// ---------------------------------------------------------------- path pieces
fn is_upper(b: u8) -> bool {
    b >= 65 && b <= 90
}

// out + t[lo..hi] with ASCII upper case lowered (KD-2)
fn push_lower(mut out: String, t: &str, lo: i64, hi: i64) -> String {
    let b = t.as_bytes();
    let mut a = lo;
    let mut k = lo;
    while k < hi {
        if is_upper(b[k as usize]) {
            out.push_str(&t[a as usize..k as usize]);
            out.push((b[k as usize] + 32) as char);
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&t[a as usize..hi as usize]);
    out
}

// path.split('/').pop()!.toLowerCase()
fn lower_last(path: &str) -> String {
    let b = path.as_bytes();
    let n = path.len() as i64;
    let mut k = n;
    while k > 0 && b[(k - 1) as usize] != 47 {
        k -= 1;
    }
    push_lower(String::with_capacity((n - k) as usize), path, k, n)
}

// a Set: a Vec and a linear find
fn has_text(v: &[String], s: &str) -> bool {
    let mut q = 0;
    while q < v.len() {
        if v[q] == s {
            return true;
        }
        q += 1;
    }
    false
}

pub fn rule_file_names() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < place_count() {
        let shape = place_shape(k);
        let path = place_path(k);
        if (shape == 0 || shape == 2 || shape == 4) && !(path.len() == 9 && starts_at(&path, 0, "AGENTS.md")) {
            let name = lower_last(&path);
            if !has_text(&out, &name) {
                out.push(name);
            }
        }
        k += 1;
    }
    out
}

pub fn rule_file_prefixes() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < place_count() {
        if place_shape(k) == 4 {
            out.push(lower_last(&place_path(k)));
        }
        k += 1;
    }
    out
}

// `/${place.path.toLowerCase()}/` (tree, file-or-tree) and `/${place.path.toLowerCase()}` (mode-tree), dot paths only
fn dir_piece(path: &str, close: bool) -> String {
    let mut out = String::with_capacity(path.len() + 2);
    out.push('/');
    out = push_lower(out, path, 0, path.len() as i64);
    if close {
        out.push('/');
    }
    out
}

pub fn rule_dir_fragments() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < place_count() {
        let shape = place_shape(k);
        let path = place_path(k);
        if (shape == 1 || shape == 2) && starts_at(&path, 0, ".") {
            out.push(dir_piece(&path, true));
        }
        k += 1;
    }
    out
}

pub fn rule_dir_prefixes() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < place_count() {
        let path = place_path(k);
        if place_shape(k) == 3 && starts_at(&path, 0, ".") {
            out.push(dir_piece(&path, false));
        }
        k += 1;
    }
    out
}

// t[at..] starts with p
fn starts_at(t: &str, at: i64, p: &str) -> bool {
    let (a, b) = (t.as_bytes(), p.as_bytes());
    if at + b.len() as i64 > a.len() as i64 {
        return false;
    }
    let mut q = 0;
    while q < b.len() {
        if a[at as usize + q] != b[q] {
            return false;
        }
        q += 1;
    }
    true
}

// t.includes(p)
fn includes(t: &str, p: &str) -> bool {
    let mut at: i64 = 0;
    while at + p.len() as i64 <= t.len() as i64 {
        if starts_at(t, at, p) {
            return true;
        }
        at += 1;
    }
    false
}

pub fn points_at_tool_rule(real_path: &str) -> bool {
    let b = real_path.as_bytes();
    let n = real_path.len() as i64;
    let mut path = String::with_capacity(real_path.len() + 1);
    path.push('/');
    let mut a = 0;
    let mut k = 0;
    while k < n {
        if b[k as usize] == 92 {
            path = push_lower(path, real_path, a, k);
            path.push('/');
            a = k + 1;
        }
        k += 1;
    }
    path = push_lower(path, real_path, a, n);
    let name = lower_last(&path);
    let names = rule_file_names();
    if has_text(&names, &name) {
        return true;
    }
    let prefixes = rule_file_prefixes();
    let mut q = 0;
    while q < prefixes.len() {
        if starts_at(&name, 0, &prefixes[q]) {
            return true;
        }
        q += 1;
    }
    let fragments = rule_dir_fragments();
    q = 0;
    while q < fragments.len() {
        if includes(&path, &fragments[q]) {
            return true;
        }
        q += 1;
    }
    let dirs = rule_dir_prefixes();
    q = 0;
    while q < dirs.len() {
        if includes(&path, &dirs[q]) {
            return true;
        }
        q += 1;
    }
    false
}

// ---------------------------------------------------------------- text helpers
// the ASCII part of the JS `trim()` / `\s` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn trim_start(t: &str, lo: i64, hi: i64) -> i64 {
    let b = t.as_bytes();
    let mut k = lo;
    while k < hi && is_space(b[k as usize]) {
        k += 1;
    }
    k
}

fn trim_end(t: &str, lo: i64, hi: i64) -> i64 {
    let b = t.as_bytes();
    let mut k = hi;
    while k > lo && is_space(b[(k - 1) as usize]) {
        k -= 1;
    }
    k
}

// JS `.` does not match U+2028 / U+2029 (E2 80 A8 / A9), so `(.*)$` fails on a line holding one
fn has_line_sep(t: &str, lo: i64, hi: i64) -> bool {
    let b = t.as_bytes();
    let mut k = lo;
    while k + 2 < hi {
        if b[k as usize] == 226 && b[(k + 1) as usize] == 128 && (b[(k + 2) as usize] == 168 || b[(k + 2) as usize] == 169) {
            return true;
        }
        k += 1;
    }
    false
}

// an owned copy of a text (Pruv: a `Vec<String>` element is a view only as a direct `str` argument, R-6e-9)
fn copy_text(s: &str) -> String {
    s.to_string()
}

// the byte length of a `Vec<String>` element (same rule)
fn text_len(s: &str) -> i64 {
    s.len() as i64
}

// append a `Vec<String>` element to an owned text (same rule)
fn push_text(mut out: String, s: &str) -> String {
    out.push_str(s);
    out
}

// ---------------------------------------------------------------- splitInline, stripComment, scalar
// splitInline(t[lo..hi]): the end of each piece (a piece starts one past the end before it)
fn split_inline(t: &str, lo: i64, hi: i64) -> Vec<i64> {
    let b = t.as_bytes();
    let mut ends: Vec<i64> = Vec::new();
    let mut quote: u8 = 0;
    let mut k = lo;
    while k < hi {
        let c = b[k as usize];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == 34 || c == 39 {
            quote = c;
        } else if c == 44 {
            ends.push(k);
        }
        k += 1;
    }
    ends.push(hi);
    ends
}

// stripComment(t[lo..hi]): the new end
fn strip_comment(t: &str, lo: i64, hi: i64) -> i64 {
    let b = t.as_bytes();
    let mut quote: u8 = 0;
    let mut last: u8 = 0;
    let mut k = lo;
    while k < hi {
        let c = b[k as usize];
        if quote != 0 {
            if c == 92 && quote == 34 {
                k += 1;
            } else if c == quote {
                quote = 0;
            }
        } else if (c == 34 || c == 39) && (last == 0 || last == 91 || last == 44) {
            quote = c;
        } else if c == 35 && (k == lo || is_space(b[(k - 1) as usize])) {
            return k;
        }
        if !is_space(c) {
            last = c;
        }
        k += 1;
    }
    hi
}

// scalar(t[lo..hi]). The `"` case's `.replace(/\\"/g, '"')` never finds a `"` (the slice ends at the first one), so it
// is the plain slice (README).
fn scalar(t: &str, lo: i64, hi: i64) -> String {
    let b = t.as_bytes();
    let a = trim_start(t, lo, hi);
    let mut e = trim_end(t, a, hi);
    if a < e && (b[a as usize] == 34 || b[a as usize] == 39) {
        let mut k = a + 1;
        while k < e && b[k as usize] != b[a as usize] {
            k += 1;
        }
        if k < e {
            return t[(a + 1) as usize..k as usize].to_string();
        }
    }
    let mut k = a;
    while k + 1 < e {
        if is_space(b[k as usize]) && b[(k + 1) as usize] == 35 {
            e = trim_end(t, a, k);
            break;
        }
        k += 1;
    }
    t[a as usize..e as usize].to_string()
}

pub fn split_inline_texts(text: &str) -> Vec<String> {
    let ends = split_inline(text, 0, text.len() as i64);
    let mut out: Vec<String> = Vec::with_capacity(ends.len());
    let mut start = 0;
    let mut q = 0;
    while q < ends.len() {
        out.push(text[start as usize..ends[q] as usize].to_string());
        start = ends[q] + 1;
        q += 1;
    }
    out
}

pub fn strip_comment_text(raw: &str) -> String {
    raw[..strip_comment(raw, 0, raw.len() as i64) as usize].to_string()
}

pub fn scalar_text(raw: &str) -> String {
    scalar(raw, 0, raw.len() as i64)
}

// ---------------------------------------------------------------- parseFlatYaml
// Frontmatter.values in insertion order: the keys, their values (kind 0 text / 1 list, text '' for a list), the list
// items with the index of the key that owns them (-1 once the key is given a new value), dead once a list key is given
// a new value.
pub struct Value {
    pub kind: i64,
    pub text: String,
}

pub struct Front {
    pub keys: Vec<String>,
    pub values: Vec<Value>,
    pub items: Vec<String>,
    pub owners: Vec<i64>,
    pub dead: bool,
    pub broken: bool,
}

// the items owned by key k lose their owner
fn drop_owner(owners: &mut Vec<i64>, k: i64) {
    let mut q = 0;
    while q < owners.len() {
        if owners[q] == k {
            owners[q] = -1;
        }
        q += 1;
    }
}

// `values[key] = ...`: a JS object keeps the first insertion position and the last value; the old list items go
fn slot(f: &mut Front, key: &str) -> i64 {
    let mut k = 0;
    while k < f.keys.len() {
        if f.keys[k] == key {
            break;
        }
        k += 1;
    }
    if k < f.keys.len() {
        if f.values[k].kind == 1 {
            drop_owner(&mut f.owners, k as i64);
            f.dead = true;
        }
        return k as i64;
    }
    f.keys.push(key.to_string());
    f.values.push(Value { kind: 0, text: String::new() });
    k as i64
}

// `values[key] = value` once the slot is known
fn set_value(f: &mut Front, k: i64, kind: i64, text: String) {
    let c = &mut f.values[k as usize];
    c.kind = kind;
    c.text = text;
}

// the lines of t[lo..n] split on `\r\n|\n|\r`: starts and ends
pub struct Lines {
    pub starts: Vec<i64>,
    pub ends: Vec<i64>,
}

fn split_lines(t: &str, lo: i64, n: i64) -> Lines {
    let b = t.as_bytes();
    let mut starts: Vec<i64> = Vec::new();
    let mut ends: Vec<i64> = Vec::new();
    let mut start = lo;
    let mut k = lo;
    while k < n {
        let c = b[k as usize];
        if c == 10 || c == 13 {
            starts.push(start);
            ends.push(k);
            if c == 13 && k + 1 < n && b[(k + 1) as usize] == 10 {
                k += 1;
            }
            start = k + 1;
        }
        k += 1;
    }
    starts.push(start);
    ends.push(n);
    Lines { starts, ends }
}

// `!line.trim() || line.trimStart().startsWith('#')`
fn skip_line(t: &str, a: i64, b: i64) -> bool {
    let s = trim_start(t, a, b);
    s == b || t.as_bytes()[s as usize] == 35
}

fn is_key_first(c: u8) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95
}

fn is_key_char(c: u8) -> bool {
    is_key_first(c) || (c >= 48 && c <= 57) || c == 46 || c == 45 || c == 32
}

// /^([A-Za-z_][\w.\- ]*?)\s*:/ over t[a..b]: the key end, or -1. The key cannot hold `:`, so the colon is the first
// one; the lazy key leaves the trailing white space to `\s*`.
fn key_end(t: &str, a: i64, b: i64) -> i64 {
    let s = t.as_bytes();
    let mut c = a;
    while c < b && s[c as usize] != 58 {
        c += 1;
    }
    if c >= b {
        return -1;
    }
    let e = trim_end(t, a, c);
    if e == a || !is_key_first(s[a as usize]) {
        return -1;
    }
    let mut k = a + 1;
    while k < e {
        if !is_key_char(s[k as usize]) {
            return -1;
        }
        k += 1;
    }
    e
}

// the rest of that match, `:(?:[ \t]+(.*))?$`: the start of group 2 (b when it is absent or empty), or -1
fn value_start(t: &str, e: i64, b: i64) -> i64 {
    let s = t.as_bytes();
    let mut c = e;
    while c < b && s[c as usize] != 58 {
        c += 1;
    }
    if c >= b {
        return -1;
    }
    let mut v = c + 1;
    if v == b {
        return b;
    }
    if s[v as usize] != 32 && s[v as usize] != 9 {
        return -1;
    }
    while v < b && (s[v as usize] == 32 || s[v as usize] == 9) {
        v += 1;
    }
    if has_line_sep(t, v, b) {
        return -1;
    }
    v
}

// /^\s*-(?:\s+(.*))?$/ over t[a..b]: the start of group 1 (b when absent or empty), or -1
fn item_start(t: &str, a: i64, b: i64) -> i64 {
    let s = t.as_bytes();
    let m = trim_start(t, a, b);
    if m >= b || s[m as usize] != 45 {
        return -1;
    }
    if m + 1 == b {
        return b;
    }
    if !is_space(s[(m + 1) as usize]) {
        return -1;
    }
    let v = trim_start(t, m + 1, b);
    if has_line_sep(t, v, b) {
        return -1;
    }
    v
}

// /^[|>][+-]?\d?$/ over t[lo..hi]
fn is_block_head(t: &str, lo: i64, hi: i64) -> bool {
    let s = t.as_bytes();
    if lo >= hi || (s[lo as usize] != 124 && s[lo as usize] != 62) {
        return false;
    }
    let mut p = lo + 1;
    if p < hi && (s[p as usize] == 43 || s[p as usize] == 45) {
        p += 1;
    }
    if p < hi && s[p as usize] >= 48 && s[p as usize] <= 57 {
        p += 1;
    }
    p == hi
}

// parseFlatYaml(t[lo..hi]) (a front block is a cut of the raw text)
fn parse_flat_yaml(t: &str, lo: i64, hi: i64) -> Front {
    let s = t.as_bytes();
    let mut f = Front { keys: Vec::new(), values: Vec::new(), items: Vec::new(), owners: Vec::new(), dead: false, broken: false };
    let mut from = lo;
    if hi - lo >= 3 && s[lo as usize] == 239 && s[(lo + 1) as usize] == 187 && s[(lo + 2) as usize] == 191 {
        from = lo + 3;
    }
    let lines = split_lines(t, from, hi);
    let count = lines.starts.len() as i64;
    let mut index: i64 = 0;
    while index < count {
        let a = lines.starts[index as usize];
        let b = lines.ends[index as usize];
        if skip_line(t, a, b) {
            index += 1;
            continue;
        }
        let e = key_end(t, a, b);
        let v = if e >= 0 { value_start(t, e, b) } else { -1 };
        if v < 0 {
            f.broken = true;
            index += 1;
            continue;
        }
        let key = &t[a as usize..e as usize];
        let rest_end = strip_comment(t, v, b);
        let lo2 = trim_start(t, v, rest_end);
        let hi2 = trim_end(t, lo2, rest_end);
        if lo2 == hi2 || s[lo2 as usize] == 35 {
            let k = slot(&mut f, key);
            let mut found: i64 = 0;
            let mut cursor = index + 1;
            while cursor < count {
                let ca = lines.starts[cursor as usize];
                let cb = lines.ends[cursor as usize];
                if skip_line(t, ca, cb) {
                    cursor += 1;
                    continue;
                }
                let is = item_start(t, ca, cb);
                if is < 0 {
                    break;
                }
                f.items.push(scalar(t, is, cb));
                f.owners.push(k);
                found += 1;
                cursor += 1;
            }
            if found > 0 {
                set_value(&mut f, k, 1, String::new());
                index = cursor - 1;
            } else {
                set_value(&mut f, k, 0, String::new());
            }
            index += 1;
            continue;
        }
        if is_block_head(t, lo2, hi2) {
            let mut text = String::new();
            let mut pending: i64 = 0;
            let mut cursor = index + 1;
            while cursor < count {
                let ca = lines.starts[cursor as usize];
                let cb = lines.ends[cursor as usize];
                let pa = trim_start(t, ca, cb);
                if pa < cb && !is_space(s[ca as usize]) {
                    break;
                }
                let pb = trim_end(t, pa, cb);
                if pa < pb {
                    if text.len() > 0 {
                        pending += 1;
                    }
                    while pending > 0 {
                        text.push('\n');
                        pending -= 1;
                    }
                    text.push_str(&t[pa as usize..pb as usize]);
                } else if text.len() > 0 {
                    pending += 1;
                }
                cursor += 1;
            }
            let k = slot(&mut f, key);
            set_value(&mut f, k, 0, text);
            index = cursor;
            continue;
        }
        if s[lo2 as usize] == 91 {
            if s[(hi2 - 1) as usize] != 93 {
                f.broken = true;
                let k = slot(&mut f, key);
                set_value(&mut f, k, 0, String::new());
                index += 1;
                continue;
            }
            let k = slot(&mut f, key);
            set_value(&mut f, k, 1, String::new());
            let ia = lo2 + 1;
            let ib = hi2 - 1;
            if trim_start(t, ia, ib) < ib {
                let ends = split_inline(t, ia, ib);
                let mut start = ia;
                let mut q = 0;
                while q < ends.len() {
                    let item = scalar(t, start, ends[q]);
                    if item.len() > 0 {
                        f.items.push(item);
                        f.owners.push(k);
                    }
                    start = ends[q] + 1;
                    q += 1;
                }
            }
            index += 1;
            continue;
        }
        let k = slot(&mut f, key);
        set_value(&mut f, k, 0, scalar(t, lo2, hi2));
        index += 1;
    }
    f
}

// the items still owned by a key (and their owners), in order
fn live_items(f: Front) -> Vec<String> {
    if !f.dead {
        return f.items;
    }
    let mut out: Vec<String> = Vec::with_capacity(f.items.len());
    let mut q = 0;
    while q < f.items.len() {
        if f.owners[q] >= 0 {
            out.push(copy_text(&f.items[q]));
        }
        q += 1;
    }
    out
}

fn live_owners(f: Front) -> Vec<i64> {
    if !f.dead {
        return f.owners;
    }
    let mut out: Vec<i64> = Vec::with_capacity(f.owners.len());
    let mut q = 0;
    while q < f.owners.len() {
        if f.owners[q] >= 0 {
            out.push(f.owners[q]);
        }
        q += 1;
    }
    out
}

// the value columns
fn value_kinds(values: &[Value]) -> Vec<i64> {
    let mut out = Vec::with_capacity(values.len());
    let mut q = 0;
    while q < values.len() {
        out.push(values[q].kind);
        q += 1;
    }
    out
}

fn value_texts(values: &[Value]) -> Vec<String> {
    let mut out = Vec::with_capacity(values.len());
    let mut q = 0;
    while q < values.len() {
        out.push(copy_text(&values[q].text));
        q += 1;
    }
    out
}

// parseFlatYaml(text) as one entry per field (LMAPAH-G1)
pub fn parse_flat_yaml_keys(text: &str) -> Vec<String> {
    parse_flat_yaml(text, 0, text.len() as i64).keys
}

pub fn parse_flat_yaml_kinds(text: &str) -> Vec<i64> {
    value_kinds(&parse_flat_yaml(text, 0, text.len() as i64).values)
}

pub fn parse_flat_yaml_texts(text: &str) -> Vec<String> {
    value_texts(&parse_flat_yaml(text, 0, text.len() as i64).values)
}

pub fn parse_flat_yaml_items(text: &str) -> Vec<String> {
    live_items(parse_flat_yaml(text, 0, text.len() as i64))
}

pub fn parse_flat_yaml_owners(text: &str) -> Vec<i64> {
    live_owners(parse_flat_yaml(text, 0, text.len() as i64))
}

pub fn parse_flat_yaml_broken(text: &str) -> bool {
    parse_flat_yaml(text, 0, text.len() as i64).broken
}

// ---------------------------------------------------------------- splitFrontmatter
// has: a front block t[lo..hi] was found; body: where the body starts (the text after a leading BOM when there is none)
pub struct Span {
    pub has: bool,
    pub lo: i64,
    pub hi: i64,
    pub body: i64,
}

// `\r\n|\n|\r` at k: its length, or 0
fn newline_at(t: &str, k: i64) -> i64 {
    let s = t.as_bytes();
    let n = t.len() as i64;
    if k >= n {
        return 0;
    }
    if s[k as usize] == 13 {
        if k + 1 < n && s[(k + 1) as usize] == 10 {
            return 2;
        }
        return 1;
    }
    if s[k as usize] == 10 {
        return 1;
    }
    0
}

// (?:---|\.\.\.)[ \t]*(?:\r\n|\n|\r|$) at k: the end, or -1
fn close_tail(t: &str, k: i64) -> i64 {
    let s = t.as_bytes();
    let n = t.len() as i64;
    if k + 3 > n {
        return -1;
    }
    let c = s[k as usize];
    if !((c == 45 || c == 46) && s[(k + 1) as usize] == c && s[(k + 2) as usize] == c) {
        return -1;
    }
    let mut m = k + 3;
    while m < n && (s[m as usize] == 32 || s[m as usize] == 9) {
        m += 1;
    }
    if m == n {
        return m;
    }
    let nl = newline_at(t, m);
    if nl == 0 {
        return -1;
    }
    m + nl
}

fn split_span(raw: &str) -> Span {
    let s = raw.as_bytes();
    let n = raw.len() as i64;
    let mut from = 0;
    if n >= 3 && s[0] == 239 && s[1] == 187 && s[2] == 191 {
        from = 3;
    }
    // /^---[ \t]*(?:\r\n|\n|\r)/
    if !(n - from >= 3 && s[from as usize] == 45 && s[(from + 1) as usize] == 45 && s[(from + 2) as usize] == 45) {
        return Span { has: false, lo: 0, hi: 0, body: from };
    }
    let mut m = from + 3;
    while m < n && (s[m as usize] == 32 || s[m as usize] == 9) {
        m += 1;
    }
    let nl = newline_at(raw, m);
    if nl == 0 {
        return Span { has: false, lo: 0, hi: 0, body: from };
    }
    let rest = m + nl;
    // /(?:^|\r\n|\n|\r)(?:---|\.\.\.)[ \t]*(?:\r\n|\n|\r|$)/ on raw[rest..], leftmost
    let mut p = rest;
    while p <= n {
        if p == rest {
            let e = close_tail(raw, p);
            if e >= 0 {
                return Span { has: true, lo: rest, hi: p, body: e };
            }
        }
        let nl = newline_at(raw, p);
        if nl > 0 {
            let e = close_tail(raw, p + nl);
            if e >= 0 {
                return Span { has: true, lo: rest, hi: p, body: e };
            }
        }
        p += 1;
    }
    Span { has: false, lo: 0, hi: 0, body: from }
}

// splitFrontmatter(raw) as one entry per field: `front` present, `body`, and the front's parseFlatYaml fields (empty
// when there is no front)
pub fn split_frontmatter_has_front(raw: &str) -> bool {
    split_span(raw).has
}

pub fn split_frontmatter_body(raw: &str) -> String {
    let sp = split_span(raw);
    raw[sp.body as usize..].to_string()
}

pub fn split_frontmatter_keys(raw: &str) -> Vec<String> {
    let sp = split_span(raw);
    parse_flat_yaml(raw, sp.lo, sp.hi).keys
}

pub fn split_frontmatter_kinds(raw: &str) -> Vec<i64> {
    let sp = split_span(raw);
    value_kinds(&parse_flat_yaml(raw, sp.lo, sp.hi).values)
}

pub fn split_frontmatter_texts(raw: &str) -> Vec<String> {
    let sp = split_span(raw);
    value_texts(&parse_flat_yaml(raw, sp.lo, sp.hi).values)
}

pub fn split_frontmatter_items(raw: &str) -> Vec<String> {
    let sp = split_span(raw);
    live_items(parse_flat_yaml(raw, sp.lo, sp.hi))
}

pub fn split_frontmatter_owners(raw: &str) -> Vec<i64> {
    let sp = split_span(raw);
    live_owners(parse_flat_yaml(raw, sp.lo, sp.hi))
}

pub fn split_frontmatter_broken(raw: &str) -> bool {
    let sp = split_span(raw);
    parse_flat_yaml(raw, sp.lo, sp.hi).broken
}

// ---------------------------------------------------------------- textOf, listOf, flagOf, detailOf
// value = (kind, text, items): kind -1 undefined, 0 text, 1 list
pub fn text_of(kind: i64, text: &str) -> String {
    if kind == 0 {
        let a = trim_start(text, 0, text.len() as i64);
        let e = trim_end(text, a, text.len() as i64);
        return text[a as usize..e as usize].to_string();
    }
    String::new()
}

pub fn list_of(kind: i64, text: &str, items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if kind == 1 {
        let mut q = 0;
        while q < items.len() {
            if text_len(&items[q]) > 0 {
                out.push(copy_text(&items[q]));
            }
            q += 1;
        }
        return out;
    }
    let t = text_of(kind, text);
    if t.len() > 0 {
        out.push(t);
    }
    out
}

// textOf(value).toLowerCase() === 'true' over the trimmed text: no non-ASCII char lowers to t, r, u or e (README KD-2)
pub fn flag_of(kind: i64, text: &str) -> bool {
    if kind != 0 {
        return false;
    }
    let s = text.as_bytes();
    let a = trim_start(text, 0, text.len() as i64);
    let e = trim_end(text, a, text.len() as i64);
    e - a == 4 && (s[a as usize] == 116 || s[a as usize] == 84) && (s[(a + 1) as usize] == 114 || s[(a + 1) as usize] == 82)
        && (s[(a + 2) as usize] == 117 || s[(a + 2) as usize] == 85) && (s[(a + 3) as usize] == 101 || s[(a + 3) as usize] == 69)
}

pub fn detail_limit() -> i64 {
    200
}

fn is_control(c: u8) -> bool {
    c < 32 || c == 127
}

// `Array.isArray(value) ? value.join(', ') : value ?? ''`
fn joined_of(kind: i64, text: &str, items: &[String]) -> String {
    if kind == 1 {
        let mut out = String::new();
        let mut q = 0;
        while q < items.len() {
            if out.len() as i64 + 2 + text_len(&items[q]) >= LIST_LIMIT {
                return out;
            }
            if q > 0 {
                out.push_str(", ");
            }
            out = push_text(out, &items[q]);
            q += 1;
        }
        return out;
    }
    if kind == 0 {
        return copy_text(text);
    }
    String::new()
}

// .replace(/[\u0000-\u001f\u007f]+/g, ' ')
fn clean_controls(t: &str) -> String {
    let b = t.as_bytes();
    let n = t.len() as i64;
    let mut out = String::with_capacity(t.len());
    let mut a = 0;
    let mut k = 0;
    while k < n {
        if is_control(b[k as usize]) {
            out.push_str(&t[a as usize..k as usize]);
            out.push(' ');
            k += 1;
            a = k;
            while k < n && is_control(b[k as usize]) {
                k += 1;
            }
            a = k;
        } else {
            k += 1;
        }
    }
    out.push_str(&t[a as usize..n as usize]);
    out
}

// [...clean.trim()].slice(0, DETAIL_LIMIT).join(''): code points
fn cut_points(clean: &str) -> String {
    let a = trim_start(clean, 0, clean.len() as i64);
    let e = trim_end(clean, a, clean.len() as i64);
    let s = clean.as_bytes();
    let mut points: i64 = 0;
    let mut k = a;
    while k < e {
        if s[k as usize] < 128 || s[k as usize] >= 192 {
            if points == detail_limit() {
                break;
            }
            points += 1;
        }
        k += 1;
    }
    clean[a as usize..k as usize].to_string()
}

// detailOf(value): '' for undefined (a defined detail is never empty)
pub fn detail_of(kind: i64, text: &str, items: &[String]) -> String {
    let joined = joined_of(kind, text, items);
    let clean = clean_controls(&joined);
    cut_points(&clean)
}

// ---------------------------------------------------------------- aiderReads
pub fn aider_reads(text: &str) -> Vec<String> {
    let f = parse_flat_yaml(text, 0, text.len() as i64);
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < f.keys.len() {
        if f.keys[k] == "read" {
            break;
        }
        k += 1;
    }
    if k == f.keys.len() {
        return out;
    }
    if f.values[k].kind == 1 {
        let mut q = 0;
        while q < f.items.len() {
            if f.owners[q] == k as i64 && text_len(&f.items[q]) > 0 {
                out.push(copy_text(&f.items[q]));
            }
            q += 1;
        }
        return out;
    }
    if f.values[k].text.len() > 0 {
        out.push(copy_text(&f.values[k].text));
    }
    out
}
