// LMAP-EQ hand Rust: src/backend/broad-scope.ts at Lair 5ee126a9 (the decision half).
//   folded (27), inside (28), wideKind (42), tooWideFolder (50), isDriveRoot (55), systemFolderOf (61),
//   PSEUDO_FILESYSTEMS / pseudoFilesystemOf (66 / 71), broadKind (80), holdsData (88), checkBroad (104),
//   sharedFolders TTL (124), computeBroad (130), registerNeutralFolder / isNeutralFolder (141 / 146),
//   isBroadRoot cache verdict (154), childSkip (168), blockedPathIn (178).
// Callee: path-compare.ts windowsForm / withinKey (copied unchanged from bench/l3/pathcmp: form.rs) and Node
// win32.parse root (pathcmp win32_root, winroot.rs).
// Host: realpath (canonicalPath / resolved), homedir, the systemFolders env reads, the sensitive-path checks, Date.now,
// the cache map, the neutral list storage, readDirBounded. Paths are canonical (absolute, already resolved).
// Platform codes: 0 win32, 1 darwin, 2 linux, anything else other. Case folding is ASCII (TS toLowerCase is Unicode,
// KD-1); darwin compares bytes as given (TS normalizes NFC inside withinPath, LG-19, KD-2).
use super::form::windows_form;
use super::winroot::win32_root;

pub const WIN32: i64 = 0;
pub const DARWIN: i64 = 1;
pub const LINUX: i64 = 2;

// BroadKind / ChildSkip / checkBroad codes.
pub const KIND_DRIVE: i64 = 1;
pub const KIND_HOME: i64 = 2;
pub const KIND_SYSTEM: i64 = 3;
pub const KIND_SECRET: i64 = 4;
pub const ERR_PSEUDO: i64 = -1;
pub const ERR_DATA: i64 = -2;
pub const ERR_CONSENT: i64 = -3;
pub const SKIP_PSEUDO: i64 = 1;
pub const SKIP_SECRET: i64 = 2;
pub const SKIP_FIRMLINK: i64 = 3;
pub const SKIP_DATA: i64 = 4;
pub const CACHE_HIT: i64 = 1;
pub const CACHE_CLEAR_SET: i64 = 2;
pub const CACHE_SET: i64 = 3;

pub fn broad_ttl_ms() -> i64 {
    30_000
}

pub fn broad_cache_max() -> i64 {
    256
}

fn folds(platform: i64) -> bool {
    platform == DARWIN || platform == WIN32
}

// folded (27): ASCII lower case on darwin / win32, else a copy.
pub fn folded(path: &str, platform: i64) -> String {
    if !folds(platform) {
        return path.to_string();
    }
    let b = path.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut run = 0;
    let mut i = 0;
    while i < n {
        let c = b[i];
        if c >= b'A' && c <= b'Z' {
            out.push_str(&path[run..i]);
            out.push((c + 32) as char);
            run = i + 1;
        }
        i += 1;
    }
    out.push_str(&path[run..]);
    out
}

// lower(x) == c for a lower-case c.
fn fold_is(x: u8, c: u8) -> bool {
    x == c || (x.is_ascii_uppercase() && x + 32 == c)
}

fn byte_eq(x: u8, y: u8, fold: bool) -> bool {
    x == y || (fold && (fold_is(x, y) || fold_is(y, x)))
}

// The first r bytes of root and path agree (ASCII case ignored when fold).
fn prefix_eq(root: &[u8], path: &[u8], r: usize, fold: bool) -> bool {
    let mut k = 0;
    while k < r {
        if !byte_eq(root[k], path[k], fold) {
            return false;
        }
        k += 1;
    }
    true
}

// withinKey (path-compare 98) with allowSame on keys compared under the fold, no folded copies.
fn within_fold(root: &str, path: &str, fold: bool, sep: u8) -> bool {
    let r = root.as_bytes();
    let p = path.as_bytes();
    if r.len() == p.len() && prefix_eq(r, p, r.len(), fold) {
        return true;
    }
    if !r.is_empty() && r[r.len() - 1] == sep {
        return r.len() <= p.len() && prefix_eq(r, p, r.len(), fold);
    }
    r.len() < p.len() && prefix_eq(r, p, r.len(), fold) && p[r.len()] == sep
}

