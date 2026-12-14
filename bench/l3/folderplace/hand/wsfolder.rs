// LMAP-EP hand Rust: Lair 5ee126a9 src/backend/workspace.ts, the decision half: within, problemOf, directory,
// validateWorkspace, rootFixed + sessionPathWithin, folderWithin (pathWithinProject / delegationFolder),
// validateOutsideProject, checkFolderRoot, realFolderName, the createRealFolder name loop, sessionFolderProblem,
// outsideProblem and the folderLock key choice. Every throw is a verdict code (README.md "Verdicts"); the host keeps the
// fs calls (canonicalPath, statSync, hasLinkPieceSync, mkdirSync, homedir), path parse / join / insideKey, broad-scope,
// the messages and wire keys, and NFC (LG-19).
// Platform codes as pathcmp: 0 win32, 1 darwin, anything else other. Host errno codes: 0 none, 1 ENOENT, 2 ENOTDIR,
// 3 EACCES, 4 EPERM, 5 any other (or no code).
use super::form::{self, PathComparison, PathPlatform};

// problemOf: the problem of an fs error (1 missing, 3 denied, 4 other); 2 is "not a folder" (missing + where.file).
fn problem_of_err(err: i64) -> i64 {
    if err == 1 || err == 2 {
        return 1;
    }
    if err == 3 || err == 4 {
        return 3;
    }
    4
}

// node:path isAbsolute (posix: '/' first; win32: a separator first, or a drive letter, ':' and a separator)
pub fn is_absolute(path: &str, platform: i64) -> bool {
    let b = path.as_bytes();
    if form::platform_of(platform) != PathPlatform::Win32 {
        return !b.is_empty() && b[0] == b'/';
    }
    if !b.is_empty() && form::is_sep(b[0]) {
        return true;
    }
    b.len() > 2 && (b[0].is_ascii_alphabetic()) && b[1] == b':' && form::is_sep(b[2])
}

// within = withinPath(root, candidate): the host passes both insideKey values ('' for null)
pub fn within(root_key: &str, cand_key: &str, platform: i64) -> bool {
    !root_key.is_empty() && !cand_key.is_empty()
        && form::within_key(root_key, cand_key, true, form::platform_of(platform))
}

// directory: 31 absoluteRequired, plain problem 11 / 12 / 13 / 14, 0 a folder
fn directory(path: &str, platform: i64, err: i64, is_dir: bool) -> i64 {
    if !is_absolute(path, platform) {
        return 31;
    }
    if err != 0 {
        return 10 + problem_of_err(err);
    }
    if !is_dir {
        return 12;
    }
    0
}

// validateWorkspace: directory, then 32 homeNotAllowed for a root or a folder holding home
pub fn workspace_code(path: &str, platform: i64, err: i64, is_dir: bool, is_root: bool, canon_key: &str,
                      home_key: &str) -> i64 {
    let d = directory(path, platform, err, is_dir);
    if d != 0 {
        return d;
    }
    if is_root || within(canon_key, home_key, platform) {
        return 32;
    }
    0
}

// folderWithin: session problems 1..7 (directory and linked problems re-made with session = true)
pub fn folder_within_code(root_key: &str, path: &str, canonical: &str, platform: i64, err: i64, is_dir: bool,
                          link_err: i64, linked: bool, canon_key: &str) -> i64 {
    let d = directory(path, platform, err, is_dir);
    if d == 31 {
        return 31;
    }
    if d != 0 {
        return d - 10;
    }
    if link_err != 0 {
        return problem_of_err(link_err);
    }
    let p = form::platform_of(platform);
    if linked || !form::same_path(canonical, path, p) {
        if !linked && form::compare_paths(canonical, path, p) == PathComparison::Case {
            return 6;
        }
        return 5;
    }
    if !within(root_key, canon_key, platform) {
        return 7;
    }
    0
}

