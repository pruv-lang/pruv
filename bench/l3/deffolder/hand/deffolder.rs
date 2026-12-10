// LMAP-ACJ hand Rust: pure parts of src/backend/project-default-folder.ts at Lair dc75b4738 (default folder name and
// the default-folder pick). Walks bytes as u8 / usize and never widens to i64 (LMAPHE-S1).

use std::cmp::Ordering;
use std::collections::HashSet;

pub struct Candidate { pub id: String, pub created_at: String, pub has_path: bool, pub exact: bool, pub real: bool }

#[derive(Clone, Copy)]
pub enum Pick { Existing(usize), Exact(usize), Real(usize), Create }

// UTF-16 cap of the TS name cut (23)
const NAME_UNITS: usize = 60;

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

// First byte of the char that would carry the text past NAME_UNITS UTF-16 units (a pair is never split: KD-2).
fn cap_end(s: &[u8], lo: usize, hi: usize) -> usize {
    let mut u = 0usize;
    let mut i = lo;
    while i < hi {
        let c = s[i];
        if c < 128 || c >= 192 {
            let w = if c >= 240 { 2 } else { 1 };
            if u + w > NAME_UNITS { return i; }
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

// `earlier` (50) with both present: createdAt, then id, by byte order (KD-4).
fn earlier(folders: &[Candidate], a: usize, b: usize) -> bool {
    let fa = &folders[a];
    let fb = &folders[b];
    let c = fa.created_at.cmp(&fb.created_at);
    if c != Ordering::Equal {
        return c == Ordering::Less;
    }
    fa.id < fb.id
}

// The earliest folder with a path, not taken by another project, whose exact (or, with `real`, real path) flag is
// set. One left-to-right scan keeping the best equals the TS keep-earliest loops.
fn best(folders: &[Candidate], taken: &HashSet<&str>, real: bool) -> Option<usize> {
    let n = folders.len();
    let mut found: Option<usize> = None;
    let mut i = 0;
    while i < n {
        let f = &folders[i];
        let hit = if real { f.real } else { f.exact };
        if f.has_path && !taken.contains(f.id.as_str()) && hit {
            match found {
                None => found = Some(i),
                Some(b) => {
                    if earlier(folders, i, b) {
                        found = Some(i);
                    }
                }
            }
        }
        i += 1;
    }
    found
}

// defaultFolderFor selection (43-69): the folder the owner's defaultFolderId names, else the earliest exact path
// match, else the earliest real path match, else a new folder. `taken_ids` are the other projects' default ids.
pub fn pick_folder(default_id: &Option<String>, folders: &[Candidate], taken_ids: &[String]) -> Pick {
    let n = folders.len();
    match default_id {
        Some(d) => {
            let mut i = 0;
            while i < n {
                if folders[i].id == *d {
                    return Pick::Existing(i);
                }
                i += 1;
            }
        }
        None => {}
    }
    let mut taken: HashSet<&str> = HashSet::new();
    let mut k = 0;
    while k < taken_ids.len() {
        let t: &str = &taken_ids[k];
        taken.insert(t);
        k += 1;
    }
    if let Some(at) = best(folders, &taken, false) {
        return Pick::Exact(at);
    }
    if let Some(at) = best(folders, &taken, true) {
        return Pick::Real(at);
    }
    Pick::Create
}
