// LMAP-BF / ADS hand Rust: Lair 7afd7290 src/backend/migrate/other-tool-rules.ts (RULE_PLACES path and shape columns,
// lowerLast, the four derived rule tables, pointsAtToolRule, splitInline, stripComment, scalar, parseFlatYaml,
// splitFrontmatter, textOf, listOf, flagOf, DETAIL_LIMIT, detailOf, aiderReads). Same behaviour as the TS, written
// first; root.pruv follows it fn by fn. Text is UTF-8; every JS test in these pieces is on ASCII chars, so a byte walk
// gives the same cuts. `trim()`, `trimStart()` and `\s` are ASCII here (README KD-1), `toLowerCase()` is ASCII (KD-2),
// and `__proto__` is a plain key (KD-3). `Frontmatter.values` is a Vec in insertion order; a repeated key overwrites
// in place.
#![allow(dead_code)]

// Texts shorter than this (Pruv vec_push / string_push_str room); only the list join checks it.
pub const LIST_LIMIT: usize = 1073741824;

// ---------------------------------------------------------------- RULE_PLACES (path and shape columns)
pub enum RuleShape {
    File,
    Tree,
    FileOrTree,
    ModeTree,
    ModeFile,
    Aider,
}

pub struct RulePlace {
    pub path: String,
    pub shape: RuleShape,
}

fn add_place(mut out: Vec<RulePlace>, path: &str, shape: RuleShape) -> Vec<RulePlace> {
    out.push(RulePlace { path: path.to_string(), shape });
    out
}

pub fn rule_places() -> Vec<RulePlace> {
    let mut out: Vec<RulePlace> = Vec::with_capacity(30);
    out = add_place(out, ".cursor/rules", RuleShape::Tree);
    out = add_place(out, ".cursorrules", RuleShape::File);
    out = add_place(out, ".cursor/rules", RuleShape::Tree);
    out = add_place(out, ".windsurf/rules", RuleShape::Tree);
    out = add_place(out, ".windsurfrules", RuleShape::File);
    out = add_place(out, ".codeium/windsurf/memories/global_rules.md", RuleShape::File);
    out = add_place(out, ".devin/rules", RuleShape::Tree);
    out = add_place(out, ".devin/global_rules.md", RuleShape::File);
    out = add_place(out, ".devin/rules", RuleShape::Tree);
    out = add_place(out, ".devin/global_rules.md", RuleShape::File);
    out = add_place(out, "AGENTS.md", RuleShape::File);
    out = add_place(out, "GEMINI.md", RuleShape::File);
    out = add_place(out, ".gemini/GEMINI.md", RuleShape::File);
    out = add_place(out, ".github/copilot-instructions.md", RuleShape::File);
    out = add_place(out, ".github/instructions", RuleShape::Tree);
    out = add_place(out, "copilot-instructions.md", RuleShape::File);
    out = add_place(out, "instructions", RuleShape::Tree);
    out = add_place(out, ".aider.conf.yml", RuleShape::Aider);
    out = add_place(out, ".aider.conf.yml", RuleShape::Aider);
    out = add_place(out, ".clinerules", RuleShape::FileOrTree);
    out = add_place(out, ".cline/rules", RuleShape::Tree);
    out = add_place(out, "Documents/Cline/Rules", RuleShape::Tree);
    out = add_place(out, ".cline/rules", RuleShape::Tree);
    out = add_place(out, "Cline/Rules", RuleShape::Tree);
    out = add_place(out, ".roo/rules", RuleShape::Tree);
    out = add_place(out, ".roorules", RuleShape::File);
    out = add_place(out, ".roo/rules-", RuleShape::ModeTree);
    out = add_place(out, ".roorules-", RuleShape::ModeFile);
    out = add_place(out, ".roo/rules", RuleShape::Tree);
    out = add_place(out, ".roo/rules-", RuleShape::ModeTree);
    out
}

