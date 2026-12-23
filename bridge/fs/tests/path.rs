use pruv_fs::{EXISTS, NOT_FOUND, READ_FAILED};
use std::io;
fn output<T>(result: io::Result<T>, err: &mut i64) -> Option<T> {
    *err = match &result {
        Ok(_) => 0,
        Err(e) if e.kind() == io::ErrorKind::NotFound => NOT_FOUND,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => EXISTS,
        Err(_) => READ_FAILED,
    };
    result.ok()
}
fn utf8(name: std::ffi::OsString) -> io::Result<String> {
    name.into_string()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}
// Frozen reference implementation. Do not share path rules with the code under test.
mod oracle {
    //! Lexical operations use the selected grammar even on a different host.
    use std::{env, io};

    pub fn is_windows() -> bool {
        cfg!(windows)
    }

    fn sep(win: bool) -> char {
        if win {
            '\\'
        } else {
            '/'
        }
    }
    pub fn separator(win: bool) -> String {
        sep(win).to_string()
    }
    fn slash(c: char) -> bool {
        matches!(c, '/' | '\\')
    }
    fn drive(s: &str) -> bool {
        let b = s.as_bytes();
        b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
    }
    pub fn is_absolute(win: bool, path: &str) -> bool {
        if !win {
            return path.starts_with('/');
        }
        path.starts_with(slash) || (drive(path) && path[2..].starts_with(slash))
    }

    // Return the two nonempty components of a UNC root and its end byte.
    // dirname keeps the caller's spelling, including repeated separators.
    fn unc(path: &str) -> Option<(&str, &str, usize)> {
        if !path.starts_with(slash) || !path[1..].starts_with(slash) {
            return None;
        }
        let rest = &path[2..];
        let server = &rest[..rest.find(slash)?];
        let tail = rest[server.len()..].trim_start_matches(slash);
        let share = &tail[..tail.find(slash).unwrap_or(tail.len())];
        if server.is_empty() || share.is_empty() {
            return None;
        }
        Some((server, share, path.len() - tail.len() + share.len()))
    }

    pub fn dirname(win: bool, path: &str) -> String {
        let root = if !win {
            usize::from(path.starts_with('/'))
        } else if let Some((_, _, end)) = unc(path) {
            (end + 1).min(path.len())
        } else if drive(path) {
            2 + usize::from(is_absolute(true, path))
        } else {
            usize::from(path.starts_with(slash))
        };
        let is_sep = |c| c == '/' || (win && c == '\\');
        let tail = path[root..].trim_end_matches(is_sep);
        match tail.rfind(is_sep) {
            Some(0) if !win && root == 1 => "//".into(),
            Some(i) => path[..root + i].into(),
            None if root > 0 => path[..root].into(),
            None => ".".into(),
        }
    }

    pub fn basename(win: bool, path: &str) -> String {
        let text = if win && drive(path) { &path[2..] } else { path };
        let is_sep = |c| c == '/' || (win && c == '\\');
        text.trim_end_matches(is_sep)
            .rsplit(is_sep)
            .next()
            .unwrap()
            .into()
    }

