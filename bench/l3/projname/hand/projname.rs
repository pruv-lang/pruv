// LMAP-ET hand Rust: Lair 5ee126a9 src/backend/project-relocate/rename.ts (validateRenameName, planRenameTarget) and
// src/backend/requests/projects.ts (projectName, outsideProjectOf, addProject, ensureProject, registerProject,
// removeProjectRecord), decision halves. The host passes NFC text, the trim view, and the fs / path / workspace answers
// as flags (README "Entries"). root.pruv has the same fns in the same order.
#![allow(dead_code)]

// rename refusal codes (validateRenameName order), then planRenameTarget codes
const EMPTY: i64 = 1;
const DOT: i64 = 2;
const SEPARATOR: i64 = 3;
const CONTROL: i64 = 4;
const FORBIDDEN: i64 = 5;
const TRAILING: i64 = 6;
const TOO_LONG: i64 = 7;
const RESERVED: i64 = 8;
const SAME: i64 = 9;
const CASE_ONLY: i64 = 10;
const NOT_DIRECTORY: i64 = 11;
const APP_FOLDER: i64 = 12;
const CONTAINS_PROJECT: i64 = 13;
const OTHER_PROJECT: i64 = 14;
const EXISTS: i64 = 15;
const BROAD: i64 = 16;
// removeProjectRecord per-session flags
const MEMBER: i64 = 1;
const UNLINK: i64 = 2;
const STOP: i64 = 4;

/// NAME_MAX_BYTES (rename.ts:12)
pub fn name_max_bytes() -> i64 {
    255
}

/// projectName cut (projects.ts:40), in UTF-16 units
pub fn name_max_units() -> i64 {
    255
}

/// ASCII whitespace of String.prototype.trim (KD-1: Unicode spaces are kept)
pub fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

/// trim start: first byte that is not whitespace
pub fn trim_lo(name: &str) -> i64 {
    let s = name.as_bytes();
    let mut i = 0usize;
    while i < s.len() && is_ws(s[i]) {
        i += 1;
    }
    i as i64
}

/// trim end at or after lo
pub fn trim_hi(name: &str, lo: i64) -> i64 {
    let s = name.as_bytes();
    let lo = lo as usize;
    let mut j = s.len();
    while j > lo && is_ws(s[j - 1]) {
        j -= 1;
    }
    j as i64
}

pub fn is_sep(c: u8) -> bool {
    c == b'/' || c == b'\\'
}

pub fn is_forbidden(c: u8) -> bool {
    c == b'<' || c == b'>' || c == b':' || c == b'"' || c == b'|' || c == b'?' || c == b'*'
}

/// width of the control char at i: 1 for U+0000-001F / U+007F, 2 for U+0080-009F, 3 for U+2028 / U+2029, else 0
fn control_width(s: &[u8], i: usize) -> usize {
    let c = s[i];
    if c < 32 || c == 127 {
        return 1;
    }
    if c == 0xC2 && i + 1 < s.len() && s[i + 1] >= 0x80 && s[i + 1] <= 0x9F {
        return 2;
    }
    if c == 0xE2 && i + 2 < s.len() && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
        return 3;
    }
    0
}

fn ascii_lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' { c + 32 } else { c }
}

/// validateRenameName (rename.ts:19) on the trimmed NFC view: 0 ok, else the first failing check's code
pub fn rename_code(name: &str, current: &str, reserved: bool) -> i64 {
    let s = name.as_bytes();
    let n = s.len();
    if n == 0 {
        return EMPTY;
    }
    if (n == 1 && s[0] == b'.') || (n == 2 && s[0] == b'.' && s[1] == b'.') {
        return DOT;
    }
    let mut found = 0i64;
    let mut i = 0usize;
    while i < n {
        let c = s[i];
        if is_sep(c) {
            return SEPARATOR;
        }
        if control_width(s, i) > 0 {
            found = CONTROL;
        } else if found == 0 && is_forbidden(c) {
            found = FORBIDDEN;
        }
        i += 1;
    }
    if found != 0 {
        return found;
    }
    if s[n - 1] == b'.' || s[n - 1] == b' ' {
        return TRAILING;
    }
    if n as i64 > name_max_bytes() {
        return TOO_LONG;
    }
    if reserved {
        return RESERVED;
    }
    let t = current.as_bytes();
    if s == t {
        return SAME;
    }
    if n == t.len() {
        let mut k = 0usize;
        while k < n && ascii_lower(s[k]) == ascii_lower(t[k]) {
            k += 1;
        }
        if k == n {
            return CASE_ONLY;
        }
    }
    0
}

/// planRenameTarget (rename.ts:49) after validateRenameName: the host's lstat / canonical / inside / broadKind answers.
/// ids / contains / other are the registered projects in order (contains: some path of it is inside from; other: some
/// path is inside to).
pub fn rename_target_code(name_code: i64, real_dir: bool, holds_workspace: bool, holds_data: bool, in_data: bool,
                          ids: &Vec<String>, id: &str, contains: &[i64], other: &[i64], to_exists: bool, broad: bool) -> i64 {
    if name_code != 0 {
        return name_code;
    }
    if !real_dir {
        return NOT_DIRECTORY;
    }
    if holds_workspace || holds_data || in_data {
        return APP_FOLDER;
    }
    let mut k = 0usize;
    while k < contains.len() {
        if ids[k].as_bytes() != id.as_bytes() {
            if contains[k] != 0 {
                return CONTAINS_PROJECT;
            }
            if other[k] != 0 {
                return OTHER_PROJECT;
            }
        }
        k += 1;
    }
    if to_exists {
        return EXISTS;
    }
    if broad {
        return BROAD;
    }
    0
}

