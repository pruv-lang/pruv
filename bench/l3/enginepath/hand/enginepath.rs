// LMAP-BY hand Rust: the pure path text parts of src/backend/engine-path.ts at Lair 653ace14.
// Strings are UTF-8 &str read as bytes. Every split point is an ASCII byte ('/', '\', ':', the PATH delimiter), so byte
// offsets give the same pieces as the UTF-16 offsets the TS uses. The node:path rules are the ones of Node 26.4
// lib/path.js: posix normalize is copied unchanged from bench/l3/paths (LMAP-C), the posix dirname and every win32 rule
// are ported here (README "node:path").
#![allow(dead_code)]

// ------------------------------------------------------------------ copied unchanged from bench/l3/paths/hand/paths.rs
/// Path separator of one OS: '/' everywhere, '\' too on Windows.
pub fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

/// End of the segment that starts at `i`: the next separator or the end.
pub fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

/// normalizeString: the kept segments of `p` as [lo, hi) spans. '.' and empty segments drop; '..' pops the last kept
/// segment unless there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

fn push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(b, !abs, &mut lo, &mut hi);
    if lo.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &lo, &hi);
    if trailing {
        out.push('/');
    }
    out
}

// ------------------------------------------------------------------ node:path posix dirname (Node 26.4 lib/path.js 1441)
fn posix_dirname(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let has_root = b[0] == b'/';
    let mut end = 0;
    let mut found = false;
    let mut matched_slash = true;
    let mut i = b.len() - 1;
    while i >= 1 {
        if b[i] == b'/' {
            if !matched_slash {
                end = i;
                found = true;
                break;
            }
        } else {
            matched_slash = false;
        }
        i -= 1;
    }
    if !found {
        return String::from(if has_root { "/" } else { "." });
    }
    if has_root && end == 1 {
        return String::from("//");
    }
    String::from(&p[..end])
}

// ------------------------------------------------------------------ node:path win32 (Node 26.4 lib/path.js 81-89, 350, 506, 803)
/// isWindowsDeviceRoot: an ASCII letter.
fn is_letter(b: u8) -> bool {
    (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z')
}

/// ASCII upper case of one byte (KD-1: toUpperCase).
fn up(b: u8) -> u8 {
    if b >= b'a' && b <= b'z' { b - 32 } else { b }
}

/// isWindowsReservedName: p[a..b] upper-cased is one of WINDOWS_RESERVED_NAMES (CON PRN AUX NUL, COM1-9 LPT1-9,
/// COM/LPT + U+00B9 / U+00B2 / U+00B3, bytes C2 B9 / C2 B2 / C2 B3).
fn reserved_span(p: &[u8], a: usize, b: usize) -> bool {
    let n = b - a;
    if n < 3 || n > 5 {
        return false;
    }
    let (x, y, z) = (up(p[a]), up(p[a + 1]), up(p[a + 2]));
    if n == 3 {
        return (x == b'C' && y == b'O' && z == b'N') || (x == b'P' && y == b'R' && z == b'N')
            || (x == b'A' && y == b'U' && z == b'X') || (x == b'N' && y == b'U' && z == b'L');
    }
    if !((x == b'C' && y == b'O' && z == b'M') || (x == b'L' && y == b'P' && z == b'T')) {
        return false;
    }
    if n == 4 {
        return p[a + 3] >= b'1' && p[a + 3] <= b'9';
    }
    p[a + 3] == 0xC2 && (p[a + 4] == 0xB9 || p[a + 4] == 0xB2 || p[a + 4] == 0xB3)
}

/// isWindowsReservedName(p, -1): p without its last UTF-16 unit. A last 4-byte character leaves a lone high surrogate,
/// which no reserved name holds.
fn reserved_last(p: &[u8]) -> bool {
    if p.is_empty() {
        return false;
    }
    let mut k = p.len() - 1;
    while k > 0 && p[k] >= 0x80 && p[k] < 0xC0 {
        k -= 1;
    }
    if p[k] >= 0xF0 {
        return false;
    }
    reserved_span(p, 0, k)
}

/// normalizeString with the win32 separators: the kept segments as spans (norm_spans with '\' as a separator too).
fn win_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, true, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

/// The spans joined by '\', appended to out.
fn win_push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('\\');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// The normalized rest after the root: win_spans joined by '\'.
fn win_tail(rest: &str, abs: bool) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    win_spans(rest.as_bytes(), !abs, &mut lo, &mut hi);
    win_push_spans(String::new(), rest, &lo, &hi)
}