// inside (28) = withinPath(folded(root), folded(path)): win32 compares the windowsForm keys (None is outside).
pub fn inside(root: &str, path: &str, platform: i64) -> bool {
    if platform == WIN32 {
        let a = windows_form(root);
        let b = windows_form(path);
        return match (a, b) {
            (Some(x), Some(y)) => within_fold(&x, &y, true, b'\\'),
            _ => false,
        };
    }
    within_fold(root, path, folds(platform), b'/')
}

// `/^\/volumes(\/[^/]+)?\/?$/` on the folded path (darwin).
fn volume_form(path: &str) -> bool {
    let b = path.as_bytes();
    let lit = b"/volumes";
    if b.len() < 8 || !prefix_eq(lit, b, 8, true) {
        return false;
    }
    let n = b.len();
    if n == 8 || (n == 9 && b[8] == b'/') {
        return true;
    }
    if b[8] != b'/' {
        return false;
    }
    let mut j = 9;
    while j < n && b[j] != b'/' {
        j += 1;
    }
    j > 9 && (j == n || (j + 1 == n))
}

// isDriveRoot (55): the path (win32: its windowsForm) is its own parse root.
pub fn is_drive_root(path: &str, platform: i64) -> bool {
    if platform == WIN32 {
        return match windows_form(path) {
            Some(form) => win32_root(form.as_bytes()) == form.len(),
            None => false,
        };
    }
    let b = path.as_bytes();
    b.is_empty() || (b.len() == 1 && b[0] == b'/')
}

// wideKind (42): 1 drive, 2 home, 0 none.
pub fn wide_kind(path: &str, home: &str, platform: i64) -> i64 {
    let volume = platform == DARWIN && volume_form(path);
    if is_drive_root(path, platform) || volume {
        return KIND_DRIVE;
    }
    if inside(path, home, platform) { KIND_HOME } else { 0 }
}

pub fn too_wide_folder(path: &str, home: &str, platform: i64) -> bool {
    wide_kind(path, home, platform) != 0
}

