// LMAP-BQ hand Rust: Lair 62c32494 src/backend/engine-latest.ts `parseSemver`, `compareVersions`, `pick`, the
// `readChannelFile` verdict, `claudeConfigDir` (with the Node v26.4.0 posix / win32 `join`) and the managed settings
// path of `claudeChannel`; src/backend/migrate/markdown-file.ts `titleOf` and TITLE_MAX. Text is UTF-8; `trim()` is
// ASCII (README KD-1), core numbers longer than 15 digits are unreadable (KD-2), numeric prerelease ids compare by
// value exactly (KD-3) and the 300-unit title cut never splits a surrogate pair (KD-4). root.pruv has the same fns in
// the same order.
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helpers
// the ASCII part of the JS `trim()` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn is_digit(b: u8) -> bool {
    b >= 48 && b <= 57
}

// [0-9A-Za-z.-]
fn is_ident(b: u8) -> bool {
    is_digit(b) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 46 || b == 45
}

fn trim_start(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_space(t[k]) {
        k += 1;
    }
    k
}

fn trim_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = hi;
    while k > lo && is_space(t[k - 1]) {
        k -= 1;
    }
    k
}

fn digits_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_digit(t[k]) {
        k += 1;
    }
    k
}

fn ident_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_ident(t[k]) {
        k += 1;
    }
    k
}

// the value of 1 to 15 digits (exact in i64; never f64, LG-26)
fn read_num(t: &[u8], a: usize, b: usize) -> i64 {
    let mut v: i64 = 0;
    let mut k = a;
    while k < b {
        v = v * 10 + (t[k] - 48) as i64;
        k += 1;
    }
    v
}

// ---------------------------------------------------------------- parseSemver (43)
// /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/ over the trimmed text; pre is t[pre_lo..pre_hi]
pub struct Semver {
    ok: bool,
    major: i64,
    minor: i64,
    patch: i64,
    has_pre: bool,
    pre_lo: usize,
    pre_hi: usize,
}

fn no_semver() -> Semver {
    Semver { ok: false, major: 0, minor: 0, patch: 0, has_pre: false, pre_lo: 0, pre_hi: 0 }
}

fn parse_semver(text: &str) -> Semver {
    let t = text.as_bytes();
    let lo = trim_start(t, 0, t.len());
    let hi = trim_end(t, lo, t.len());
    let mut k = lo;
    if k < hi && t[k] == 118 {
        k += 1;
    }
    let e1 = digits_end(t, k, hi);
    if e1 == k || e1 - k > 15 || e1 == hi || t[e1] != 46 {
        return no_semver();
    }
    let major = read_num(t, k, e1);
    let e2 = digits_end(t, e1 + 1, hi);
    if e2 == e1 + 1 || e2 - (e1 + 1) > 15 || e2 == hi || t[e2] != 46 {
        return no_semver();
    }
    let minor = read_num(t, e1 + 1, e2);
    let e3 = digits_end(t, e2 + 1, hi);
    if e3 == e2 + 1 || e3 - (e2 + 1) > 15 {
        return no_semver();
    }
    let patch = read_num(t, e2 + 1, e3);
    k = e3;
    let mut has_pre = false;
    let mut pre_lo = 0;
    let mut pre_hi = 0;
    if k < hi && t[k] == 45 {
        let e = ident_end(t, k + 1, hi);
        if e == k + 1 {
            return no_semver();
        }
        has_pre = true;
        pre_lo = k + 1;
        pre_hi = e;
        k = e;
    }
    if k < hi && t[k] == 43 {
        let e = ident_end(t, k + 1, hi);
        if e == k + 1 {
            return no_semver();
        }
        k = e;
    }
    if k != hi {
        return no_semver();
    }
    Semver { ok: true, major, minor, patch, has_pre, pre_lo, pre_hi }
}

// parseSemver as one entry per field (LMAPAH-G1); the text is a (has, text) pair (LMAPAS-G1), `undefined` reads as ''
pub fn parse_semver_ok(has: bool, text: &str) -> bool {
    has && parse_semver(text).ok
}

pub fn parse_semver_major(has: bool, text: &str) -> i64 {
    if !has { return 0; }
    parse_semver(text).major
}

pub fn parse_semver_minor(has: bool, text: &str) -> i64 {
    if !has { return 0; }
    parse_semver(text).minor
}

pub fn parse_semver_patch(has: bool, text: &str) -> i64 {
    if !has { return 0; }
    parse_semver(text).patch
}

pub fn parse_semver_pre_has(has: bool, text: &str) -> bool {
    has && parse_semver(text).has_pre
}