// sessionPathWithin: validateWorkspace(root) and linked(root) problems go through rootFixed (band 21..24), then the
// root case mismatch 26 / root changed 25, then folderWithin under the canonical root
pub fn session_path_code(root: &str, root_canonical: &str, root_err: i64, root_is_dir: bool, root_is_root: bool,
                         root_canon_key: &str, home_key: &str, root_link_err: i64, root_linked: bool, path: &str,
                         canonical: &str, platform: i64, err: i64, is_dir: bool, link_err: i64, linked: bool,
                         canon_key: &str) -> i64 {
    let w = workspace_code(root, platform, root_err, root_is_dir, root_is_root, root_canon_key, home_key);
    if w == 31 || w == 32 {
        return w;
    }
    if w != 0 {
        return w + 10;
    }
    if root_link_err != 0 {
        return 20 + problem_of_err(root_link_err);
    }
    let p = form::platform_of(platform);
    if !root_linked && form::compare_paths(root_canonical, root, p) == PathComparison::Case {
        return 26;
    }
    if root_linked || !form::same_path(root_canonical, root, p) {
        return 25;
    }
    folder_within_code(root_canon_key, path, canonical, platform, err, is_dir, link_err, linked, canon_key)
}

// validateOutsideProject: directory, then checkBroad (33 when it throws)
pub fn outside_code(path: &str, platform: i64, err: i64, is_dir: bool, broad_ok: bool) -> i64 {
    let d = directory(path, platform, err, is_dir);
    if d != 0 {
        return d;
    }
    if !broad_ok {
        return 33;
    }
    0
}

// /^\/volumes(\/[^/]+)?\/?$/ on the ASCII-folded canonical
fn volume_path(canonical: &str) -> bool {
    let b = canonical.as_bytes();
    let n = b.len();
    if n < 8 || b[0] != b'/' || !b[1..8].eq_ignore_ascii_case(b"volumes") {
        return false;
    }
    let mut i = 8;
    if i == n {
        return true;
    }
    if b[i] != b'/' {
        return false;
    }
    i += 1;
    if i == n {
        return true;
    }
    let mut j = i;
    while j < n && b[j] != b'/' {
        j += 1;
    }
    if j == i {
        return false;
    }
    j == n || (j + 1 == n && b[j] == b'/')
}

// checkFolderRoot: 34, the ENOENT branch (parent checks: 11 / plain problems / 35 parentLinked), 36 linkPath,
// 37 tooWide, 38 systemFolder, 39 secret, 40 dataFolder. `canonical` is the host's (join(parentCanonical, base) when
// the folder is missing).
pub fn folder_root_code(path: &str, platform: i64, err: i64, is_dir: bool, parent: &str, parent_ok: bool,
                        parent_link_err: i64, parent_linked: bool, parent_canonical: &str, path_link_err: i64,
                        path_linked: bool, canonical: &str, is_root: bool, inside_home: bool, system: bool,
                        sensitive: bool, data_overlap: bool) -> i64 {
    if !is_absolute(path, platform) {
        return 34;
    }
    let p = form::platform_of(platform);
    let mut present = true;
    if err != 0 || !is_dir {
        if err != 1 {
            if err == 0 {
                return 12;
            }
            return 10 + problem_of_err(err);
        }
        if parent.is_empty() || parent == path || !parent_ok {
            return 11;
        }
        if parent_link_err != 0 {
            return 10 + problem_of_err(parent_link_err);
        }
        if parent_linked || !form::same_path(parent_canonical, parent, p) {
            return 35;
        }
        present = false;
    }
    if present {
        if path_link_err != 0 {
            return 10 + problem_of_err(path_link_err);
        }
        if path_linked || !form::same_path(canonical, path, p) {
            return 36;
        }
    }
    let volume = p == PathPlatform::Darwin && volume_path(canonical);
    if is_root || volume || inside_home {
        return 37;
    }
    if system {
        return 38;
    }
    if sensitive {
        return 39;
    }
    if data_overlap {
        return 40;
    }
    0
}