// systemFolderOf (61): index of the first system folder holding the path, -1 when none.
pub fn system_folder_index(path: &str, folders: &[String], platform: i64) -> i64 {
    let mut i = 0;
    while i < folders.len() {
        if inside(&folders[i], path, platform) {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// PSEUDO_FILESYSTEMS (66): linux /proc /sys /dev /run, darwin /dev, none elsewhere.
fn pseudo_count(platform: i64) -> usize {
    if platform == LINUX {
        4
    } else if platform == DARWIN {
        1
    } else {
        0
    }
}

fn pseudo_root(i: usize) -> &'static str {
    if i == 0 {
        "/dev"
    } else if i == 1 {
        "/proc"
    } else if i == 2 {
        "/sys"
    } else {
        "/run"
    }
}

// pseudoFilesystemOf (71).
pub fn pseudo_filesystem_of(path: &str, platform: i64) -> bool {
    let n = pseudo_count(platform);
    let mut i = 0;
    while i < n {
        if inside(pseudo_root(i), path, platform) {
            return true;
        }
        i += 1;
    }
    false
}

// broadKind (80): drive / home, then system, then secret (host flag), else 0.
pub fn broad_kind(path: &str, home: &str, folders: &[String], secret: bool, platform: i64) -> i64 {
    let wide = wide_kind(path, home, platform);
    if wide != 0 {
        return wide;
    }
    if system_folder_index(path, folders, platform) >= 0 {
        return KIND_SYSTEM;
    }
    if secret { KIND_SECRET } else { 0 }
}

// holdsData (88): data is the host's resolved data folder.
pub fn holds_data(path: &str, data: &str, platform: i64) -> bool {
    inside(path, data, platform)
}

// checkBroad (104): -1 pseudo, -2 data folder, -3 consent missing, else the broad kind (0 none).
// consent: 0 none, else human / inherited.
pub fn check_broad_code(path: &str, data: &str, home: &str, folders: &[String], secret: bool, consent: i64,
                        platform: i64) -> i64 {
    if pseudo_filesystem_of(path, platform) {
        return ERR_PSEUDO;
    }
    if inside(data, path, platform) {
        return ERR_DATA;
    }
    let kind = broad_kind(path, home, folders, secret, platform);
    if kind == 0 {
        if inside(path, data, platform) {
            return ERR_DATA;
        }
        return 0;
    }
    if consent == 0 {
        return ERR_CONSENT;
    }
    kind
}

// sharedFolders (124): refresh the home / system folder snapshot when absent or at least TTL old.
pub fn shared_refresh(has: bool, age_ms: i64) -> bool {
    !has || age_ms >= broad_ttl_ms()
}

// computeBroad (130).
pub fn compute_broad(path: &str, home: &str, folders: &[String], secret: bool, platform: i64) -> bool {
    too_wide_folder(path, home, platform) || system_folder_index(path, folders, platform) >= 0 || secret
}

// isBroadRoot (154) cache step after the neutral test: 1 use the cached value, 2 compute then clear and set,
// 3 compute then set. age_ms = now - cached.at (only read when hit), size = cache size.
pub fn cache_verdict(age_ms: i64, size: i64, hit: bool) -> i64 {
    if hit && age_ms < broad_ttl_ms() {
        return CACHE_HIT;
    }
    if size >= broad_cache_max() { CACHE_CLEAR_SET } else { CACHE_SET }
}

// registerNeutralFolder (141): index of a registered folder that is the same folder (inside both ways), -1 when
// none; the host pushes the path when -1.
pub fn neutral_index(folders: &[String], path: &str, platform: i64) -> i64 {
    let mut i = 0;
    while i < folders.len() {
        if inside(&folders[i], path, platform) && inside(path, &folders[i], platform) {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// isNeutralFolder (146).
pub fn is_neutral_folder(folders: &[String], path: &str, platform: i64) -> bool {
    let mut i = 0;
    while i < folders.len() {
        if inside(&folders[i], path, platform) {
            return true;
        }
        i += 1;
    }
    false
}

fn join_sep(platform: i64) -> u8 {
    if platform == WIN32 { b'\\' } else { b'/' }
}

// join(parent, name) on canonical parents and single names: one separator unless parent is empty or ends with one.
fn push_piece(buf: &mut String, part: &str, sep: u8) {
    let n = buf.len();
    if n > 0 && buf.as_bytes()[n - 1] != sep {
        buf.push(sep as char);
    }
    buf.push_str(part);
}

// childSkip on the joined path: 1 pseudo, 2 secret (host flag), 3 firmlink (darwin /System/Volumes/Data), 4 data.
fn skip_of(path: &str, data: &str, secret: bool, platform: i64) -> i64 {
    if pseudo_filesystem_of(path, platform) {
        return SKIP_PSEUDO;
    }
    if secret {
        return SKIP_SECRET;
    }
    if platform == DARWIN && inside("/System/Volumes/Data", path, platform) {
        return SKIP_FIRMLINK;
    }
    if !data.is_empty() && inside(data, path, platform) {
        return SKIP_DATA;
    }
    0
}

// childSkip (168).
pub fn child_skip_code(parent: &str, name: &str, data: &str, secret: bool, platform: i64) -> i64 {
    let mut path = String::with_capacity(parent.len() + name.len() + 1);
    path.push_str(parent);
    push_piece(&mut path, name, join_sep(platform));
    skip_of(&path, data, secret, platform)
}

// blockedPathIn (178): index of the first non-empty piece of rel (split on `\` and `/`) whose child skip fires, -1 when
// none. secret_piece: the piece index the host's sensitive check flags (-1 none).
pub fn blocked_piece_index(root: &str, rel: &str, data: &str, secret_piece: i64, platform: i64) -> i64 {
    let sep = join_sep(platform);
    let b = rel.as_bytes();
    let n = b.len();
    let mut path = String::with_capacity(root.len() + n + 1);
    path.push_str(root);
    let mut k: i64 = 0;
    let mut i = 0;
    while i <= n {
        let mut j = i;
        while j < n && b[j] != b'/' && b[j] != b'\\' {
            j += 1;
        }
        if j > i {
            push_piece(&mut path, &rel[i..j], sep);
            if skip_of(&path, data, k == secret_piece, platform) != 0 {
                return k;
            }
            k += 1;
        }
        i = j + 1;
    }
    -1
}