// shape 'file' | 'file-or-tree' | 'mode-file'
fn is_named_file(shape: &RuleShape) -> bool {
    match shape {
        RuleShape::File | RuleShape::FileOrTree | RuleShape::ModeFile => true,
        RuleShape::Tree | RuleShape::ModeTree | RuleShape::Aider => false,
    }
}

fn is_mode_file(shape: &RuleShape) -> bool {
    match shape {
        RuleShape::ModeFile => true,
        RuleShape::File | RuleShape::Tree | RuleShape::FileOrTree | RuleShape::ModeTree | RuleShape::Aider => false,
    }
}

// shape 'tree' | 'file-or-tree'
fn is_tree(shape: &RuleShape) -> bool {
    match shape {
        RuleShape::Tree | RuleShape::FileOrTree => true,
        RuleShape::File | RuleShape::ModeTree | RuleShape::ModeFile | RuleShape::Aider => false,
    }
}

fn is_mode_tree(shape: &RuleShape) -> bool {
    match shape {
        RuleShape::ModeTree => true,
        RuleShape::File | RuleShape::Tree | RuleShape::FileOrTree | RuleShape::ModeFile | RuleShape::Aider => false,
    }
}

// ---------------------------------------------------------------- path pieces
fn is_upper(b: u8) -> bool {
    b >= 65 && b <= 90
}

// out + t with ASCII upper case lowered (KD-2)
fn push_lower(mut out: String, t: &str) -> String {
    let b = t.as_bytes();
    let mut a: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        if is_upper(b[k]) {
            out.push_str(&t[a..k]);
            out.push((b[k] + 32) as char);
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&t[a..]);
    out
}

// path.split('/').pop()!.toLowerCase()
fn lower_last(path: &str) -> String {
    let b = path.as_bytes();
    let mut k: usize = b.len();
    while k > 0 && b[k - 1] != 47 {
        k -= 1;
    }
    push_lower(String::with_capacity(b.len() - k), &path[k..])
}

// a Set: a Vec and a linear find
fn has_text(v: &[String], s: &str) -> bool {
    let mut q: usize = 0;
    while q < v.len() {
        if v[q] == s {
            return true;
        }
        q += 1;
    }
    false
}

pub fn rule_file_names() -> Vec<String> {
    let places = rule_places();
    let mut out: Vec<String> = Vec::new();
    let mut k: usize = 0;
    while k < places.len() {
        let p = &places[k];
        if is_named_file(&p.shape) && p.path != "AGENTS.md" {
            let name = lower_last(&p.path);
            if !has_text(&out, &name) {
                out.push(name);
            }
        }
        k += 1;
    }
    out
}

pub fn rule_file_prefixes() -> Vec<String> {
    let places = rule_places();
    let mut out: Vec<String> = Vec::new();
    let mut k: usize = 0;
    while k < places.len() {
        let p = &places[k];
        if is_mode_file(&p.shape) {
            out.push(lower_last(&p.path));
        }
        k += 1;
    }
    out
}

// `/${place.path.toLowerCase()}/` (tree, file-or-tree) and `/${place.path.toLowerCase()}` (mode-tree), dot paths only
fn dir_piece(path: &str, close: bool) -> String {
    let mut out = String::with_capacity(path.len() + 2);
    out.push('/');
    out = push_lower(out, path);
    if close {
        out.push('/');
    }
    out
}

pub fn rule_dir_fragments() -> Vec<String> {
    let places = rule_places();
    let mut out: Vec<String> = Vec::new();
    let mut k: usize = 0;
    while k < places.len() {
        let p = &places[k];
        if is_tree(&p.shape) && starts_at(&p.path, 0, ".") {
            out.push(dir_piece(&p.path, true));
        }
        k += 1;
    }
    out
}

pub fn rule_dir_prefixes() -> Vec<String> {
    let places = rule_places();
    let mut out: Vec<String> = Vec::new();
    let mut k: usize = 0;
    while k < places.len() {
        let p = &places[k];
        if is_mode_tree(&p.shape) && starts_at(&p.path, 0, ".") {
            out.push(dir_piece(&p.path, false));
        }
        k += 1;
    }
    out
}

