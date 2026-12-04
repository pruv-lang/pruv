// LMAP-BN hand Rust: Lair 62c32494 src/backend/write-guard.ts (REASON, DEVICE, isGitPart, windowsUnknown and the pure
// steps of checkWritePath), written first. Text is UTF-8 and is walked as bytes: every test in these lines is on
// ASCII bytes or on the three 2-byte superscripts `¹²³`, so a byte walk splits where the UTF-16 walk splits. DEVICE's
// `/i` (no `u`) and isGitPart's `toLowerCase() === '.git'` are exact with an ASCII fold (README); norm's `toLowerCase`
// is ASCII (KD-2). Offsets returned to the host count UTF-16 units. Platform: 0 posix, 1 win32. The fns are in the
// same order as root.pruv.
#![allow(dead_code)]

// ---------------------------------------------------------------- REASON (l9) as codes (0 is ok) and texts
pub fn reason_code_unknown() -> i64 {
    return 1;
}

pub fn reason_code_outside() -> i64 {
    return 2;
}

pub fn reason_code_link() -> i64 {
    return 3;
}

pub fn reason_code_git() -> i64 {
    return 4;
}

pub fn reason_text_unknown() -> &'static str {
    return "확인할 수 없는 경로야. 작업 폴더 안의 일반 경로를 써 줘.";
}

pub fn reason_text_outside() -> &'static str {
    return "작업 폴더 밖 경로야. 작업 폴더 안에만 쓸 수 있어.";
}

pub fn reason_text_link() -> &'static str {
    return "링크를 거치는 경로야. 작업 폴더 안의 일반 파일만 고쳐 줘.";
}

pub fn reason_text_git() -> &'static str {
    return ".git 아래 경로야. .git 은 고치지 마.";
}

// WriteCheck (l7): `ok` is the reason code 0
pub fn write_check_ok(reason: i64) -> bool {
    return reason == 0;
}

// ---------------------------------------------------------------- bytes
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    return b;
}

fn is_slash(b: u8) -> bool {
    return b == 47 || b == 92;
}

fn is_sep(b: u8, platform: i64) -> bool {
    return b == 47 || (platform == 1 && b == 92);
}

// the end of t[lo..hi] with a trailing run of `.` and ` ` dropped (`replace(/[. ]+$/, '')`)
fn trim_dots(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut e: usize = hi;
    while e > lo && (t[e - 1] == 46 || t[e - 1] == 32) {
        e = e - 1;
    }
    return e;
}

// ---------------------------------------------------------------- DEVICE (l15)
// lower(t[at..at + 3]) == x y z
fn word3(t: &[u8], at: usize, x: u8, y: u8, z: u8) -> bool {
    return lower(t[at]) == x && lower(t[at + 1]) == y && lower(t[at + 2]) == z;
}

// `(\.|$)` at e of t[..hi]
fn dev_end(t: &[u8], e: usize, hi: usize) -> bool {
    return e == hi || t[e] == 46;
}

// the end of `[0-9¹²³]` at t[at..hi], or 0 when there is none (at >= 3 here)
fn digit_end(t: &[u8], at: usize, hi: usize) -> usize {
    if at < hi && t[at] >= 48 && t[at] <= 57 {
        return at + 1;
    }
    if at + 1 < hi && t[at] == 194 && (t[at + 1] == 185 || t[at + 1] == 178 || t[at + 1] == 179) {
        return at + 2;
    }
    return 0;
}

// DEVICE.test(t[lo..hi]): the alternatives in regex order, each followed by `.` or the end
fn device_at(t: &[u8], lo: usize, hi: usize) -> bool {
    if hi - lo < 3 {
        return false;
    }
    if word3(t, lo, 99, 111, 110) {
        if dev_end(t, lo + 3, hi) {
            return true;
        }
        if hi - lo >= 6 && lower(t[lo + 3]) == 105 && lower(t[lo + 4]) == 110 && t[lo + 5] == 36 && dev_end(t, lo + 6, hi) {
            return true;
        }
        return hi - lo >= 7 && lower(t[lo + 3]) == 111 && lower(t[lo + 4]) == 117 && lower(t[lo + 5]) == 116
            && t[lo + 6] == 36 && dev_end(t, lo + 7, hi);
    }
    if word3(t, lo, 112, 114, 110) || word3(t, lo, 97, 117, 120) || word3(t, lo, 110, 117, 108) {
        return dev_end(t, lo + 3, hi);
    }
    if word3(t, lo, 99, 111, 109) || word3(t, lo, 108, 112, 116) {
        let e: usize = digit_end(t, lo + 3, hi);
        return e > 0 && dev_end(t, e, hi);
    }
    return false;
}

pub fn device_name(part: &str) -> bool {
    let t = part.as_bytes();
    return device_at(t, 0, t.len());
}

// ---------------------------------------------------------------- isGitPart (l18)
pub fn is_git_part(part: &str) -> bool {
    let t = part.as_bytes();
    let e: usize = trim_dots(t, 0, t.len());
    return e == 4 && t[0] == 46 && lower(t[1]) == 103 && lower(t[2]) == 105 && lower(t[3]) == 116;
}