/// win32.normalize.
pub fn win_normalize(p: &str) -> String {
    let b = p.as_bytes();
    let n = b.len();
    if n == 0 {
        return String::from(".");
    }
    if n == 1 {
        return if b[0] == b'/' { String::from("\\") } else { String::from(p) };
    }
    let mut root_end = 0;
    let mut device = String::new();
    let mut has_device = false;
    let mut abs = false;
    if is_sep(true, b[0]) {
        abs = true;
        if is_sep(true, b[1]) {
            let mut j = seg_end(b, true, 2);
            if j < n && j != 2 {
                let first_end = j;
                let mut last = j;
                while j < n && is_sep(true, b[j]) {
                    j += 1;
                }
                if j < n && j != last {
                    last = j;
                    j = seg_end(b, true, j);
                    if first_end == 3 && (b[2] == b'.' || b[2] == b'?') {
                        device.push_str("\\\\");
                        device.push_str(&p[2..3]);
                        has_device = true;
                        root_end = 4;
                        if let Some(c) = b.iter().position(|&x| x == b':') {
                            if c > 4 && reserved_span(b, 4, c) {
                                device = String::from("\\\\?\\");
                                device.push_str(&p[4..c + 1]);
                                root_end = c + 1;
                            }
                        }
                    } else if j == n {
                        let mut out = String::from("\\\\");
                        out.push_str(&p[2..first_end]);
                        out.push('\\');
                        out.push_str(&p[last..]);
                        out.push('\\');
                        return out;
                    } else {
                        device.push_str("\\\\");
                        device.push_str(&p[2..first_end]);
                        device.push('\\');
                        device.push_str(&p[last..j]);
                        has_device = true;
                        root_end = j;
                    }
                }
            }
        } else {
            root_end = 1;
        }
    } else if let Some(c) = b.iter().position(|&x| x == b':') {
        if c > 0 {
            if is_letter(b[0]) && c == 1 {
                device.push_str(&p[0..2]);
                has_device = true;
                root_end = 2;
                if n > 2 && is_sep(true, b[2]) {
                    abs = true;
                    root_end = 3;
                }
            } else if reserved_span(b, 0, c) {
                device.push_str(&p[0..c + 1]);
                has_device = true;
                root_end = c + 1;
            }
        }
    }
    let mut tail = String::new();
    if root_end < n {
        tail = win_tail(&p[root_end..], abs);
    }
    if tail.is_empty() && !abs {
        tail.push('.');
    }
    if !tail.is_empty() && is_sep(true, b[n - 1]) {
        tail.push('\\');
    }
    let colon = b.iter().position(|&x| x == b':');
    if !abs && !has_device && colon.is_some() {
        let t = tail.as_bytes();
        let mut cve = t.len() >= 2 && is_letter(t[0]) && t[1] == b':';
        let mut i = 0;
        while !cve && i < n {
            if b[i] == b':' && (i == n - 1 || is_sep(true, b[i + 1])) {
                cve = true;
            }
            i += 1;
        }
        if cve {
            let mut out = String::from(".\\");
            out.push_str(&tail);
            return out;
        }
    }
    let reserved = match colon {
        Some(c) => reserved_span(b, 0, c),
        None => reserved_last(b),
    };
    if reserved {
        let mut out = String::from(".\\");
        out.push_str(&device);
        out.push_str(&tail);
        return out;
    }
    if !has_device {
        if abs {
            let mut out = String::from("\\");
            out.push_str(&tail);
            return out;
        }
        return tail;
    }
    if abs {
        device.push('\\');
    }
    device.push_str(&tail);
    device
}

/// End of the part that starts at `i` in win32.join's reserved-name check: the next '\' (only) or the end.
fn bs_end(p: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < p.len() && p[j] != b'\\' {
        j += 1;
    }
    j
}