// t[at..] starts with p
fn starts_at(t: &str, at: usize, p: &str) -> bool {
    let (a, b) = (t.as_bytes(), p.as_bytes());
    if b.len() > a.len() - at {
        return false;
    }
    let mut q: usize = 0;
    while q < b.len() {
        if a[at + q] != b[q] {
            return false;
        }
        q += 1;
    }
    true
}

// t.includes(p)
fn includes(t: &str, p: &str) -> bool {
    let mut at: usize = 0;
    while at <= t.len() {
        if starts_at(t, at, p) {
            return true;
        }
        at += 1;
    }
    false
}

pub fn points_at_tool_rule(real_path: &str) -> bool {
    let b = real_path.as_bytes();
    let mut path = String::with_capacity(b.len() + 1);
    path.push('/');
    let mut a: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        if b[k] == 92 {
            path = push_lower(path, &real_path[a..k]);
            path.push('/');
            a = k + 1;
        }
        k += 1;
    }
    path = push_lower(path, &real_path[a..]);
    let name = lower_last(&path);
    let names = rule_file_names();
    if has_text(&names, &name) {
        return true;
    }
    let prefixes = rule_file_prefixes();
    let mut q: usize = 0;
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

// the length of the leading white space
fn trim_start(s: &str) -> usize {
    let b = s.as_bytes();
    let mut k: usize = 0;
    while k < b.len() && is_space(b[k]) {
        k += 1;
    }
    k
}

// the end of s[lo..] without its trailing white space
fn trim_end(s: &str, lo: usize) -> usize {
    let b = s.as_bytes();
    let mut k: usize = b.len();
    while k > lo && is_space(b[k - 1]) {
        k -= 1;
    }
    k
}

fn trim_copy(s: &str) -> String {
    let a = trim_start(s);
    let e = trim_end(s, a);
    s[a..e].to_string()
}