pub fn parse_semver_pre(has: bool, text: &str) -> String {
    if !has {
        return String::new();
    }
    let s = parse_semver(text);
    if !s.has_pre {
        return String::new();
    }
    String::from(&text[s.pre_lo..s.pre_hi])
}

// ---------------------------------------------------------------- compareVersions (49)
// the end of the dot-separated id that starts at a
fn dot_end(t: &[u8], a: usize, hi: usize) -> usize {
    let mut k = a;
    while k < hi && t[k] != 46 {
        k += 1;
    }
    k
}

// /^\d+$/
fn all_digits(t: &[u8], a: usize, b: usize) -> bool {
    a < b && digits_end(t, a, b) == b
}

fn zeros_end(t: &[u8], a: usize, b: usize) -> usize {
    let mut k = a;
    while k < b && t[k] == 48 {
        k += 1;
    }
    k
}

// Number(x) < Number(y) ? -1 : 1 with exact values (KD-3): no leading zeros, the shorter is less, then bytes
fn cmp_num(x: &[u8], xa: usize, xb: usize, y: &[u8], ya: usize, yb: usize) -> i64 {
    let xs = zeros_end(x, xa, xb);
    let ys = zeros_end(y, ya, yb);
    if xb - xs != yb - ys {
        return if xb - xs < yb - ys { -1 } else { 1 };
    }
    let mut q = 0;
    while xs + q < xb && x[xs + q] == y[ys + q] {
        q += 1;
    }
    if xs + q < xb && x[xs + q] < y[ys + q] { -1 } else { 1 }
}

// x < y ? -1 : 1 (the ids are ASCII, so UTF-16 order is byte order)
fn cmp_text(x: &[u8], xa: usize, xb: usize, y: &[u8], ya: usize, yb: usize) -> i64 {
    let mut q = 0;
    while xa + q < xb && ya + q < yb && x[xa + q] == y[ya + q] {
        q += 1;
    }
    if xa + q == xb {
        return if ya + q == yb { 1 } else { -1 };
    }
    if ya + q < yb && x[xa + q] < y[ya + q] { -1 } else { 1 }
}

fn same_text(x: &[u8], xa: usize, xb: usize, y: &[u8], ya: usize, yb: usize) -> bool {
    if xb - xa != yb - ya {
        return false;
    }
    let mut q = 0;
    while xa + q < xb && x[xa + q] == y[ya + q] {
        q += 1;
    }
    xa + q == xb
}

// the prerelease ids of both sides walked in step (both present)
fn compare_pre(x: &[u8], xlo: usize, xhi: usize, y: &[u8], ylo: usize, yhi: usize) -> i64 {
    let mut xi = xlo;
    let mut yi = ylo;
    while xi <= xhi && yi <= yhi {
        let xe = dot_end(x, xi, xhi);
        let ye = dot_end(y, yi, yhi);
        if !same_text(x, xi, xe, y, yi, ye) {
            let xn = all_digits(x, xi, xe);
            let yn = all_digits(y, yi, ye);
            if xn && yn {
                return cmp_num(x, xi, xe, y, yi, ye);
            }
            if xn != yn {
                return if xn { -1 } else { 1 };
            }
            return cmp_text(x, xi, xe, y, yi, ye);
        }
        if xe == xhi && ye == yhi {
            return 0;
        }
        if xe == xhi {
            return -1;
        }
        if ye == yhi {
            return 1;
        }
        xi = xe + 1;
        yi = ye + 1;
    }
    0
}

// compareVersions as (has, value): has is false when either side is unreadable (`undefined`)
pub fn compare_versions_has(a_has: bool, a: &str, b_has: bool, b: &str) -> bool {
    parse_semver_ok(a_has, a) && parse_semver_ok(b_has, b)
}

pub fn compare_versions(a_has: bool, a: &str, b_has: bool, b: &str) -> i64 {
    if !a_has || !b_has {
        return 0;
    }
    let l = parse_semver(a);
    let r = parse_semver(b);
    if !l.ok || !r.ok {
        return 0;
    }
    if l.major != r.major {
        return if l.major < r.major { -1 } else { 1 };
    }
    if l.minor != r.minor {
        return if l.minor < r.minor { -1 } else { 1 };
    }
    if l.patch != r.patch {
        return if l.patch < r.patch { -1 } else { 1 };
    }
    if !l.has_pre || !r.has_pre {
        return if l.has_pre == r.has_pre { 0 } else if l.has_pre { -1 } else { 1 };
    }
    compare_pre(a.as_bytes(), l.pre_lo, l.pre_hi, b.as_bytes(), r.pre_lo, r.pre_hi)
}

