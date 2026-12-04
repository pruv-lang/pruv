// LMAP-P hand Rust (written first): launch arguments of desktop/single-instance.ts (Lair 657ef63e): `classifyLaunch`,
// `dataDirArgument`, `withoutValueFlag`, `withoutStandaloneFlag`, `hasStandaloneFlag`, with `VALUE_FLAGS` and the flag
// strings of shared/cli-door.ts as local tables. root.pruv has the same structure: i64 indices, byte loops for
// `===` / `startsWith` / `indexOf` / `find` / `includes` / `Set.has`, one String copy per kept or returned word.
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
    let mut k: i64 = 0;
    while k < a.len() as i64 {
        if a[k as usize] != b[k as usize] {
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
    let mut k: i64 = 0;
    while k < p.len() as i64 {
        if s[k as usize] != p[k as usize] {
            return false;
        }
        k += 1;
    }
    true
}

/// `s.startsWith(`${flag}=`)` without building the template string.
fn starts_with_eq(s: &str, flag: &str) -> bool {
    let n = flag.len() as i64;
    if n + 1 > s.len() as i64 {
        return false;
    }
    if !starts_with(s, flag) {
        return false;
    }
    s.as_bytes()[n as usize] == 61
}

/// `s.startsWith('--')`.
fn starts_dashdash(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0] == 45 && b[1] == 45
}

/// `s.trim() === ''` with the ASCII white space set (KD-1: the TS uses the Unicode set).
fn is_blank(s: &str) -> bool {
    let b = s.as_bytes();
    let mut k: i64 = 0;
    while k < b.len() as i64 {
        let c = b[k as usize] as i64;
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
    let mut i: i64 = 0;
    while i < 2 {
        if same(s, table[i as usize]) {
            return true;
        }
        i += 1;
    }
    false
}

/// The text after a byte prefix of `n` ASCII bytes, copied.
fn after(s: &str, n: i64) -> String {
    if n as usize > s.len() || !s.is_char_boundary(n as usize) {
        return String::new();
    }
    String::from(&s[n as usize..])
}

/// `value` copied.
fn copy_of(s: &str) -> String {
    String::from(s)
}

// ---------------------------------------------------------------- word searches over argv
/// `args.indexOf(word, from)` (-1 if absent).
fn index_of(args: &Vec<String>, word: &str, from: i64) -> i64 {
    let mut i: i64 = from;
    while i < args.len() as i64 {
        if same(&args[i as usize], word) {
            return i;
        }
        i += 1;
    }
    -1
}

/// The index of `args.find(value => value.startsWith(prefix))` (-1 if absent).
fn find_prefixed(args: &Vec<String>, prefix: &str) -> i64 {
    let mut i: i64 = 0;
    while i < args.len() as i64 {
        if starts_with(&args[i as usize], prefix) {
            return i;
        }
        i += 1;
    }
    -1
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
    let joined = find_prefixed(argv, "--data-dir=");
    if joined >= 0 {
        return Some(after(&argv[joined as usize], 11));
    }
    let index = index_of(argv, "--data-dir", 0);
    if index < 0 {
        return None;
    }
    if index + 1 < argv.len() as i64 {
        return Some(spaced_value(&argv[(index + 1) as usize]));
    }
    Some(String::new())
}

// ---------------------------------------------------------------- withoutValueFlag (l71)
fn without_value_flag(args: &Vec<String>, flag: &str) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut index: i64 = 0;
    while index < args.len() as i64 {
        if starts_with_eq(&args[index as usize], flag) {
        } else if same(&args[index as usize], flag) {
            if index + 1 < args.len() as i64 && !starts_dashdash(&args[(index + 1) as usize]) {
                index += 1;
            }
        } else {
            kept.push(copy_of(&args[index as usize]));
        }
        index += 1;
    }
    kept
}

// ---------------------------------------------------------------- withoutStandaloneFlag (l151)
fn without_standalone_flag(args: &Vec<String>, flag: &str) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut index: i64 = 0;
    while index < args.len() as i64 {
        if is_value_flag(&args[index as usize]) {
            kept.push(copy_of(&args[index as usize]));
            if index + 1 < args.len() as i64 {
                kept.push(copy_of(&args[(index + 1) as usize]));
            }
            index += 1;
        } else if !same(&args[index as usize], flag) {
            kept.push(copy_of(&args[index as usize]));
        }
        index += 1;
    }
    kept
}