// JS `.` does not match U+2028 / U+2029 (E2 80 A8 / A9), so `(.*)$` fails on a line holding one
fn has_line_sep(s: &str) -> bool {
    let b = s.as_bytes();
    let mut k: usize = 0;
    while k + 2 < b.len() {
        if b[k] == 226 && b[k + 1] == 128 && (b[k + 2] == 168 || b[k + 2] == 169) {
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
fn text_len(s: &str) -> usize {
    s.len()
}

// append a `Vec<String>` element to an owned text (same rule)
fn push_text(mut out: String, s: &str) -> String {
    out.push_str(s);
    out
}

// the length of a leading byte order mark (U+FEFF, EF BB BF)
fn bom_len(s: &str) -> usize {
    let b = s.as_bytes();
    if b.len() >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191 {
        return 3;
    }
    0
}

// ---------------------------------------------------------------- splitInline, stripComment, scalar
pub fn split_inline(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut quote: u8 = 0;
    let mut start: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == 34 || c == 39 {
            quote = c;
        } else if c == 44 {
            out.push(text[start..k].to_string());
            start = k + 1;
        }
        k += 1;
    }
    out.push(text[start..].to_string());
    out
}

// stripComment(raw): the text before the comment, a view of raw
pub fn strip_comment(raw: &str) -> &str {
    let b = raw.as_bytes();
    let mut quote: u8 = 0;
    let mut last: u8 = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        if quote != 0 {
            if c == 92 && quote == 34 {
                k += 1;
            } else if c == quote {
                quote = 0;
            }
        } else if (c == 34 || c == 39) && (last == 0 || last == 91 || last == 44) {
            quote = c;
        } else if c == 35 && (k == 0 || is_space(b[k - 1])) {
            return &raw[..k];
        }
        if !is_space(c) {
            last = c;
        }
        k += 1;
    }
    raw
}

// The `"` case's `.replace(/\\"/g, '"')` never finds a `"` (the slice ends at the first one), so it is the plain slice
// (README).
pub fn scalar(raw: &str) -> String {
    let a = trim_start(raw);
    let value = &raw[a..trim_end(raw, a)];
    let b = value.as_bytes();
    if b.len() > 0 && (b[0] == 34 || b[0] == 39) {
        let mut k: usize = 1;
        while k < b.len() && b[k] != b[0] {
            k += 1;
        }
        if k < b.len() {
            return value[1..k].to_string();
        }
    }
    let mut e: usize = b.len();
    let mut k: usize = 0;
    while k + 1 < b.len() {
        if is_space(b[k]) && b[k + 1] == 35 {
            e = trim_end(&value[..k], 0);
            break;
        }
        k += 1;
    }
    value[..e].to_string()
}

// ---------------------------------------------------------------- parseFlatYaml
pub enum FrontValue {
    Text(String),
    List(Vec<String>),
}

pub struct Entry {
    pub key: String,
    pub value: FrontValue,
}

pub struct Frontmatter {
    pub values: Vec<Entry>,
    pub broken: bool,
}

fn find_key(values: &[Entry], key: &str) -> Option<usize> {
    let mut k: usize = 0;
    while k < values.len() {
        if values[k].key == key {
            return Some(k);
        }
        k += 1;
    }
    None
}

// `values[key] = value`: a JS object keeps the first insertion position and the last value
fn set_value(f: &mut Frontmatter, key: &str, value: FrontValue) {
    match find_key(&f.values, key) {
        Some(at) => {
            f.values[at].value = value;
        }
        None => {
            f.values.push(Entry { key: key.to_string(), value });
        }
    }
}

// `\r\n|\n|\r` at k: its end
fn newline_end(t: &str, k: usize) -> Option<usize> {
    let b = t.as_bytes();
    if k >= b.len() {
        return None;
    }
    if b[k] == 13 {
        if k + 1 < b.len() && b[k + 1] == 10 {
            return Some(k + 2);
        }
        return Some(k + 1);
    }
    if b[k] == 10 {
        return Some(k + 1);
    }
    None
}

// the end of the line of `split(/\r\n|\n|\r/)` that starts at `from`
fn line_end(t: &str, from: usize) -> usize {
    let b = t.as_bytes();
    let mut k = from;
    while k < b.len() && b[k] != 10 && b[k] != 13 {
        k += 1;
    }
    k
}

// the start of the line after the one ending at `end`; len + 1 after the last line
fn next_line(t: &str, end: usize) -> usize {
    match newline_end(t, end) {
        Some(next) => next,
        None => t.len() + 1,
    }
}

// `!line.trim() || line.trimStart().startsWith('#')`
fn skip_line(line: &str) -> bool {
    let s = trim_start(line);
    s == line.len() || line.as_bytes()[s] == 35
}

fn is_key_first(c: u8) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95
}

fn is_key_char(c: u8) -> bool {
    is_key_first(c) || (c >= 48 && c <= 57) || c == 46 || c == 45 || c == 32
}

// the first `:` at or after `from`
fn find_colon(line: &str, from: usize) -> Option<usize> {
    let b = line.as_bytes();
    let mut c = from;
    while c < b.len() {
        if b[c] == 58 {
            return Some(c);
        }
        c += 1;
    }
    None
}

// /^([A-Za-z_][\w.\- ]*?)\s*:/: the key end. The key cannot hold `:`, so the colon is the first one; the lazy key
// leaves the trailing white space to `\s*`.
fn key_end(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    match find_colon(line, 0) {
        None => None,
        Some(c) => {
            let e = trim_end(&line[..c], 0);
            if e == 0 || !is_key_first(b[0]) {
                return None;
            }
            let mut k: usize = 1;
            while k < e {
                if !is_key_char(b[k]) {
                    return None;
                }
                k += 1;
            }
            Some(e)
        }
    }
}