/// win32.join after the leading-slash collapse: the reserved-name part check (then '/' -> '\' with no normalize), else
/// win32.normalize.
fn win_join_rest(j: &str) -> String {
    let c = j.as_bytes();
    let mut i = 0;
    while i < c.len() {
        let e = bs_end(c, i);
        let mut k = i;
        while k < e && c[k] != b':' {
            k += 1;
        }
        if k < e && reserved_span(c, i, k) {
            let mut out = String::new();
            let mut q = 0;
            while q < c.len() {
                let r = q;
                while q < c.len() && c[q] != b'/' {
                    q += 1;
                }
                out.push_str(&j[r..q]);
                if q < c.len() {
                    out.push('\\');
                    q += 1;
                }
            }
            return out;
        }
        i = e + 1;
    }
    win_normalize(j)
}

/// win32.join of the non-empty parts already joined by '\' (`joined`): the leading-slash collapse, then win_join_rest. `lone`: the first part is one separator, so the
/// UNC exception (first part = two separators and a non-separator) cannot hold even when `joined` starts that way.
fn win_join(joined: &str, lone: bool) -> String {
    let b = joined.as_bytes();
    let n = b.len();
    if n == 0 {
        return String::from(".");
    }
    let unc = !lone && n > 2 && is_sep(true, b[0]) && is_sep(true, b[1]) && !is_sep(true, b[2]);
    let mut lead = 0;
    if !unc {
        while lead < n && is_sep(true, b[lead]) {
            lead += 1;
        }
    }
    if lead >= 2 {
        let mut owned = String::from("\\");
        owned.push_str(&joined[lead..]);
        return win_join_rest(&owned);
    }
    win_join_rest(joined)
}

/// win32.dirname.
fn win_dirname(p: &str) -> String {
    let b = p.as_bytes();
    let n = b.len();
    if n == 0 {
        return String::from(".");
    }
    if n == 1 {
        return if is_sep(true, b[0]) { String::from(p) } else { String::from(".") };
    }
    let mut has_root = false;
    let mut root_end = 0;
    let mut offset = 0;
    if is_sep(true, b[0]) {
        has_root = true;
        root_end = 1;
        offset = 1;
        if is_sep(true, b[1]) {
            let mut j = seg_end(b, true, 2);
            if j < n && j != 2 {
                let mut last = j;
                while j < n && is_sep(true, b[j]) {
                    j += 1;
                }
                if j < n && j != last {
                    last = j;
                    j = seg_end(b, true, j);
                    if j == n {
                        return String::from(p);
                    }
                    if j != last {
                        root_end = j + 1;
                        offset = j + 1;
                    }
                }
            }
        }
    } else if is_letter(b[0]) && b[1] == b':' {
        has_root = true;
        root_end = if n > 2 && is_sep(true, b[2]) { 3 } else { 2 };
        offset = root_end;
    }
    let mut end = 0;
    let mut found = false;
    let mut matched_slash = true;
    let mut i = n;
    while i > offset {
        i -= 1;
        if is_sep(true, b[i]) {
            if !matched_slash {
                end = i;
                found = true;
                break;
            }
        } else {
            matched_slash = false;
        }
    }
    if !found {
        if !has_root {
            return String::from(".");
        }
        end = root_end;
    }
    String::from(&p[..end])
}

// ------------------------------------------------------------------ the style switch (pathOf, engine-path.ts 34)
/// One `path.join` argument: an empty part is dropped, the others are joined by the style's separator.
fn add_part(mut s: String, win32: bool, part: &str) -> String {
    if !part.is_empty() {
        if !s.is_empty() {
            s.push(if win32 { '\\' } else { '/' });
        }
        s.push_str(part);
    }
    s
}

/// The end of `path.join`: posix normalize, or the win32 join rules. `first` is the first argument (the parts after it
/// are never empty or a lone separator, so it alone decides win32.join's UNC test when it is one separator).
fn join_end(win32: bool, s: String, first: &str) -> String {
    let out = if win32 { win_join(&s, first.len() == 1 && is_sep(true, first.as_bytes()[0])) } else { normalize(&s) };
    if out.is_empty() {
        return String::from(".");
    }
    out
}

/// `path.dirname` of the style.
fn dirname_of(win32: bool, p: &str) -> String {
    if win32 { win_dirname(p) } else { posix_dirname(p) }
}