// ---------------------------------------------------------------- hasStandaloneFlag (l165)
pub fn has_standalone_flag(args: &Vec<String>, flag: &str) -> bool {
    let mut index: i64 = 0;
    while index < args.len() as i64 {
        if is_value_flag(&args[index as usize]) {
            index += 1;
        } else if same(&args[index as usize], flag) {
            return true;
        }
        index += 1;
    }
    false
}

// ---------------------------------------------------------------- classifyLaunch (l35)
fn classify_launch(argv: &Vec<String>) -> Launch {
    let marker = index_of(argv, "--lair-link", 0);
    if marker >= 0 {
        let separator = index_of(argv, "--", marker + 1);
        if separator >= 0 && separator + 1 < argv.len() as i64 && !is_blank(&argv[(separator + 1) as usize]) {
            return Launch { purpose: Purpose::Link, link: Some(copy_of(&argv[(separator + 1) as usize])),
                quit: false, backup: None, data_argument: None, explicit_root: None };
        }
        return Launch { purpose: Purpose::Normal, link: None, quit: false, backup: None, data_argument: None, explicit_root: None };
    }
    let quit = index_of(argv, "--lair-quit", 0) >= 0;
    let found = find_prefixed(argv, "--backup-records-to=");
    let mut backup: Option<String> = None;
    if found >= 0 {
        backup = Some(after(&argv[found as usize], 20));
    }
    let data_argument = data_dir_argument(argv);
    let root_argument = find_prefixed(argv, "--work-root=");
    let root_flag_index = index_of(argv, "--work-root", 0);
    let mut explicit_root: Option<String> = None;
    if root_argument >= 0 {
        explicit_root = Some(after(&argv[root_argument as usize], 12));
    } else if root_flag_index >= 0 && root_flag_index + 1 < argv.len() as i64 {
        explicit_root = Some(copy_of(&argv[(root_flag_index + 1) as usize]));
    }
    let mut purpose = Purpose::Normal;
    if quit {
        purpose = Purpose::Quit;
    } else if found >= 0 {
        purpose = Purpose::Backup;
    } else if index_of(argv, "--lair-cli-start", 0) >= 0 {
        purpose = Purpose::CliStart;
    }
    Launch { purpose, link: None, quit, backup, data_argument, explicit_root }
}

// ---------------------------------------------------------------- test drivers (same encoding as root.pruv)
/// `ends[0]` = word count, `ends[1 + k]` = end of word k in the returned joined text. `len(ends) == len(words) + 1`.
fn push_word(out: String, w: &str) -> String {
    if w.len() as i64 > 1099511627776 - out.len() as i64 {
        return out;
    }
    let mut out = out;
    out.push_str(w);
    out
}

fn joined(words: &Vec<String>, ends: &mut [i64]) -> String {
    let mut out = String::new();
    ends[0] = words.len() as i64;
    let mut k: i64 = 0;
    while k < words.len() as i64 {
        out = push_word(out, &words[k as usize]);
        ends[(k + 1) as usize] = out.len() as i64;
        k += 1;
    }
    out
}

pub fn without_value_flag_test(args: &Vec<String>, flag: &str, ends: &mut [i64]) -> String {
    let kept = without_value_flag(args, flag);
    joined(&kept, ends)
}

pub fn without_standalone_flag_test(args: &Vec<String>, flag: &str, ends: &mut [i64]) -> String {
    let kept = without_standalone_flag(args, flag);
    joined(&kept, ends)
}

/// One optional field: `out[at]` = 1 if present, `out[at + 1]` = its end in the joined text.
fn put(s: String, at: usize, field: Option<String>, out: &mut [i64]) -> String {
    let mut s = s;
    match field {
        Some(v) => {
            s = push_word(s, &v);
            out[at] = 1;
        }
        None => {
            out[at] = 0;
        }
    }
    out[at + 1] = s.len() as i64;
    s
}

/// `out` = purpose code (0 link, 1 cli-start, 2 quit, 3 backup, 4 normal), quit, then (present, end) for link,
/// backup, dataArgument, explicitRoot; returns their joined text. `len(out) == 10`.
pub fn classify_launch_test(argv: &Vec<String>, out: &mut [i64]) -> String {
    let l = classify_launch(argv);
    out[0] = match l.purpose { Purpose::Link => 0, Purpose::CliStart => 1, Purpose::Quit => 2, Purpose::Backup => 3, Purpose::Normal => 4 };
    out[1] = if l.quit { 1 } else { 0 };
    let mut s = String::new();
    s = put(s, 2, l.link, out);
    s = put(s, 4, l.backup, out);
    s = put(s, 6, l.data_argument, out);
    s = put(s, 8, l.explicit_root, out);
    s
}