// the rest of that match, `:(?:[ \t]+(.*))?$`: the start of group 2 (the line end when it is absent or empty)
fn value_start(line: &str, e: usize) -> Option<usize> {
    let b = line.as_bytes();
    match find_colon(line, e) {
        None => None,
        Some(c) => {
            let mut v = c + 1;
            if v == b.len() {
                return Some(v);
            }
            if b[v] != 32 && b[v] != 9 {
                return None;
            }
            while v < b.len() && (b[v] == 32 || b[v] == 9) {
                v += 1;
            }
            if has_line_sep(&line[v..]) {
                return None;
            }
            Some(v)
        }
    }
}

// /^\s*-(?:\s+(.*))?$/: the start of group 1 (the line end when absent or empty)
fn item_start(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let m = trim_start(line);
    if m >= b.len() || b[m] != 45 {
        return None;
    }
    if m + 1 == b.len() {
        return Some(b.len());
    }
    if !is_space(b[m + 1]) {
        return None;
    }
    let v = m + 1 + trim_start(&line[m + 1..]);
    if has_line_sep(&line[v..]) {
        return None;
    }
    Some(v)
}

// /^[|>][+-]?\d?$/
fn is_block_head(head: &str) -> bool {
    let b = head.as_bytes();
    if b.len() == 0 || (b[0] != 124 && b[0] != 62) {
        return false;
    }
    let mut p: usize = 1;
    if p < b.len() && (b[p] == 43 || b[p] == 45) {
        p += 1;
    }
    if p < b.len() && b[p] >= 48 && b[p] <= 57 {
        p += 1;
    }
    p == b.len()
}

// an empty value: the `- item` lines that follow are a list; none makes it ''. Returns where the next key line is read.
fn block_list(f: &mut Frontmatter, text: &str, key: &str, from: usize) -> usize {
    let mut items: Vec<String> = Vec::new();
    let mut cursor = from;
    while cursor <= text.len() {
        let end = line_end(text, cursor);
        let line = &text[cursor..end];
        let next = next_line(text, end);
        if skip_line(line) {
            cursor = next;
            continue;
        }
        match item_start(line) {
            None => {
                break;
            }
            Some(v) => {
                items.push(scalar(&line[v..]));
                cursor = next;
            }
        }
    }
    if items.len() > 0 {
        set_value(f, key, FrontValue::List(items));
        return cursor;
    }
    set_value(f, key, FrontValue::Text(String::new()));
    from
}

// `|` / `>`: the indented lines that follow, trimmed and joined by '\n' (leading and trailing blank lines dropped)
fn block_text(f: &mut Frontmatter, text: &str, key: &str, from: usize) -> usize {
    let mut out = String::new();
    let mut pending: usize = 0;
    let mut cursor = from;
    while cursor <= text.len() {
        let end = line_end(text, cursor);
        let line = &text[cursor..end];
        let a = trim_start(line);
        if a < line.len() && !is_space(line.as_bytes()[0]) {
            break;
        }
        let e = trim_end(line, a);
        if a < e {
            if out.len() > 0 {
                pending += 1;
            }
            while pending > 0 {
                out.push('\n');
                pending -= 1;
            }
            out.push_str(&line[a..e]);
        } else if out.len() > 0 {
            pending += 1;
        }
        cursor = next_line(text, end);
    }
    set_value(f, key, FrontValue::Text(out));
    cursor
}

// `[a, b]`; without the closing `]` the front is broken and the value ''
fn inline_list(f: &mut Frontmatter, key: &str, head: &str) {
    let b = head.as_bytes();
    if b.len() < 2 || b[b.len() - 1] != 93 {
        f.broken = true;
        set_value(f, key, FrontValue::Text(String::new()));
        return;
    }
    let inner = &head[1..b.len() - 1];
    let mut items: Vec<String> = Vec::new();
    if trim_start(inner) < inner.len() {
        let pieces = split_inline(inner);
        let mut q: usize = 0;
        while q < pieces.len() {
            let item = scalar(&pieces[q]);
            if item.len() > 0 {
                items.push(item);
            }
            q += 1;
        }
    }
    set_value(f, key, FrontValue::List(items));
}

