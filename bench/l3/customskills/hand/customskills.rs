pub fn folder_name_ok(s: &str) -> bool {
    if s.is_empty() || s.len() > 128 {
        return false;
    }
    let mut i = 0;
    while i < s.len() {
        let c = s.as_bytes()[i];
        if !(c.is_ascii_alphanumeric() || (i > 0 && matches!(c, b'.' | b'_' | b'-'))) {
            return false;
        }
        i += 1;
    }
    true
}

fn hex_text(s: &str, size: usize, dash: bool) -> bool {
    if s.len() != size {
        return false;
    }
    let mut i = 0;
    while i < s.len() {
        let c = s.as_bytes()[i];
        if !(c.is_ascii_hexdigit() || (dash && c == b'-')) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn utf16_len(s: &str) -> usize {
    let mut units = 0;
    let mut i = 0;
    while i < s.len() {
        let c = s.as_bytes()[i];
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
        }
        i += 1;
    }
    units
}

pub struct CopyVerdict {
    pub valid: bool,
    pub keep_dev: bool,
    pub keep_ino: bool,
}

pub fn copy_ok(path_units: usize, hash: &str, dev: bool, ino: bool) -> CopyVerdict {
    let valid = path_units > 0 && path_units <= 4096 && hex_text(hash, 64, false);
    CopyVerdict { valid, keep_dev: valid && dev, keep_ino: valid && ino }
}

#[derive(Clone, Copy)]
pub enum Engines { None, Claude, Codex, Both }

pub fn engines_of(claude: bool, codex: bool) -> Engines {
    if claude && codex { return Engines::Both; }
    if claude { return Engines::Claude; }
    if codex { return Engines::Codex; }
    Engines::None
}

pub struct RecordFacts {
    pub global: bool,
    pub project: usize,
    pub display: usize,
    pub enabled: bool,
    pub date: bool,
    pub claude: bool,
    pub codex: bool,
}

pub enum Verdict { Keep, Id, Project, Folder, Display, Enabled, Date, Copy }

pub fn record_ok(id: &str, folder: &str, f: RecordFacts) -> Verdict {
    if !hex_text(id, 36, true) { return Verdict::Id; }
    if !f.global && (f.project == 0 || f.project > 64) { return Verdict::Project; }
    if !folder_name_ok(folder) { return Verdict::Folder; }
    if f.display == 0 || f.display > 200 { return Verdict::Display; }
    if !f.enabled { return Verdict::Enabled; }
    if !f.date { return Verdict::Date; }
    if !f.claude && !f.codex { return Verdict::Copy; }
    Verdict::Keep
}

pub fn enabled_of(explicitly_disabled: bool) -> bool {
    !explicitly_disabled
}

pub struct OptionalFields {
    pub key: bool,
    pub path: bool,
}

pub fn optional_fields(key: usize, path: usize) -> OptionalFields {
    OptionalFields { key: key > 0 && key <= 200, path: path > 0 && path <= 4096 }
}

pub fn account_eligible(global: bool, claude: bool, index: usize, valid_id: bool) -> bool {
    global && claude && index < 64 && valid_id
}

pub fn metadata_limit_code(count: usize) -> bool {
    count > 2048
}

pub fn within_project(within: bool, same: bool) -> bool {
    within || same
}

#[derive(Clone, Copy)]
pub struct SummaryRow {
    pub global: bool,
    pub matches: bool,
}

pub fn summarize_keep(rows: &[SummaryRow], include_global: bool) -> Vec<i64> {
    let mut kept = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let row = rows[i];
        if (row.global && include_global) || (!row.global && row.matches) {
            kept.push(i as i64);
        }
        i += 1;
    }
    kept
}

pub fn project_dir(claude: bool, root: &str) -> String {
    let mut out = String::with_capacity(root.len() + 15);
    out.push_str(root);
    if root != "/" { out.push('/'); }
    if claude {
        out.push_str(".claude/skills");
    } else {
        out.push_str(".agents/skills");
    }
    out
}

pub fn dest_for_engine(claude: bool, root: &str, folder: &str) -> String {
    let mut out = project_dir(claude, root);
    out.push('/');
    out.push_str(folder);
    out
}

fn byte(s: &str, i: usize) -> u8 { s.as_bytes()[i] }

