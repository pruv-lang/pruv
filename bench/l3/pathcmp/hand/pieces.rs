// LMAP-Y hand Rust, piece 2: src/backend/path-compare.ts at Lair 657ef63e
//   LONG_UNC_ROOT (50), rootOf (53), pathPieces (59).
// rootOf is written by hand: posix.parse(path).root is "/" or "", and on win32 the LONG_UNC_ROOT match comes first,
// then the win32.parse root (UNC `\\server\share\`, `\` , `X:`, `X:\`).
// `below?: string` is a flag plus a str: a host entry cannot take an option str (R-6e-31a).
use super::form::{self, PathPlatform};

fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

// End of the run of non-separators (or of separators when `seps`) that starts at i.
fn run_end(b: &[u8], windows: bool, seps: bool, i: usize) -> usize {
    let mut j = i;
    while j < b.len() && is_sep(windows, b[j]) == seps {
        j += 1;
    }
    j
}

// LONG_UNC_ROOT = /^[\\/]{2}\?[\\/]UNC[\\/][^\\/]+[\\/][^\\/]+[\\/]?/i -> match length, 0 when no match.
fn long_unc_root(b: &[u8]) -> usize {
    let n = b.len();
    if !form::unc_prefix(b) {
        return 0;
    }
    let server = run_end(b, true, false, 8);
    if server == 8 || server == n {
        return 0;
    }
    let share = run_end(b, true, false, server + 1);
    if share == server + 1 {
        return 0;
    }
    if share < n { share + 1 } else { share }
}

// win32.parse(path).root length (Node lib/path.js).
fn win32_root(b: &[u8]) -> usize {
    let n = b.len();
    if n == 0 {
        return 0;
    }
    if n == 1 {
        return if is_sep(true, b[0]) { 1 } else { 0 };
    }
    if is_sep(true, b[0]) {
        if !is_sep(true, b[1]) {
            return 1;
        }
        let server = run_end(b, true, false, 2);
        if server == 2 || server == n {
            return 1;
        }
        let gap = run_end(b, true, true, server);
        if gap == n {
            return 1;
        }
        let share = run_end(b, true, false, gap);
        return if share == n { n } else { share + 1 };
    }
    if b[0].is_ascii_alphabetic() && b[1] == b':' {
        return if n >= 3 && is_sep(true, b[2]) { 3 } else { 2 };
    }
    0
}

fn root_len(path: &str, platform: PathPlatform) -> usize {
    let b = path.as_bytes();
    let windows = platform == PathPlatform::Win32;
    if !windows {
        return if !b.is_empty() && b[0] == b'/' { 1 } else { 0 };
    }
    let unc = long_unc_root(b);
    if unc > 0 { unc } else { win32_root(b) }
}

// The next piece: prev, then the platform separator unless prev is empty or already ends with one, then the part.
fn next_piece(prev: &str, windows: bool, part: &str) -> String {
    let p = prev.as_bytes();
    let glue = !p.is_empty() && !is_sep(windows, p[p.len() - 1]);
    let mut out = String::with_capacity(prev.len() + glue as usize + part.len());
    out.push_str(prev);
    if glue {
        out.push(if windows { '\\' } else { '/' });
    }
    out.push_str(part);
    out
}

// pathPieces (path_pieces_of): every prefix of path that ends at a part, from the root down; with `below`, only the pieces after the
// first one that is samePath to it (all of them when none is).
pub fn path_pieces_of(path: &str, has_below: bool, below: &str, platform: PathPlatform) -> Vec<String> {
    let windows = platform == PathPlatform::Win32;
    let b = path.as_bytes();
    let root = root_len(path, platform);
    let mut list: Vec<String> = Vec::new();
    let mut i = root;
    while i < b.len() {
        let a = run_end(b, windows, true, i);
        let e = run_end(b, windows, false, a);
        if e > a {
            let piece = if list.is_empty() {
                next_piece(&path[..root], windows, &path[a..e])
            } else {
                next_piece(&list[list.len() - 1], windows, &path[a..e])
            };
            list.push(piece);
        }
        i = e;
    }
    if !has_below || below.is_empty() {
        return list;
    }
    let mut k = 0;
    while k < list.len() {
        if form::same_path(&list[k], below, platform) {
            list.drain(..k + 1);
            return list;
        }
        k += 1;
    }
    list
}

// Host entry (the platform as a code, see cmp.rs).
pub fn path_pieces(path: &str, has_below: bool, below: &str, platform: i64) -> Vec<String> {
    path_pieces_of(path, has_below, below, form::platform_of(platform))
}