// ---------------------------------------------------------------- windowsUnknown (l23)
pub fn windows_unknown(raw: &str) -> bool {
    let t = raw.as_bytes();
    let n: usize = t.len();
    // /^[\\/]{2}[?.][\\/]/
    if n >= 4 && is_slash(t[0]) && is_slash(t[1]) && (t[2] == 63 || t[2] == 46) && is_slash(t[3]) {
        return true;
    }
    // /^[a-z]:(?![\\/])/i, and the `^[a-z]:` that `rest` drops
    let drive: bool = n >= 2 && ((t[0] >= 65 && t[0] <= 90) || (t[0] >= 97 && t[0] <= 122)) && t[1] == 58;
    if drive && (n == 2 || !is_slash(t[2])) {
        return true;
    }
    let start: usize = if drive { 2 } else { 0 };
    // rest.includes(':')
    let mut k: usize = start;
    while k < n {
        if t[k] == 58 {
            return true;
        }
        k = k + 1;
    }
    // rest.split(/[\\/]+/).some(part => DEVICE.test(part.replace(/[. ]+$/, ''))): an empty part never matches
    let mut lo: usize = start;
    k = start;
    while k < n {
        if is_slash(t[k]) {
            if device_at(t, lo, trim_dots(t, lo, k)) {
                return true;
            }
            lo = k + 1;
        }
        k = k + 1;
    }
    return device_at(t, lo, trim_dots(t, lo, n));
}

// ---------------------------------------------------------------- checkWritePath (l36), the pure steps
// l38 after the host's `typeof` test: true when the target is refused as unknown
pub fn target_precheck(target: &str) -> bool {
    let t = target.as_bytes();
    let n: usize = t.len();
    if n == 0 || t[0] == 126 {
        return true;
    }
    let mut k: usize = 0;
    while k < n {
        if t[k] == 0 || t[k] == 36 || t[k] == 37 {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// text[..hi], on win32 with `/` as `\` and A-Z lowered (KD-2: `toLowerCase` is ASCII)
fn fold_to(text: &str, hi: usize, platform: i64) -> String {
    let t = text.as_bytes();
    let mut out: String = String::with_capacity(hi);
    if platform != 1 {
        out.push_str(&text[0..hi]);
        return out;
    }
    let mut run: usize = 0;
    let mut k: usize = 0;
    while k < hi {
        let b: u8 = t[k];
        if b == 47 || (b >= 65 && b <= 90) {
            out.push_str(&text[run..k]);
            if b == 47 {
                out.push(92 as char);
            } else {
                out.push((b + 32) as char);
            }
            run = k + 1;
        }
        k = k + 1;
    }
    out.push_str(&text[run..hi]);
    return out;
}

// l53 `full`: the target as compared (win32: `/` as `\`, lowered; no trailing strip)
pub fn fold(text: &str, platform: i64) -> String {
    return fold_to(text, text.len(), platform);
}

// l50 `norm`: the fold with the trailing `[\\/]+` dropped (on every platform)
pub fn norm(text: &str, platform: i64) -> String {
    let t = text.as_bytes();
    let mut hi: usize = t.len();
    while hi > 0 && is_slash(t[hi - 1]) {
        hi = hi - 1;
    }
    return fold_to(text, hi, platform);
}

// UTF-16 length of t[a..b]
fn units(t: &[u8], a: usize, b: usize) -> i64 {
    let mut n: i64 = 0;
    let mut i: usize = a;
    while i < b {
        let c = t[i];
        if c >= 240 {
            n = n + 2;
        } else if c < 128 || c >= 192 {
            n = n + 1;
        }
        i = i + 1;
    }
    return n;
}

// l54: `head && (full === head || full.startsWith(head + sep))`
pub fn head_match_matched(head: &str, full: &str, platform: i64) -> bool {
    let h = head.as_bytes();
    let f = full.as_bytes();
    let n: usize = h.len();
    if n == 0 || f.len() < n || &f[0..n] != h {
        return false;
    }
    let sep: u8 = if platform == 1 { 92 } else { 47 };
    return f.len() == n || f[n] == sep;
}

// l54 `tail = target.slice(head.length)`: the offset in UTF-16 units, 0 when there is no match
pub fn head_match_tail(head: &str, full: &str, platform: i64) -> i64 {
    if !head_match_matched(head, full, platform) {
        return 0;
    }
    let h = head.as_bytes();
    return units(h, 0, h.len());
}

// l57 `tail.split(sepRe).filter(Boolean)`
pub fn names_of(tail: &str, platform: i64) -> Vec<String> {
    let t = tail.as_bytes();
    let n: usize = t.len();
    let mut out: Vec<String> = Vec::new();
    let mut lo: usize = 0;
    let mut k: usize = 0;
    while k <= n {
        if k == n || is_sep(t[k], platform) {
            if lo < k {
                out.push(String::from(&tail[lo..k]));
            }
            lo = k + 1;
        }
        k = k + 1;
    }
    return out;
}

// l89 `below.some(isGitPart)`
pub fn has_git_part(names: &[String]) -> bool {
    let mut q: usize = 0;
    while q < names.len() {
        if is_git_part(&names[q]) {
            return true;
        }
        q = q + 1;
    }
    return false;
}