    pub fn under_home(win: bool, home: &str, real: &str) -> bool {
        if home.is_empty() {
            return false;
        }
        fn prefix(home: &str, real: &str, sep: char) -> bool {
            real.strip_prefix(home)
                .is_some_and(|rest| home.ends_with(sep) || rest.starts_with(sep))
        }
        if !win {
            return prefix(home, real, '/');
        }
        // Compare only the prefix and avoid allocating two normalized paths
        // for each file in a directory scan.
        fn folded(s: &str) -> impl Iterator<Item = char> + '_ {
            s.chars().map(|c| {
                if c == '/' {
                    return '\\';
                }
                if c.is_ascii() {
                    return c.to_ascii_uppercase();
                }
                // Keep expansions literal: one path character must match one character.
                let mut upper = c.to_uppercase();
                let first = upper.next().unwrap();
                if upper.next().is_none() {
                    first
                } else {
                    c
                }
            })
        }
        let mut candidate = folded(real);
        folded(home).all(|c| candidate.next() == Some(c))
            && (home.ends_with(slash) || candidate.next() == Some('\\'))
    }

    // Separate the device from the root: a rooted path can inherit a drive
    // from an earlier argument, and a drive-relative path can inherit a tail.
    fn split(win: bool, path: &str) -> (String, bool, &str) {
        let abs = is_absolute(win, path);
        if win {
            if let Some((server, share, end)) = unc(path) {
                if matches!(server, "?" | ".") {
                    return (format!("\\\\{server}"), true, &path[4..]);
                }
                return (format!("\\\\{server}\\{share}"), true, &path[end..]);
            }
            if drive(path) {
                return (path[..2].into(), abs, &path[2..]);
            }
        }
        (String::new(), abs, path)
    }

    fn normalize(win: bool, mut device: String, abs: bool, tail: &str, trailing: bool) -> String {
        let mut parts = Vec::new();
        for part in tail.split(|c| c == '/' || (win && c == '\\')) {
            match part {
                "" | "." => (),
                ".." if parts.last().is_some_and(|s| *s != "..") => {
                    parts.pop();
                }
                ".." if abs => (),
                _ => parts.push(part),
            }
        }
        if abs {
            device.push(sep(win));
        }
        if parts.is_empty() && !abs {
            device.push('.');
        }
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                device.push(sep(win));
            }
            device.push_str(part);
        }
        if trailing && (!abs || !parts.is_empty()) {
            device.push(sep(win));
        }
        device
    }

    fn reserved_name(name: &str) -> bool {
        let Some(prefix) = name.get(..3) else {
            return false;
        };
        if name.len() == 3 {
            return ["AUX", "CON", "PRN", "NUL"]
                .iter()
                .any(|d| prefix.eq_ignore_ascii_case(d));
        }
        (prefix.eq_ignore_ascii_case("COM") || prefix.eq_ignore_ascii_case("LPT"))
            && matches!(
                &name[3..],
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
    }

    fn reserved(part: &str) -> bool {
        part.split_once(':')
            .is_some_and(|(name, _)| reserved_name(name))
    }

    pub fn join(win: bool, a: &str, b: &str) -> String {
        let (first, second) = if a.is_empty() { (b, "") } else { (a, b) };
        let mut raw = first.to_owned();
        if !second.is_empty() {
            raw.push(sep(win));
            raw.push_str(second);
        }
        // Only an explicit server in the first argument starts a UNC share.
        if win {
            let without = raw.trim_start_matches(slash);
            if raw.len() - without.len() >= 2
                && !(first.len() > 2 && first.len() - first.trim_start_matches(slash).len() == 2)
            {
                raw = format!("\\{without}");
            }
            if raw.split('\\').any(reserved) {
                return raw.replace('/', "\\");
            }
        }
        let (mut device, abs, mut tail) = split(win, &raw);
        // A reserved name in a slash-spelled namespace forms its own device
        // root during join. Resolve treats it as an ordinary component.
        if matches!(device.as_str(), r"\\?" | r"\\.") && reserved(tail) {
            let end = tail.find(':').unwrap() + 1;
            device = format!(r"\\?\{}", &tail[..end]);
            tail = &tail[end..];
        }
        let relative = win && !abs && device.is_empty();
        let trailing = raw.ends_with('/') || (win && raw.ends_with('\\'));
        let mut result = normalize(win, device, abs, tail, trailing);
        // Node 26 checks the original text up to its first colon. Without a
        // colon, slice(0, -1) removes one UTF-16 code unit. A trailing surrogate
        // pair cannot leave a reserved prefix. A lone colon bypasses normalization.
        let protect = relative
            && raw != ":"
            && if raw.contains(':') {
                drive(&result) || raw.ends_with(':') || raw.contains(":/") || raw.contains(":\\")
            } else {
                raw.char_indices()
                    .next_back()
                    .is_some_and(|(end, c)| c.len_utf16() == 1 && reserved_name(&raw[..end]))
            };
        if protect {
            result.insert_str(0, ".\\");
        }
        result
    }

    fn cwd(win: bool, device: &str) -> io::Result<String> {
        let mut dir = super::utf8(env::current_dir()?.into_os_string())?;
        if !win && cfg!(windows) {
            dir = dir[dir.find('\\').unwrap_or(0)..].replace('\\', "/");
        }
        if win
            && !device.is_empty()
            && dir.as_bytes().get(2) == Some(&b'\\')
            && !dir.get(..2).is_some_and(|d| d.eq_ignore_ascii_case(device))
        {
            #[cfg(windows)]
            return super::utf8(
                std::path::absolute(format!("{device}.")).map(|p| p.into_os_string())?,
            );
            #[cfg(not(windows))]
            return Ok(format!("{device}\\"));
        }
        Ok(dir)
    }

    pub fn resolve(win: bool, a: &str, b: &str, err: &mut i64) -> String {
        *err = 0;
        let mut device = String::new();
        let mut abs = false;
        let mut tail = String::new();
        for arg in [Some(b), Some(a), None] {
            if abs && (!win || !device.is_empty()) {
                break;
            }
            let current;
            let path = match arg {
                Some("") => continue,
                Some(s) => s,
                None => {
                    let Some(dir) = super::output(cwd(win, &device), err) else {
                        return String::new();
                    };
                    current = dir;
                    &current
                }
            };
            let (d, rooted, part) = split(win, path);
            if !d.is_empty() {
                if !device.is_empty() && !device.eq_ignore_ascii_case(&d) {
                    continue;
                }
                if device.is_empty() {
                    device = d;
                }
            }
            if !abs {
                if !tail.is_empty() {
                    tail.insert(0, '/');
                }
                tail.insert_str(0, part);
                abs = rooted;
            }
        }
        normalize(win, device, abs, &tail, false)
    }
}