// ------------------------------------------------------------------ commonBinFolders (engine-path.ts 10)
/// platform: 0 darwin, 1 linux, 2 win32, 3 any other. The host `join` is win32.join on win32, else posix.join.
pub fn common_bin_folders(home: &str, platform: i64) -> Vec<String> {
    let win32 = platform == 2;
    let mut s = add_part(String::new(), win32, home);
    s = add_part(s, win32, ".local");
    s = add_part(s, win32, "bin");
    let mut out: Vec<String> = Vec::new();
    out.push(join_end(win32, s, home));
    if platform == 0 {
        out.push(String::from("/opt/homebrew/bin"));
        out.push(String::from("/usr/local/bin"));
    } else if platform == 1 {
        out.push(String::from("/usr/local/bin"));
    }
    out
}

// ------------------------------------------------------------------ withEngineFolders (engine-path.ts 21), PATH text part
/// `current.split(delim).filter(Boolean)` as [lo, hi) spans, for a one-byte delim d.
fn split_spans(cur: &[u8], d: u8, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let n = cur.len();
    let mut start = 0;
    while start < n {
        let e = match cur[start..].iter().position(|&x| x == d) { Some(q) => start + q, None => n };
        if e > start {
            lo.push(start);
            hi.push(e);
        }
        start = e + 1;
    }
}

/// `current.includes(folder)`.
fn in_spans(cur: &[u8], lo: &[usize], hi: &[usize], folder: &str) -> bool {
    let f = folder.as_bytes();
    let mut k = 0;
    while k < lo.len() {
        if &cur[lo[k]..hi[k]] == f {
            return true;
        }
        k += 1;
    }
    false
}

/// `front.includes(folder)`: front is the guard (when set and non-empty) and the kept prepend entries.
fn in_front(use_guard: bool, guard: &str, prepend: &[String], keep: &[usize], folder: &str) -> bool {
    if use_guard && folder == guard {
        return true;
    }
    let mut k = 0;
    while k < keep.len() {
        if prepend[keep[k]] == folder {
            return true;
        }
        k += 1;
    }
    false
}

/// `all.indexOf(folder) === index` for `all = [...extra, ...common]` and folder = all[k]: no earlier item equals it.
fn first_at(extra: &[String], common: &[String], k: usize, folder: &str) -> bool {
    let mut q = 0;
    while q < k && q < extra.len() {
        if extra[q] == folder {
            return false;
        }
        q += 1;
    }
    while q < k {
        if common[q - extra.len()] == folder {
            return false;
        }
        q += 1;
    }
    true
}

/// The filter of `added` for item k of `[...extra, ...common]` (the text `folder`).
fn wanted(cur: &[u8], lo: &[usize], hi: &[usize], use_guard: bool, guard: &str, prepend: &[String], keep: &[usize],
          extra: &[String], common: &[String], k: usize, folder: &str) -> bool {
    !in_spans(cur, lo, hi, folder) && !in_front(use_guard, guard, prepend, keep, folder) && first_at(extra, common, k, folder)
}

/// The prepend filter: `folder && folder !== guard` (guard undefined when !has_guard).
fn keeps(folder: &str, has_guard: bool, guard: &str) -> bool {
    !folder.is_empty() && !(has_guard && folder == guard)
}

/// One item of the PATH join: the delimiter (when `sep`) and x.
fn push_item(mut out: String, sep: bool, delim: &str, x: &str) -> String {
    if sep {
        out.push_str(delim);
    }
    out.push_str(x);
    out
}