fn space(s: &str, i: usize, end: usize) -> usize {
    let c = byte(s, i);
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if end - i >= 2 && c == 194 && byte(s, i + 1) == 160 { return 2; }
    if end - i >= 3 {
        let b = byte(s, i + 1);
        let d = byte(s, i + 2);
        if (c == 225 && b == 154 && d == 128)
            || (c == 226 && b == 128 && ((128..=138).contains(&d) || d == 168 || d == 169 || d == 175))
            || (c == 226 && b == 129 && d == 159)
            || (c == 227 && b == 128 && d == 128)
            || (c == 239 && b == 187 && d == 191)
        {
            return 3;
        }
    }
    0
}

struct Span { lo: usize, hi: usize }

fn trim(s: &str, lo: usize, hi: usize) -> Span {
    let mut i = lo;
    let mut first = hi;
    let mut last = hi;
    while i < hi {
        let w = space(s, i, hi);
        if w == 0 {
            if first == hi { first = i; }
            i += 1;
            last = i;
        } else {
            i += w;
        }
    }
    Span { lo: first, hi: last }
}

fn starts_dash(s: &str, i: usize, end: usize) -> bool {
    end - i >= 3 && byte(s, i) == 45 && byte(s, i + 1) == 45 && byte(s, i + 2) == 45
}

fn name_span(s: &str, lo: usize, hi: usize) -> Span {
    if hi - lo < 5 || byte(s, lo) != 110 || byte(s, lo + 1) != 97
        || byte(s, lo + 2) != 109 || byte(s, lo + 3) != 101 || byte(s, lo + 4) != 58
    {
        return Span { lo: hi, hi };
    }
    let value = trim(s, lo + 5, hi);
    let mut i = value.lo;
    let mut comment = value.hi;
    let mut whitespace = false;
    while i < value.hi {
        let c = byte(s, i);
        if c == 13 || (value.hi - i >= 3 && c == 226 && byte(s, i + 1) == 128
            && (byte(s, i + 2) == 168 || byte(s, i + 2) == 169))
        {
            return Span { lo: hi, hi };
        }
        if whitespace && c == 35 && comment == value.hi { comment = i; }
        let w = space(s, i, value.hi);
        whitespace = w > 0;
        i += if whitespace { w } else { 1 };
    }
    let raw = trim(s, value.lo, comment);
    if raw.hi - raw.lo >= 2 {
        let quote = byte(s, raw.lo);
        if (quote == 34 || quote == 39) && byte(s, raw.hi - 1) == quote {
            return trim(s, raw.lo + 1, raw.hi - 1);
        }
    }
    raw
}

fn cap(s: &str, lo: usize, hi: usize) -> String {
    let mut units = 0;
    let mut i = lo;
    while i < hi {
        let c = byte(s, i);
        let width = if c < 128 { 1 } else if c < 224 { 2 } else if c < 240 { 3 } else { 4 };
        let count = if c >= 240 { 2 } else { 1 };
        if units + count > 200 || hi - i < width { break; }
        units += count;
        i += width;
    }
    s[lo..i].to_owned()
}

pub struct Frontmatter {
    pub display: String,
    pub key: String,
}

pub fn frontmatter(md: &str, fallback: &str) -> Frontmatter {
    let end = md.len();
    let mut lo = 0;
    if end >= 3 && byte(md, 0) == 239 && byte(md, 1) == 187 && byte(md, 2) == 191 { lo = 3; }
    if !starts_dash(md, lo, end) {
        return Frontmatter { display: cap(fallback, 0, fallback.len()), key: fallback.to_owned() };
    }
    lo += 3;
    let mut line = 0;
    let mut selected = Span { lo: 0, hi: 0 };
    while lo <= end && line < 80 {
        if line > 0 && starts_dash(md, lo, end) { break; }
        let mut hi = lo;
        while hi < end && byte(md, hi) != 10 { hi += 1; }
        let mut content_end = hi;
        if hi < end && hi > lo && byte(md, hi - 1) == 13 { content_end -= 1; }
        let name = name_span(md, lo, content_end);
        if name.lo < name.hi { selected = name; }
        line += 1;
        lo = hi + 1;
    }
    if selected.lo < selected.hi {
        return Frontmatter { display: cap(md, selected.lo, selected.hi), key: cap(md, selected.lo, selected.hi) };
    }
    Frontmatter { display: cap(fallback, 0, fallback.len()), key: cap(fallback, 0, fallback.len()) }
}