#[test]
fn lexical_paths() {
    let atoms = [
        "",
        ".",
        "..",
        "../..",
        "/",
        "//",
        "///",
        "\\",
        "a",
        "A",
        "a/",
        "a//b/",
        "a\\b",
        "C:",
        "c:foo",
        "D:/",
        "D:\\..",
        r"\\server\share",
        r"\\서버\\공유\",
        r"\\?\C:\foo\..",
        r"\\.\pipe\name",
        "C:foo",
        "C:/../../x/",
        "//?/COM¹:foo",
        "//?/C:",
        "//./aux:",
        ":",
        ":/",
        "aux:",
        "PRN.",
        "COM¹:",
        "lpt³x",
        "con😀",
        "한글",
        "ſ",
        "ı",
        "ﬁ",
        "ŉ",
        "𐐨",
        "𐐀",
        "s",
        "I",
        "FI",
        "comµ:",
        r"C:\x",
        r"D:\x",
        r"c:\x",
        r"\foo",
        r"\\?\UNC\서버\공유",
        r"\\?\한글",
        r"\\?\C:\",
        r"\\?\UNC\server\share\",
        "ß",
        "SS",
        "Σ",
        "ς",
        "K",
        "k",
        "İ",
        "i\u{307}",
        "😀",
    ];
    for win in [false, true] {
        assert_eq!(pruv_fs::separator(win), oracle::separator(win));
        for a in atoms {
            for b in atoms {
                check_resolve(win, a, b);
                for sep in ["", "/", "\\", "//", "/\\"] {
                    let p = format!("{a}{sep}{b}");
                    macro_rules! compare {
                        ($f:ident, $($arg:expr),+) => {
                            assert_eq!(pruv_fs::$f(win, $($arg),+), oracle::$f(win, $($arg),+),
                                "{} win={win} a={a:?} b={b:?} p={p:?}", stringify!($f))
                        }
                    }
                    compare!(is_absolute, &p);
                    compare!(dirname, &p);
                    compare!(basename, &p);
                    compare!(join, &p, b);
                    compare!(join, a, &p);
                    compare!(under_home, a, &p);
                    compare!(under_home, a, &format!("{b}/x"));
                    check_resolve(win, a, &p);
                    assert_eq!(simulated::canonical(win, p.clone()), old_canonical(win, &p));
                    if win == cfg!(windows) {
                        assert_eq!(simulated::entry_path(&p), old_entry_path(&p));
                    }
                }
            }
        }
    }
    assert_eq!(pruv_fs::is_windows(), oracle::is_windows());
}