// [<>:"/\\|?*\u0000-\u001f\u007f-\u009f  ]
fn dropped(v: u32) -> bool {
    v < 32 || (v >= 127 && v <= 159) || v == 0x2028 || v == 0x2029 || v == 60 || v == 62 || v == 58 || v == 34
        || v == 47 || v == 92 || v == 124 || v == 63 || v == 42
}

// The kept chars of name with '.' / ' ' cut from the end; mark >= 0 puts one '_' at that byte of the result.
fn filtered(name: &str, mark: usize, marked: bool) -> String {
    let mut out = String::with_capacity(name.len() + 1);
    let mut keep = 0;
    let mut done = !marked;
    for c in name.chars() {
        if dropped(c as u32) {
            continue;
        }
        if !done && out.len() == mark {
            out.push('_');
            keep = out.len();
            done = true;
        }
        out.push(c);
        if c != '.' && c != ' ' {
            keep = out.len();
        }
    }
    if !done && out.len() == mark {
        out.push('_');
        keep = out.len();
    }
    out.truncate(keep);
    out
}

// /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\..*)?$/i: the prefix length (3 or 4), 0 when not reserved
fn reserved_prefix(out: &str) -> usize {
    let b = out.as_bytes();
    let n = b.len();
    if n < 3 {
        return 0;
    }
    let mut p = 0;
    let head = &b[0..3];
    if head.eq_ignore_ascii_case(b"con") || head.eq_ignore_ascii_case(b"prn") || head.eq_ignore_ascii_case(b"aux")
        || head.eq_ignore_ascii_case(b"nul") {
        p = 3;
    } else if (head.eq_ignore_ascii_case(b"com") || head.eq_ignore_ascii_case(b"lpt")) && n > 3
        && b[3] >= b'1' && b[3] <= b'9' {
        p = 4;
    }
    if p == 0 || (n > p && b[p] != b'.') {
        return 0;
    }
    p
}

// realFolderName on NFC text (the host normalizes)
pub fn real_folder_name(name: &str) -> String {
    let mut out = filtered(name, 0, false);
    let p = reserved_prefix(&out);
    if p > 0 {
        out = filtered(name, p, true);
    }
    if out.is_empty() {
        return String::from("folder");
    }
    out
}

// createRealFolder's target name: base for number 1, else base-number
pub fn candidate_name(base: &str, number: i64) -> String {
    let mut out = String::with_capacity(base.len() + 6);
    out.push_str(base);
    if number != 1 {
        out.push('-');
        out.push_str(&number.to_string());
    }
    out
}

// createRealFolder's loop over mkdir results (0 made, 1 EEXIST, 2 other error) of numbers 1..: the number it stops at
// (made or failed), 0 when all 1000 were EEXIST (folderRootTooManySame). Numbers past the list are made.
pub fn next_folder_name(flags: &[i64]) -> i64 {
    let n = flags.len();
    let mut k = 0;
    while k < n {
        if flags[k] != 1 {
            return k as i64 + 1;
        }
        k += 1;
    }
    if n >= 1000 {
        return 0;
    }
    n as i64 + 1
}

// sessionFolderProblem / outsideProblem on a verdict code
pub fn session_problem(code: i64) -> bool {
    code >= 1 && code <= 7
}

pub fn outside_problem(code: i64) -> bool {
    code == 7
}

// folderLock's key: 1 lock.noWorkspace, then for a session problem whose `where` was kept (mine) 2 caseDiffers,
// 3 moved, 4 notDir, 5 missing, 6 denied, 7 other, 8 outside; 0 text only
pub fn lock_key(code: i64, mine: bool, no_workspace: bool) -> i64 {
    if no_workspace {
        return 1;
    }
    if !mine || !session_problem(code) {
        return 0;
    }
    match code {
        6 => 2,
        5 => 3,
        2 => 4,
        1 => 5,
        3 => 6,
        4 => 7,
        _ => 8,
    }
}