// ---------------------------------------------------------------- pick (133)
// `typeof value === 'string'` crosses as is_string; ok is false where the TS throws
pub fn pick_ok(is_string: bool, value: &str) -> bool {
    is_string && parse_semver(value).ok
}

pub fn pick_text(is_string: bool, value: &str) -> String {
    if !is_string || !parse_semver(value).ok {
        return String::new();
    }
    let t = value.as_bytes();
    let mut lo = trim_start(t, 0, t.len());
    let hi = trim_end(t, lo, t.len());
    if t[lo] == 118 {
        lo += 1;
    }
    String::from(&value[lo..hi])
}

// ---------------------------------------------------------------- readChannelFile (72)
// the verdict once the host read the file and JSON.parse gave an object: autoUpdatesChannel as (has, text), a value
// that is not a string crossing as (true, ''). 0 'none', 1 latest, 2 stable, 3 { unknown: true }
pub fn channel_code(has: bool, value: &str) -> i64 {
    if !has {
        return 0;
    }
    if value == "latest" {
        return 1;
    }
    if value == "stable" {
        return 2;
    }
    3
}

// ---------------------------------------------------------------- claudeConfigDir (86): Node v26.4.0 path.join
fn is_sep(b: u8, win: bool) -> bool {
    b == 47 || (win && b == 92)
}

// normalizeString(t[a..b], allow_above, win ? '\' : '/')
fn normalize_string(t: &str, a: usize, b: usize, allow_above: bool, win: bool) -> String {
    let p = t.as_bytes();
    let sep: u8 = if win { 92 } else { 47 };
    let mut res = String::with_capacity(b - a);
    let mut last_seg: usize = 0;
    let mut last_slash: usize = a; // the index after the last separator
    let mut dots: i64 = 0;
    let end_sep = b > a && is_sep(p[b - 1], win);
    let mut i = a;
    while i < b || (i == b && !end_sep) {
        let mut code: u8 = 47;
        if i < b {
            code = p[i];
        }
        if is_sep(code, win) {
            if last_slash == i || dots == 1 {
                // a run of separators or a `.` part
            } else if dots == 2 {
                let rl = res.len();
                let mut above = true;
                if rl < 2 || last_seg != 2 || res.as_bytes()[rl - 1] != 46 || res.as_bytes()[rl - 2] != 46 {
                    if rl > 2 {
                        let mut j = rl;
                        while j > 0 && res.as_bytes()[j - 1] != sep {
                            j -= 1;
                        }
                        if j == 0 {
                            res.truncate(0);
                            last_seg = 0;
                        } else {
                            res.truncate(j - 1);
                            let mut m = res.len();
                            while m > 0 && res.as_bytes()[m - 1] != sep {
                                m -= 1;
                            }
                            last_seg = res.len() - m;
                        }
                        above = false;
                    } else if rl != 0 {
                        res.truncate(0);
                        last_seg = 0;
                        above = false;
                    }
                }
                if above && allow_above {
                    if res.len() > 0 {
                        res.push(sep as char);
                    }
                    res.push_str("..");
                    last_seg = 2;
                }
            } else {
                if res.len() > 0 {
                    res.push(sep as char);
                }
                res.push_str(&t[last_slash..i]);
                last_seg = i - last_slash;
            }
            last_slash = i + 1;
            dots = 0;
        } else if code == 46 && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
        i += 1;
    }
    res
}

// path.posix.join(home, '.claude')
// out + t (a String place cannot feed a builtin `str` argument, R-6d-3; the Pruv port keeps this one helper)
fn push_text(mut out: String, t: &str) -> String {
    out.push_str(t);
    out
}

fn posix_join(home: &str) -> String {
    let mut joined = String::with_capacity(home.len() + 8);
    if !home.is_empty() {
        joined.push_str(home);
        joined.push('/');
    }
    joined.push_str(".claude");
    let j = joined.as_bytes();
    let abs = j[0] == 47;
    let res = normalize_string(&joined, 0, joined.len(), !abs, false);
    if !abs {
        return res;
    }
    let mut out = String::with_capacity(res.len() + 1);
    out.push('/');
    out = push_text(out, &res);
    out
}