/// projectName cut: byte end of the first name_max_units() UTF-16 units of s[start..end] (4-byte lead 2, other lead 1,
/// continuation 0; KD-3: a pair cut in two is left out whole). A control stays one unit as its U+FFFD.
pub fn name_cut(path: &str, start: i64, end: i64) -> i64 {
    let s = path.as_bytes();
    let mut n = 0i64;
    let mut k = start as usize;
    while k < end as usize {
        let c = s[k];
        if c < 128 || c >= 192 {
            let u = if c >= 240 { 2 } else { 1 };
            if u > name_max_units() - n {
                return k as i64;
            }
            n += u;
        }
        k += 1;
    }
    end
}

/// projectName (projects.ts:38): posix basename (or the whole path), cut at 255 units, controls -> U+FFFD,
/// empty -> '프로젝트'
pub fn project_name(path: &str) -> String {
    let s = path.as_bytes();
    let mut end = s.len();
    while end > 0 && s[end - 1] == b'/' {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && s[start - 1] != b'/' {
        start -= 1;
    }
    if end == 0 {
        start = 0;
        end = s.len();
    }
    if start == end {
        return String::from("프로젝트");
    }
    let cut = name_cut(path, start as i64, end as i64) as usize;
    let mut out = String::with_capacity(cut - start);
    let mut run = start;
    let mut i = start;
    while i < cut {
        let w = control_width(s, i);
        if w > 0 {
            out.push_str(&path[run..i]);
            out.push('\u{FFFD}');
            run = i + w;
            i += w;
        } else {
            i += 1;
        }
    }
    out.push_str(&path[run..cut]);
    if out.is_empty() {
        return String::from("프로젝트");
    }
    out
}

/// outsideProjectOf (projects.ts:49): project k, history root P + k, or -1 (undefined)
pub fn outside_pick(workspace_set: bool, absolute: bool, in_workspace: bool, project_within: &[i64], history_within: &[i64]) -> i64 {
    if !workspace_set || !absolute || in_workspace {
        return -1;
    }
    let p = project_within.len();
    let mut k = 0usize;
    while k < p {
        if project_within[k] != 0 {
            return k as i64;
        }
        k += 1;
    }
    let mut h = 0usize;
    while h < history_within.len() {
        if history_within[h] != 0 {
            return (p + h) as i64;
        }
        h += 1;
    }
    -1
}

/// addProject (projects.ts:62): 1 alreadyRegistered (same exact path), 0 register
pub fn add_code(paths: &Vec<String>, path: &str) -> i64 {
    let mut k = 0usize;
    while k < paths.len() {
        if paths[k].as_bytes() == path.as_bytes() {
            return 1;
        }
        k += 1;
    }
    0
}

/// ensureProject (projects.ts:73): the first project with the same path or holding it, else -1 (create)
pub fn ensure_pick(paths: &Vec<String>, within: &[i64], path: &str) -> i64 {
    let mut k = 0usize;
    while k < within.len() {
        if paths[k].as_bytes() == path.as_bytes() || within[k] != 0 {
            return k as i64;
        }
        k += 1;
    }
    -1
}

/// registerProject limit (projects.ts:80)
pub fn limit_ok(count: i64, max: i64) -> bool {
    count < max
}

/// removeProjectRecord (projects.ts:99): [-1] not found; else one flag per session (MEMBER, + UNLINK if not temporary,
/// + STOP if it runs as a person with an active run), then the people in Set order as refs (session index, or
/// S + k for home person k).
pub fn remove_plan(found: bool, has_project: &[i64], project_ids: &Vec<String>, project_id: &str, temporary: &[i64],
                   has_run_as: &[i64], persons: &Vec<String>, active: &[i64], home: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    if !found {
        out.push(-1);
        return out;
    }
    let n = has_project.len();
    out.reserve(n);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut people: Vec<i64> = Vec::new();
    let mut i = 0usize;
    while i < n {
        let mut f = 0i64;
        if has_project[i] != 0 && project_ids[i].as_bytes() == project_id.as_bytes() {
            f = MEMBER;
            if temporary[i] == 0 {
                f += UNLINK;
            }
            if has_run_as[i] != 0 {
                if seen.insert(persons[i].clone()) {
                    people.push(i as i64);
                }
                if active[i] != 0 {
                    f += STOP;
                }
            }
        }
        out.push(f);
        i += 1;
    }
    let mut k = 0usize;
    while k < home.len() {
        if seen.insert(home[k].clone()) {
            people.push((n + k) as i64);
        }
        k += 1;
    }
    let mut j = 0usize;
    while j < people.len() {
        out.push(people[j]);
        j += 1;
    }
    out
}
