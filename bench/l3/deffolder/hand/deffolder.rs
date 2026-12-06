// LMAP-NR hand Rust: pure parts of src/backend/project-default-folder.ts at Lair ec8f9b03 (default folder name and the
// default-folder pick). Walks bytes as u8 / usize and never widens to i64 (LMAPHE-S1); the i64 entry values are the
// boundary only.

// UTF-16 cap of `slice(0, 60)` (23)
fn name_units() -> usize { 60 }

// Byte length of a char at `i` that the TS turns into a space: U+0000..U+001F, U+007F..U+009F, U+2028, U+2029 (21-22).
fn ctl_len(s: &[u8], i: usize) -> usize {
    let c = s[i];
    if c <= 31 || c == 127 { return 1; }
    if c == 0xC2 && i + 1 < s.len() && s[i + 1] >= 0x80 && s[i + 1] <= 0x9F { return 2; }
    if c == 0xE2 && i + 2 < s.len() && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) { return 3; }
    0
}

// Byte length of a char at `i` that is a control char above or JS trim white space (23 `trim`): space, U+00A0, U+1680,
// U+2000..U+200A, U+202F, U+205F, U+3000, U+FEFF (U+2028 / U+2029 and the controls come from ctl_len).
fn blank_len(s: &[u8], i: usize) -> usize {
    let k = ctl_len(s, i);
    if k > 0 { return k; }
    let c = s[i];
    if c == 32 { return 1; }
    if c == 0xC2 && i + 1 < s.len() && s[i + 1] == 0xA0 { return 2; }
    if i + 2 < s.len() {
        let (d, e) = (s[i + 1], s[i + 2]);
        if c == 0xE1 && d == 0x9A && e == 0x80 { return 3; }
        if c == 0xE2 && d == 0x80 && (e <= 0x8A || e == 0xAF) { return 3; }
        if c == 0xE2 && d == 0x81 && e == 0x9F { return 3; }
        if c == 0xE3 && d == 0x80 && e == 0x80 { return 3; }
        if c == 0xEF && d == 0xBB && e == 0xBF { return 3; }
    }
    0
}

// Byte length of a blank char that ends at `i` (> lo), 0 when the char before `i` is not blank.
fn blank_back(s: &[u8], lo: usize, i: usize) -> usize {
    let c = s[i - 1];
    if c <= 32 || c == 127 { return 1; }
    if i - lo >= 2 && s[i - 2] == 0xC2 && s[i - 1] >= 0x80 && s[i - 1] <= 0xA0 { return 2; }
    if i - lo >= 3 && blank_len(s, i - 3) == 3 { return 3; }
    0
}

fn trim_lo(s: &[u8], lo: usize, hi: usize) -> usize {
    let mut at = lo;
    while at < hi {
        let k = blank_len(s, at);
        if k == 0 || at + k > hi { break; }
        at += k;
    }
    at
}

fn trim_hi(s: &[u8], lo: usize, hi: usize) -> usize {
    let mut end = hi;
    while end > lo {
        let k = blank_back(s, lo, end);
        if k == 0 { break; }
        end -= k;
    }
    end
}

// First byte of the char that would carry the text past `name_units()` UTF-16 units (a pair is never split: KD-2).
fn cap_end(s: &[u8], lo: usize, hi: usize) -> usize {
    let mut u = 0usize;
    let mut i = lo;
    while i < hi {
        let c = s[i];
        if c < 128 || c >= 192 {
            let w = if c >= 240 { 2 } else { 1 };
            if u + w > name_units() { return i; }
            u += w;
        }
        i += 1;
    }
    hi
}

// Append text[a..b] when it is a char range (it always is for the cuts above).
fn push_span(out: &mut String, text: &str, a: usize, b: usize) {
    if text.is_char_boundary(a) && text.is_char_boundary(b) {
        out.push_str(&text[a..b]);
    }
}

// defaultFolderName (20-24) on an NFC-normalised name (the host normalises: LG-19, KD-1).
pub fn default_name(name: &str) -> String {
    let s = name.as_bytes();
    let lo = trim_lo(s, 0, s.len());
    let hi = trim_hi(s, lo, s.len());
    let cut = cap_end(s, lo, hi);
    let end = trim_hi(s, lo, cut);
    if lo >= end { return "\u{d504}\u{b85c}\u{c81d}\u{d2b8}".to_owned(); }
    let mut out = String::with_capacity(end - lo);
    let mut run = lo;
    let mut i = lo;
    while i < end {
        let k = ctl_len(s, i);
        if k > 0 && i + k <= end {
            push_span(&mut out, name, run, i);
            out.push(' ');
            i += k;
            run = i;
        } else {
            i += 1;
        }
    }
    if run < end {
        push_span(&mut out, name, run, end);
    }
    out
}

// Byte range of element `k` of a joined text, an empty range when the host's ends are not a valid range (never reached).
fn span(joined: &str, ends: &[i64], k: usize) -> (usize, usize) {
    let lo = if k == 0 { 0 } else { ends[k - 1] };
    let hi = ends[k];
    if 0 <= lo && lo <= hi && hi as usize <= joined.len() && joined.is_char_boundary(lo as usize) && joined.is_char_boundary(hi as usize) {
        (lo as usize, hi as usize)
    } else {
        (0, 0)
    }
}

// The earliest candidate (createdAt, then id, by byte order) among the folders with a path that no other project took
// and whose flag is set: -1 when there is none. One left-to-right scan keeping the best equals the TS keep-earliest loops.
fn scan(flags: &[i64], has_path: &[i64], taken: &[i64], created: &str, created_ends: &[i64], ids: &str, id_ends: &[i64]) -> i64 {
    let mut best: i64 = -1;
    let mut best_created = (0usize, 0usize);
    let mut best_id = (0usize, 0usize);
    let mut k = 0usize;
    while k < flags.len() {
        if has_path[k] != 0 && taken[k] == 0 && flags[k] != 0 {
            let c = span(created, created_ends, k);
            let d = span(ids, id_ends, k);
            let mut better = best < 0;
            if !better {
                match created.as_bytes()[c.0..c.1].cmp(&created.as_bytes()[best_created.0..best_created.1]) {
                    std::cmp::Ordering::Less => better = true,
                    std::cmp::Ordering::Equal => better = ids.as_bytes()[d.0..d.1] < ids.as_bytes()[best_id.0..best_id.1],
                    std::cmp::Ordering::Greater => {}
                }
            }
            if better {
                best = k as i64;
                best_created = c;
                best_id = d;
            }
        }
        k += 1;
    }
    best
}

// defaultFolderFor selection (43-69) as a verdict. -1 create; else `index * 4 + kind` with kind 0 reuse the folder
// the owner's defaultFolderId names (no link), 1 the earliest exact path match (link), 2 the earliest real path match
// (link; only when there is no exact match). `default_index` is the host's Map lookup of defaultFolderId (-1 none).
pub fn pick_folder(default_index: i64, has_path: &[i64], taken: &[i64], exact: &[i64], real_match: &[i64],
                   created_joined: &str, created_ends: &[i64], ids_joined: &str, id_ends: &[i64]) -> i64 {
    if default_index >= 0 && (default_index as usize) < has_path.len() { return default_index * 4; }
    let e = scan(exact, has_path, taken, created_joined, created_ends, ids_joined, id_ends);
    if e >= 0 { return e * 4 + 1; }
    let r = scan(real_match, has_path, taken, created_joined, created_ends, ids_joined, id_ends);
    if r >= 0 { return r * 4 + 2; }
    -1
}