/// The new PATH text, or None where withEngineFolders returns env unchanged. `has_guard` / `guard`: shellGuardFolder()
/// (undefined when !has_guard); `common`: commonBinFolders(); `delim`: path.delimiter.
pub fn path_with_folders(current: &str, delim: &str, has_guard: bool, guard: &str, prepend: &Vec<String>,
                         extra: &Vec<String>, common: &Vec<String>) -> Option<String> {
    let cur = current.as_bytes();
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    split_spans(cur, delim.as_bytes()[0], &mut lo, &mut hi);
    let use_guard = has_guard && !guard.is_empty();
    let mut keep: Vec<usize> = Vec::new();
    let mut k = 0;
    while k < prepend.len() {
        if keeps(&prepend[k], has_guard, guard) {
            keep.push(k);
        }
        k += 1;
    }
    let mut added: Vec<usize> = Vec::new();
    k = 0;
    while k < extra.len() {
        if wanted(cur, &lo, &hi, use_guard, guard, prepend, &keep, extra, common, k, &extra[k]) {
            added.push(k);
        }
        k += 1;
    }
    k = 0;
    while k < common.len() {
        if wanted(cur, &lo, &hi, use_guard, guard, prepend, &keep, extra, common, extra.len() + k, &common[k]) {
            added.push(extra.len() + k);
        }
        k += 1;
    }
    if !use_guard && keep.is_empty() && added.is_empty() {
        return None;
    }
    let mut out = String::new();
    if use_guard {
        out.push_str(guard);
    }
    k = 0;
    while k < keep.len() {
        out = push_item(out, use_guard || k > 0, delim, &prepend[keep[k]]);
        k += 1;
    }
    let front = use_guard || !keep.is_empty();
    k = 0;
    while k < lo.len() {
        out = push_item(out, front || k > 0, delim, &current[lo[k]..hi[k]]);
        k += 1;
    }
    let before = front || !lo.is_empty();
    k = 0;
    while k < added.len() {
        if added[k] < extra.len() {
            out = push_item(out, before || k > 0, delim, &extra[added[k]]);
        } else {
            out = push_item(out, before || k > 0, delim, &common[added[k] - extra.len()]);
        }
        k += 1;
    }
    Some(out)
}

// ------------------------------------------------------------------ npmPackageRoots .. wingetLinksDir (engine-path.ts 44-64)
/// [join(binFolder, scoped), join(dirname(binFolder), 'lib', scoped), join(dirname(binFolder), scoped)] with
/// scoped = join('node_modules', scope, name).
pub fn npm_package_roots(win32: bool, bin_folder: &str, scope: &str, name: &str) -> Vec<String> {
    let mut s = add_part(String::new(), win32, "node_modules");
    s = add_part(s, win32, scope);
    s = add_part(s, win32, name);
    let scoped = join_end(win32, s, "node_modules");
    let parent = dirname_of(win32, bin_folder);
    let mut out: Vec<String> = Vec::new();
    let mut a = add_part(String::new(), win32, bin_folder);
    a = add_part(a, win32, &scoped);
    out.push(join_end(win32, a, bin_folder));
    let mut b = add_part(String::new(), win32, &parent);
    b = add_part(b, win32, "lib");
    b = add_part(b, win32, &scoped);
    out.push(join_end(win32, b, &parent));
    let mut c = add_part(String::new(), win32, &parent);
    c = add_part(c, win32, &scoped);
    out.push(join_end(win32, c, &parent));
    out
}

pub fn claude_native_file(win32: bool, package_root: &str) -> String {
    let mut s = add_part(String::new(), win32, package_root);
    s = add_part(s, win32, "bin");
    s = add_part(s, win32, "claude.exe");
    join_end(win32, s, package_root)
}

pub fn app_data_npm_bin(win32: bool, app_data: &str) -> String {
    let mut s = add_part(String::new(), win32, app_data);
    s = add_part(s, win32, "npm");
    join_end(win32, s, app_data)
}

pub fn winget_links_dir(win32: bool, local_app_data: &str) -> String {
    let mut s = add_part(String::new(), win32, local_app_data);
    s = add_part(s, win32, "Microsoft");
    s = add_part(s, win32, "WinGet");
    s = add_part(s, win32, "Links");
    join_end(win32, s, local_app_data)
}

// ------------------------------------------------------------------ codexNativeCandidates (engine-path.ts 70)
/// The three candidates of one triple: join(root, 'node_modules', '@openai', pkg, ...tail), join(sibling, pkg,
/// ...tail), join(root, ...tail) with tail = ['vendor', triple, 'bin', file].
fn push_triple(mut out: Vec<String>, win32: bool, root: &str, sibling: &str, pkg: &str, triple: &str, file: &str)
               -> Vec<String> {
    let mut a = add_part(String::new(), win32, root);
    a = add_part(a, win32, "node_modules");
    a = add_part(a, win32, "@openai");
    a = add_part(a, win32, pkg);
    a = add_part(a, win32, "vendor");
    a = add_part(a, win32, triple);
    a = add_part(a, win32, "bin");
    a = add_part(a, win32, file);
    out.push(join_end(win32, a, root));
    let mut b = add_part(String::new(), win32, sibling);
    b = add_part(b, win32, pkg);
    b = add_part(b, win32, "vendor");
    b = add_part(b, win32, triple);
    b = add_part(b, win32, "bin");
    b = add_part(b, win32, file);
    out.push(join_end(win32, b, sibling));
    let mut c = add_part(String::new(), win32, root);
    c = add_part(c, win32, "vendor");
    c = add_part(c, win32, triple);
    c = add_part(c, win32, "bin");
    c = add_part(c, win32, file);
    out.push(join_end(win32, c, root));
    out
}

