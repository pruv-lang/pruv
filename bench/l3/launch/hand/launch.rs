// LMAP-P hand Rust (written first), re-shaped by LMAP-ADB: launch arguments of desktop/single-instance.ts
// (Lair dc75b4738): `classifyLaunch`, `dataDirArgument`, `withoutValueFlag`, `withoutStandaloneFlag`,
// `hasStandaloneFlag`, with `VALUE_FLAGS` and the flag strings of shared/cli-door.ts as local tables. root.pruv has
// the same structure: usize positions, Option for an absent word, byte loops for `===` / `startsWith` / `indexOf` /
// `find` / `includes` / `Set.has`, one String copy per kept or returned word.
#![allow(dead_code)]

pub enum Purpose { Link, CliStart, Quit, Backup, Normal }

pub struct Launch {
    pub purpose: Purpose,
    pub link: Option<String>,
    pub quit: bool,
    pub backup: Option<String>,
    pub data_argument: Option<String>,
    pub explicit_root: Option<String>,
}

// ---------------------------------------------------------------- byte helpers
/// `a === b`.
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// `s.startsWith(p)`.
fn starts_with(s: &str, p: &str) -> bool {
    let (s, p) = (s.as_bytes(), p.as_bytes());
    if p.len() > s.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < p.len() {
        if s[k] != p[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// `s.startsWith(`${flag}=`)` without building the template string.
fn starts_with_eq(s: &str, flag: &str) -> bool {
    if flag.len() >= s.len() {
        return false;
    }
    if !starts_with(s, flag) {
        return false;
    }
    s.as_bytes()[flag.len()] == 61
}

/// `s.startsWith('--')`.
fn starts_dashdash(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0] == 45 && b[1] == 45
}

/// `s.trim() === ''` with the ASCII white space set (KD-1: the TS uses the Unicode set).
fn is_blank(s: &str) -> bool {
    let b = s.as_bytes();
    let mut k: usize = 0;
    while k < b.len() {
        let c: u8 = b[k];
        if c != 32 && !(c >= 9 && c <= 13) {
            return false;
        }
        k += 1;
    }
    true
}

/// `VALUE_FLAGS.has(s)`: the set as a local table.
fn is_value_flag(s: &str) -> bool {
    let table: [&str; 2] = ["--work-root", "--data-dir"];
    let mut i: usize = 0;
    while i < table.len() {
        if same(s, table[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// The text after a byte prefix of `n` ASCII bytes, copied.
fn after(s: &str, n: usize) -> String {
    if n > s.len() || !s.is_char_boundary(n) {
        return String::new();
    }
    String::from(&s[n..])
}

/// `value` copied.
fn copy_of(s: &str) -> String {
    String::from(s)
}

// ---------------------------------------------------------------- word searches over argv
/// `args.indexOf(word, from)`.
fn index_of(args: &Vec<String>, word: &str, from: usize) -> Option<usize> {
    let mut i: usize = from;
    while i < args.len() {
        if same(&args[i], word) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// The index of `args.find(value => value.startsWith(prefix))`.
fn find_prefixed(args: &Vec<String>, prefix: &str) -> Option<usize> {
    let mut i: usize = 0;
    while i < args.len() {
        if starts_with(&args[i], prefix) {
            return Some(i);
        }
        i += 1;
    }
    None
}

// ---------------------------------------------------------------- dataDirArgument (l58)
/// `next !== undefined && !next.startsWith('--') ? next : ''` for a present `next`.
fn spaced_value(next: &str) -> String {
    if starts_dashdash(next) {
        return String::new();
    }
    String::from(next)
}

pub fn data_dir_argument(argv: &Vec<String>) -> Option<String> {
    if let Some(joined) = find_prefixed(argv, "--data-dir=") {
        return Some(after(&argv[joined], 11));
    }
    match index_of(argv, "--data-dir", 0) {
        Some(index) => {
            if index + 1 < argv.len() {
                return Some(spaced_value(&argv[index + 1]));
            }
            Some(String::new())
        }
        None => None,
    }
}

// ---------------------------------------------------------------- withoutValueFlag (l71)
pub fn without_value_flag(args: &Vec<String>, flag: &str) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut index: usize = 0;
    while index < args.len() {
        if starts_with_eq(&args[index], flag) {
        } else if same(&args[index], flag) {
            if index + 1 < args.len() && !starts_dashdash(&args[index + 1]) {
                index += 1;
            }
        } else {
            kept.push(copy_of(&args[index]));
        }
        index += 1;
    }
    kept
}

// ---------------------------------------------------------------- withoutStandaloneFlag (l151)
pub fn without_standalone_flag(args: &Vec<String>, flag: &str) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut index: usize = 0;
    while index < args.len() {
        if is_value_flag(&args[index]) {
            kept.push(copy_of(&args[index]));
            if index + 1 < args.len() {
                kept.push(copy_of(&args[index + 1]));
            }
            index += 1;
        } else if !same(&args[index], flag) {
            kept.push(copy_of(&args[index]));
        }
        index += 1;
    }
    kept
}

// ---------------------------------------------------------------- hasStandaloneFlag (l165)
pub fn has_standalone_flag(args: &Vec<String>, flag: &str) -> bool {
    let mut index: usize = 0;
    while index < args.len() {
        if is_value_flag(&args[index]) {
            index += 1;
        } else if same(&args[index], flag) {
            return true;
        }
        index += 1;
    }
    false
}

// ---------------------------------------------------------------- classifyLaunch (l35)
pub fn classify_launch(argv: &Vec<String>) -> Launch {
    if let Some(marker) = index_of(argv, "--lair-link", 0) {
        if let Some(separator) = index_of(argv, "--", marker + 1) {
            if separator + 1 < argv.len() && !is_blank(&argv[separator + 1]) {
                return Launch { purpose: Purpose::Link, link: Some(copy_of(&argv[separator + 1])),
                    quit: false, backup: None, data_argument: None, explicit_root: None };
            }
        }
        return Launch { purpose: Purpose::Normal, link: None, quit: false, backup: None, data_argument: None, explicit_root: None };
    }
    let quit = index_of(argv, "--lair-quit", 0).is_some();
    let mut backup: Option<String> = None;
    if let Some(found) = find_prefixed(argv, "--backup-records-to=") {
        backup = Some(after(&argv[found], 20));
    }
    let data_argument = data_dir_argument(argv);
    let mut explicit_root: Option<String> = None;
    match find_prefixed(argv, "--work-root=") {
        Some(joined) => {
            explicit_root = Some(after(&argv[joined], 12));
        }
        None => {
            if let Some(index) = index_of(argv, "--work-root", 0) {
                if index + 1 < argv.len() {
                    explicit_root = Some(copy_of(&argv[index + 1]));
                }
            }
        }
    }
    let mut purpose = Purpose::Normal;
    if quit {
        purpose = Purpose::Quit;
    } else if backup.is_some() {
        purpose = Purpose::Backup;
    } else if index_of(argv, "--lair-cli-start", 0).is_some() {
        purpose = Purpose::CliStart;
    }
    Launch { purpose, link: None, quit, backup, data_argument, explicit_root }
}