// path.win32.join(home, '.claude') for a home with no `:` but a drive `X:` at its start and no UNC start (README)
fn win_join(home: &str) -> String {
    let mut joined = String::with_capacity(home.len() + 8);
    if !home.is_empty() {
        joined.push_str(home);
        joined.push('\\');
    }
    joined.push_str(".claude");
    let first = if home.is_empty() { 8 } else { home.len() };
    let j = joined.as_bytes();
    let mut replace = true;
    let mut slashes = 0;
    if is_sep(j[0], true) {
        slashes = 1;
        if first > 1 && is_sep(j[1], true) {
            slashes = 2;
            if first > 2 {
                if is_sep(j[2], true) {
                    slashes = 3;
                } else {
                    replace = false;
                }
            }
        }
    }
    let mut start = 0;
    if replace {
        while slashes < j.len() && is_sep(j[slashes], true) {
            slashes += 1;
        }
        if slashes >= 2 {
            start = slashes - 1;
        }
    }
    // normalize(joined[start..]) where joined[start] is read as `\` when start > 0
    let n = joined.len();
    let mut out = String::with_capacity(n - start + 2);
    let mut root = start;
    let mut abs = false;
    if start > 0 || is_sep(j[0], true) {
        abs = true;
        root = start + 1;
        out.push('\\');
    } else if n > 2 && j[1] == 58 && ((j[0] >= 65 && j[0] <= 90) || (j[0] >= 97 && j[0] <= 122)) {
        out.push_str(&joined[0..2]);
        root = 2;
        if is_sep(j[2], true) {
            abs = true;
            root = 3;
            out.push('\\');
        }
    }
    let res = normalize_string(&joined, root, n, !abs, true);
    out = push_text(out, &res);
    if res.len() == 0 && !abs {
        out.push('.');
    }
    out
}

// claudeConfigDir(home, env): env.CLAUDE_CONFIG_DIR as (has, text), trimmed (KD-1); platform 0 darwin, 1 win32,
// 2 linux, other codes as linux (the host `join` follows the platform)
pub fn claude_config_dir(dir_has: bool, dir: &str, home: &str, platform: i64) -> String {
    if dir_has {
        let t = dir.as_bytes();
        let lo = trim_start(t, 0, t.len());
        let hi = trim_end(t, lo, t.len());
        if lo < hi {
            return String::from(&dir[lo..hi]);
        }
    }
    if platform == 1 { win_join(home) } else { posix_join(home) }
}

// claudeChannel (92): the managed settings path per platform
pub fn managed_settings_path(platform: i64) -> &'static str {
    if platform == 1 {
        return "C:\\Program Files\\ClaudeCode\\managed-settings.json";
    }
    if platform == 0 {
        return "/Library/Application Support/ClaudeCode/managed-settings.json";
    }
    "/etc/claude-code/managed-settings.json"
}

// ---------------------------------------------------------------- titleOf (markdown-file.ts 21)
// TITLE_MAX (markdown-file.ts 8), a fn (LMAPAL-G2)
pub fn title_max() -> i64 {
    300
}

// a UTF-8 lead byte (not 10xxxxxx)
fn is_lead(b: u8) -> bool {
    b < 128 || b >= 192
}

// the UTF-16 units of the char that starts with lead byte b
fn lead_units(b: u8) -> i64 {
    if b >= 240 { 2 } else { 1 }
}

// t[a..b].slice(0, 300) in UTF-16 units, never cutting a surrogate pair (KD-4)
fn title_cut(t: &str, a: usize, b: usize) -> String {
    let p = t.as_bytes();
    let max = title_max();
    let mut k = a;
    let mut units: i64 = 0;
    while k < b && !(is_lead(p[k]) && units + lead_units(p[k]) > max) {
        if is_lead(p[k]) {
            units += lead_units(p[k]);
        }
        k += 1;
    }
    String::from(&t[a..k])
}

pub fn title_of(text: &str, name: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut s = 0;
    while s <= n {
        let mut e = s;
        while e < n && t[e] != 10 {
            e += 1;
        }
        let mut le = e;
        if le > s && t[le - 1] == 13 {
            le -= 1;
        }
        let lo = trim_start(t, s, le);
        if lo < le {
            if le - s >= 2 && t[s] == 35 && t[s + 1] == 32 {
                let a = trim_start(t, s + 2, le);
                let b = trim_end(t, a, le);
                if a < b {
                    return title_cut(text, a, b);
                }
            }
            break;
        }
        s = e + 1;
    }
    let m = name.as_bytes();
    let mut bs = m.len();
    while bs > 0 && m[bs - 1] != 47 && m[bs - 1] != 92 {
        bs -= 1;
    }
    let mut dot = m.len();
    while dot > bs && m[dot - 1] != 46 {
        dot -= 1;
    }
    if dot > bs + 1 {
        return title_cut(name, bs, dot - 1);
    }
    title_cut(name, bs, m.len())
}