/// arm: arch === 'arm64'; platform: 0 darwin (the default), 1 linux, 2 win32, 3 any other (only 'linux' matters).
pub fn codex_native_candidates(win32: bool, package_root: &str, arm: bool, platform: i64) -> Vec<String> {
    let linux = !win32 && platform == 1;
    let pkg = if win32 {
        if arm { "codex-win32-arm64" } else { "codex-win32-x64" }
    } else if linux {
        if arm { "codex-linux-arm64" } else { "codex-linux-x64" }
    } else if arm { "codex-darwin-arm64" } else { "codex-darwin-x64" };
    let file = if win32 { "codex.exe" } else { "codex" };
    let sibling = dirname_of(win32, package_root);
    let mut out: Vec<String> = Vec::new();
    if win32 {
        out = push_triple(out, win32, package_root, &sibling, pkg, if arm { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }, file);
    } else if linux {
        out = push_triple(out, win32, package_root, &sibling, pkg, if arm { "aarch64-unknown-linux-musl" } else { "x86_64-unknown-linux-musl" }, file);
        out = push_triple(out, win32, package_root, &sibling, pkg, if arm { "aarch64-unknown-linux-gnu" } else { "x86_64-unknown-linux-gnu" }, file);
    } else {
        out = push_triple(out, win32, package_root, &sibling, pkg, if arm { "aarch64-apple-darwin" } else { "x86_64-apple-darwin" }, file);
    }
    out
}

// ------------------------------------------------------------------ windowsPathAssemblySample (engine-path.ts 95)
// A Record<string, string> of six owned texts is a struct result (LMAPAH-G1): one entry per field, each with the three
// params of the TS function.
pub fn sample_claude_official(home: &str, _app_data: &str, _local_app_data: &str) -> String {
    let mut s = add_part(String::new(), true, home);
    s = add_part(s, true, ".local");
    s = add_part(s, true, "bin");
    s = add_part(s, true, "claude.exe");
    join_end(true, s, home)
}

/// claudeNativeFile(win32, roots[0]).
fn claude_native_of(root: &str) -> String {
    claude_native_file(true, root)
}

pub fn sample_claude_native(_home: &str, app_data: &str, _local_app_data: &str) -> String {
    let npm_bin = app_data_npm_bin(true, app_data);
    let roots = npm_package_roots(true, &npm_bin, "@anthropic-ai", "claude-code");
    claude_native_of(&roots[0])
}

pub fn sample_npm_bin(_home: &str, app_data: &str, _local_app_data: &str) -> String {
    app_data_npm_bin(true, app_data)
}

pub fn sample_winget(_home: &str, _app_data: &str, local_app_data: &str) -> String {
    winget_links_dir(true, local_app_data)
}

/// An owned copy of candidates[0].
fn own_first(x: &str) -> String {
    String::from(x)
}

pub fn sample_codex_native(_home: &str, app_data: &str, _local_app_data: &str) -> String {
    let npm_bin = app_data_npm_bin(true, app_data);
    let mut s = add_part(String::new(), true, &npm_bin);
    s = add_part(s, true, "node_modules");
    s = add_part(s, true, "@openai");
    s = add_part(s, true, "codex");
    let codex_package = join_end(true, s, &npm_bin);
    let all = codex_native_candidates(true, &codex_package, false, 0);
    own_first(&all[0])
}

pub fn sample_grok_official(home: &str, _app_data: &str, _local_app_data: &str) -> String {
    let mut s = add_part(String::new(), true, home);
    s = add_part(s, true, ".grok");
    s = add_part(s, true, "bin");
    s = add_part(s, true, "grok.exe");
    join_end(true, s, home)
}