// Bind the same compiled rules to synthetic hosts without mutating the process cwd.
extern crate self as path_host;
#[rustfmt::skip]
#[allow(dead_code, unused_imports, unused_variables, unused_mut, unused_parens, non_snake_case, non_camel_case_types)]
#[path = "../../../pkgs/engineimport/native/fs/src/path_generated.rs"]
mod simulated;

mod path {
    use std::cell::Cell;
    thread_local! {
        pub static WINDOWS: Cell<bool> = const { Cell::new(cfg!(windows)) };
        pub static ERROR: Cell<i64> = const { Cell::new(0) };
    }
    pub fn has_parent(p: &str) -> bool {
        std::path::Path::new(p).parent().is_some()
    }
    pub fn windows() -> bool {
        WINDOWS.get()
    }
    pub fn current(err: &mut i64) -> String {
        *err = 0;
        if ERROR.get() == 1 {
            *err = 1;
            return String::new();
        }
        r"D:\한글\here".into()
    }
    pub fn absolute(p: &str, err: &mut i64) -> String {
        assert_eq!(p, "C:.");
        *err = 0;
        if ERROR.get() == 2 {
            *err = 2;
            return String::new();
        }
        r"C:\other".into()
    }
    pub fn uppercase(_: &str, _: i64, _: &mut i64, _: &mut bool) -> i64 {
        unreachable!()
    }
}

#[test]
fn cwd_drive_adjustments() {
    use simulated::resolved;
    path::WINDOWS.set(false);
    assert_eq!(resolved(true, "", "C:foo"), (r"C:\foo".into(), 0));
    path::WINDOWS.set(true);
    assert_eq!(resolved(false, "", "foo"), ("/한글/here/foo".into(), 0));
    assert_eq!(resolved(true, "", "C:foo"), (r"C:\other\foo".into(), 0));
    assert_eq!(resolved(true, "", "d:foo"), (r"d:\한글\here\foo".into(), 0));
    for code in [1, 2] {
        path::ERROR.set(code);
        assert_eq!(resolved(true, "", "C:foo"), (String::new(), code));
    }
}

fn old_entry_path(path: &str) -> &str {
    let trimmed = path.trim_end_matches(std::path::is_separator);
    if trimmed.len() != path.len() && std::path::Path::new(path).parent().is_none() {
        path
    } else {
        trimmed
    }
}

fn old_canonical(win: bool, resolved: &str) -> String {
    if win {
        if let Some(path) = resolved.strip_prefix(r"\\?\") {
            if let Some(share) = path.strip_prefix(r"UNC\") {
                return format!(r"\\{share}");
            }
            if path.as_bytes().get(1) == Some(&b':') {
                return path.to_owned();
            }
        }
    }
    resolved.to_owned()
}

fn check_resolve(win: bool, a: &str, b: &str) {
    let (mut x, mut y) = (9, 9);
    assert_eq!(
        (pruv_fs::resolve(win, a, b, &mut x), x),
        (oracle::resolve(win, a, b, &mut y), y),
        "{win} {a:?} {b:?}"
    );
}

#[test]
fn representation_budget() {
    let cap = 1_i64 << 40;
    for reserve in [0, 4, 5] {
        assert!(simulated::fits(cap - 7 - reserve, 7, reserve));
        assert!(!simulated::fits(cap - 7 - reserve, 8, reserve));
        assert!(!simulated::fits(i64::MAX, i64::MAX, reserve));
    }
}