// one `key: raw` line whose following lines start at `next`; returns where the next key line is read
fn parse_entry(f: &mut Frontmatter, text: &str, key: &str, raw: &str, next: usize) -> usize {
    let rest = strip_comment(raw);
    let a = trim_start(rest);
    let head = &rest[a..trim_end(rest, a)];
    if head.len() == 0 || head.as_bytes()[0] == 35 {
        return block_list(f, text, key, next);
    }
    if is_block_head(head) {
        return block_text(f, text, key, next);
    }
    if head.as_bytes()[0] == 91 {
        inline_list(f, key, head);
        return next;
    }
    set_value(f, key, FrontValue::Text(scalar(head)));
    next
}

pub fn parse_flat_yaml(text: &str) -> Frontmatter {
    let mut f = Frontmatter { values: Vec::new(), broken: false };
    let mut at = bom_len(text);
    while at <= text.len() {
        let end = line_end(text, at);
        let line = &text[at..end];
        let mut next = next_line(text, end);
        if !skip_line(line) {
            match key_end(line) {
                None => {
                    f.broken = true;
                }
                Some(e) => match value_start(line, e) {
                    None => {
                        f.broken = true;
                    }
                    Some(v) => {
                        next = parse_entry(&mut f, text, &line[..e], &line[v..], next);
                    }
                },
            }
        }
        at = next;
    }
    f
}

// ---------------------------------------------------------------- splitFrontmatter
pub struct SplitFront {
    pub front: Option<Frontmatter>,
    pub body: String,
}

// a front block raw[open_end..close_at]; the body starts at body_at
struct Cut {
    open_end: usize,
    close_at: usize,
    body_at: usize,
}

// (?:---|\.\.\.)[ \t]*(?:\r\n|\n|\r|$) at k: the end
fn close_tail(t: &str, k: usize) -> Option<usize> {
    let b = t.as_bytes();
    if b.len() - k < 3 {
        return None;
    }
    let c = b[k];
    if !((c == 45 || c == 46) && b[k + 1] == c && b[k + 2] == c) {
        return None;
    }
    let mut m = k + 3;
    while m < b.len() && (b[m] == 32 || b[m] == 9) {
        m += 1;
    }
    if m == b.len() {
        return Some(m);
    }
    newline_end(t, m)
}

fn front_cut(raw: &str, from: usize) -> Option<Cut> {
    let b = raw.as_bytes();
    // /^---[ \t]*(?:\r\n|\n|\r)/
    if !(b.len() - from >= 3 && b[from] == 45 && b[from + 1] == 45 && b[from + 2] == 45) {
        return None;
    }
    let mut m = from + 3;
    while m < b.len() && (b[m] == 32 || b[m] == 9) {
        m += 1;
    }
    match newline_end(raw, m) {
        None => None,
        Some(rest) => {
            // /(?:^|\r\n|\n|\r)(?:---|\.\.\.)[ \t]*(?:\r\n|\n|\r|$)/ on raw[rest..], leftmost
            let mut p = rest;
            while p <= b.len() {
                if p == rest {
                    match close_tail(raw, p) {
                        Some(e) => {
                            return Some(Cut { open_end: rest, close_at: p, body_at: e });
                        }
                        None => {}
                    }
                }
                match newline_end(raw, p) {
                    Some(q) => match close_tail(raw, q) {
                        Some(e) => {
                            return Some(Cut { open_end: rest, close_at: p, body_at: e });
                        }
                        None => {}
                    },
                    None => {}
                }
                p += 1;
            }
            None
        }
    }
}

pub fn split_frontmatter(raw: &str) -> SplitFront {
    let from = bom_len(raw);
    match front_cut(raw, from) {
        None => SplitFront { front: None, body: raw[from..].to_string() },
        Some(cut) => SplitFront {
            front: Some(parse_flat_yaml(&raw[cut.open_end..cut.close_at])),
            body: raw[cut.body_at..].to_string(),
        },
    }
}

// ---------------------------------------------------------------- textOf, listOf, flagOf, detailOf
pub fn text_of(value: Option<&FrontValue>) -> String {
    match value {
        Some(FrontValue::Text(text)) => trim_copy(text),
        Some(FrontValue::List(_)) => String::new(),
        None => String::new(),
    }
}

// the non-empty items, in order
fn kept_items(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut q: usize = 0;
    while q < items.len() {
        if text_len(&items[q]) > 0 {
            out.push(copy_text(&items[q]));
        }
        q += 1;
    }
    out
}

// a list of one text, or none for ''
fn one_text(text: String) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if text.len() > 0 {
        out.push(text);
    }
    out
}

pub fn list_of(value: Option<&FrontValue>) -> Vec<String> {
    match value {
        Some(FrontValue::Text(text)) => one_text(trim_copy(text)),
        Some(FrontValue::List(items)) => kept_items(items),
        None => Vec::new(),
    }
}

// `.trim().toLowerCase() === 'true'`: no non-ASCII char lowers to t, r, u or e (README KD-2)
fn is_true_word(text: &str) -> bool {
    let a = trim_start(text);
    let b = text[a..trim_end(text, a)].as_bytes();
    b.len() == 4 && (b[0] == 116 || b[0] == 84) && (b[1] == 114 || b[1] == 82) && (b[2] == 117 || b[2] == 85)
        && (b[3] == 101 || b[3] == 69)
}

pub fn flag_of(value: Option<&FrontValue>) -> bool {
    match value {
        Some(FrontValue::Text(text)) => is_true_word(text),
        Some(FrontValue::List(_)) => false,
        None => false,
    }
}

pub fn detail_limit() -> usize {
    200
}

fn is_control(c: u8) -> bool {
    c < 32 || c == 127
}

// `value.join(', ')`
fn join_items(items: &[String]) -> String {
    let mut out = String::new();
    let mut q: usize = 0;
    while q < items.len() {
        let size = text_len(&items[q]);
        if size >= LIST_LIMIT || out.len() + 2 + size >= LIST_LIMIT {
            return out;
        }
        if q > 0 {
            out.push_str(", ");
        }
        out = push_text(out, &items[q]);
        q += 1;
    }
    out
}

// .replace(/[\u0000-\u001f\u007f]+/g, ' ')
fn clean_controls(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut a: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        if is_control(b[k]) {
            out.push_str(&t[a..k]);
            out.push(' ');
            k += 1;
            while k < b.len() && is_control(b[k]) {
                k += 1;
            }
            a = k;
        } else {
            k += 1;
        }
    }
    out.push_str(&t[a..]);
    out
}

// [...clean.trim()].slice(0, DETAIL_LIMIT).join(''): code points
fn cut_points(clean: &str) -> String {
    let a = trim_start(clean);
    let value = &clean[a..trim_end(clean, a)];
    let b = value.as_bytes();
    let mut points: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        if b[k] < 128 || b[k] >= 192 {
            if points == detail_limit() {
                break;
            }
            points += 1;
        }
        k += 1;
    }
    value[..k].to_string()
}

// `clean ? ... : undefined` over the joined text
fn detail_text(joined: &str) -> Option<String> {
    let clean = clean_controls(joined);
    let cut = cut_points(&clean);
    if cut.len() > 0 {
        return Some(cut);
    }
    None
}

pub fn detail_of(value: Option<&FrontValue>) -> Option<String> {
    match value {
        Some(FrontValue::Text(text)) => {
            if text.len() >= LIST_LIMIT {
                return None;
            }
            detail_text(text)
        }
        Some(FrontValue::List(items)) => detail_text(&join_items(items)),
        None => None,
    }
}

// ---------------------------------------------------------------- aiderReads
pub fn aider_reads(text: &str) -> Vec<String> {
    let mut f = parse_flat_yaml(text);
    match find_key(&f.values, "read") {
        None => Vec::new(),
        Some(at) => match &mut f.values[at].value {
            FrontValue::Text(value) => one_text(std::mem::take(value)),
            FrontValue::List(items) => {
                let taken = std::mem::take(items);
                kept_items(&taken)
            }
        },
    }
}
