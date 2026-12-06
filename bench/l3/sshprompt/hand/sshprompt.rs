// Hand Rust for the pure parts of Lair src/desktop/remote-routes/ssh-first-login.ts (d0be5789).
// Byte walks use u8 / usize; the base64 values are small i64 like the Pruv port (no u32 in Pruv).

fn marker() -> &'static str {
    "LAIR-READY-7f3a"
}

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

fn matches_at(s: &[u8], lo: usize, hi: usize, word: &[u8], fold: bool) -> bool {
    if lo > hi || word.len() > hi - lo {
        return false;
    }
    let mut j: usize = 0;
    while j < word.len() {
        let c = s[lo + j];
        let want = word[j];
        if fold {
            if lower(c) != want {
                return false;
            }
        } else if c != want {
            return false;
        }
        j += 1;
    }
    true
}

fn char_width(c: u8) -> usize {
    if c < 128 {
        return 1;
    }
    if c < 224 {
        return 2;
    }
    if c < 240 {
        return 3;
    }
    4
}

// Width of the ECMAScript whitespace / line terminator starting at i, or 0.
fn space_width(s: &[u8], i: usize, end: usize) -> usize {
    let c = s[i];
    if c < 128 {
        return if c == 32 || (c >= 9 && c <= 13) { 1 } else { 0 };
    }
    if end - i >= 2 && c == 194 && s[i + 1] == 160 {
        return 2;
    }
    if end - i < 3 {
        return 0;
    }
    let d = s[i + 1];
    let e = s[i + 2];
    if (c == 225 && d == 154 && e == 128)
        || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
        || (c == 226 && d == 129 && e == 159)
        || (c == 227 && d == 128 && e == 128)
        || (c == 239 && d == 187 && e == 191)
    {
        return 3;
    }
    0
}

fn only_space(s: &[u8], from: usize, end: usize) -> bool {
    let mut j: usize = from;
    while j < end {
        let w = space_width(s, j, end);
        if w == 0 {
            return false;
        }
        j += w;
    }
    true
}

// Start of the last `cap` UTF-16 units of s[lo..hi]; a supplementary character counts two.
fn suffix_cut(s: &[u8], lo: usize, hi: usize, cap: usize) -> usize {
    let mut i: usize = hi;
    let mut left: usize = cap;
    while i > lo {
        let mut start: usize = i - 1;
        while start > lo && s[start] >= 128 && s[start] < 192 {
            start -= 1;
        }
        let mut units: usize = 1;
        if i - start == 4 {
            units = 2;
        }
        if units > left {
            return i;
        }
        left -= units;
        i = start;
    }
    lo
}

// chunk.split(password).join(''): left-to-right, non-overlapping; an empty password removes nothing.
fn strip_password(chunk: &str, password: &str) -> String {
    let c = chunk.as_bytes();
    let p = password.as_bytes();
    let mut out = String::with_capacity(c.len());
    if p.is_empty() {
        out.push_str(chunk);
        return out;
    }
    let mut run: usize = 0;
    let mut i: usize = 0;
    while i < c.len() {
        if matches_at(c, i, c.len(), p, false)
            && chunk.is_char_boundary(i)
            && chunk.is_char_boundary(i + p.len())
        {
            out.push_str(&chunk[run..i]);
            i += p.len();
            run = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&chunk[run..]);
    out
}

fn from_cut(s: &str, lo: usize, hi: usize) -> String {
    s[lo..hi].to_string()
}

// (a + b).slice(-cap) without a split surrogate pair.
fn join_cut(a: &str, b: &str, cap: usize) -> String {
    let mut joined = String::with_capacity(a.len() + b.len());
    joined.push_str(a);
    joined.push_str(b);
    let cut = suffix_cut(joined.as_bytes(), 0, joined.len(), cap);
    if joined.is_char_boundary(cut) && joined.is_char_boundary(joined.len()) {
        return from_cut(&joined, cut, joined.len());
    }
    String::new()
}

fn contains_marker(s: &str) -> bool {
    let b = s.as_bytes();
    let m = marker().as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        if matches_at(b, i, b.len(), m, false) {
            return true;
        }
        i += 1;
    }
    false
}

// /password:\s*$|Password for/i
pub fn prompt_ends(prompt: &str) -> bool {
    let s = prompt.as_bytes();
    let n = s.len();
    let mut i: usize = 0;
    while i < n {
        if matches_at(s, i, n, b"password for", true) {
            return true;
        }
        if matches_at(s, i, n, b"password:", true) && only_space(s, i + 9, n) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn pty_tail(chunk: &str, password: &str, tail: &str) -> String {
    join_cut(tail, &strip_password(chunk, password), 2048)
}

// The prompt buffer after the step: cleared when it ends in a password question.
pub fn pty_prompt(chunk: &str, password: &str, prompt: &str) -> String {
    let joined = join_cut(prompt, &strip_password(chunk, password), 256);
    if prompt_ends(&joined) {
        return String::new();
    }
    joined
}

// 0 nothing, 1 send the password, 2 auth failed (kill).
pub fn pty_action(chunk: &str, password: &str, prompt: &str, password_sent: bool) -> i64 {
    let joined = join_cut(prompt, &strip_password(chunk, password), 256);
    if !prompt_ends(&joined) {
        return 0;
    }
    if !password_sent {
        return 1;
    }
    2
}

pub fn pty_marker(chunk: &str, password: &str, tail: &str, marker_seen: bool) -> bool {
    if marker_seen {
        return true;
    }
    contains_marker(&join_cut(tail, &strip_password(chunk, password), 2048))
}

// failure(): auth failed wins, else the host-classified code (1 auth, 2 hostkey, 3 refused, 4 timeout, 5 forward, 6 negotiate, 7 other).
pub fn pty_failure(auth_failed: bool, classified: i64) -> i64 {
    if auth_failed {
        return 1;
    }
    classified
}

fn b64(v: i64) -> i64 {
    if v < 26 {
        return 65 + v;
    }
    if v < 52 {
        return 97 + v - 26;
    }
    if v < 62 {
        return 48 + v - 52;
    }
    if v == 62 {
        return 43;
    }
    47
}

// Hand twin of the Pruv builtin string_push_char (not a Pruv fn; run.py skips it when comparing structure).
fn push_char(out: &mut String, code: i64) {
    out.push(char::from_u32(code as u32).unwrap());
}

// powershell -NoProfile -NonInteractive -EncodedCommand <base64 of the UTF-16LE script>
pub fn encoded_command(script: &str) -> String {
    let s = script.as_bytes();
    let mut out = String::with_capacity(3 * s.len() + 80);
    out.push_str("powershell -NoProfile -NonInteractive -EncodedCommand ");
    let mut n: usize = 0;
    let mut b0: i64 = 0;
    let mut b1: i64 = 0;
    let mut i: usize = 0;
    while i < s.len() {
        let c = s[i];
        let w = char_width(c);
        if w > s.len() - i {
            break;
        }
        let mut cp: i64 = c as i64;
        if w == 2 {
            cp = ((c as i64 & 31) << 6) | (s[i + 1] as i64 & 63);
        } else if w == 3 {
            cp = ((c as i64 & 15) << 12) | ((s[i + 1] as i64 & 63) << 6) | (s[i + 2] as i64 & 63);
        } else if w == 4 {
            cp = ((c as i64 & 7) << 18)
                | ((s[i + 1] as i64 & 63) << 12)
                | ((s[i + 2] as i64 & 63) << 6)
                | (s[i + 3] as i64 & 63);
        }
        let mut u0: i64 = cp;
        let mut u1: i64 = 0;
        let mut count: usize = 2;
        if cp >= 65536 {
            let v = cp - 65536;
            u0 = 55296 + (v >> 10);
            u1 = 56320 + (v & 1023);
            count = 4;
        }
        let mut t: usize = 0;
        while t < count {
            let unit = if t < 2 { u0 } else { u1 };
            let byte = if t % 2 == 0 { unit & 255 } else { unit >> 8 };
            if n == 0 {
                b0 = byte;
                n = 1;
            } else if n == 1 {
                b1 = byte;
                n = 2;
            } else {
                push_char(&mut out, b64(b0 >> 2));
                push_char(&mut out, b64(((b0 & 3) << 4) | (b1 >> 4)));
                push_char(&mut out, b64(((b1 & 15) << 2) | (byte >> 6)));
                push_char(&mut out, b64(byte & 63));
                n = 0;
            }
            t += 1;
        }
        i += w;
    }
    if n == 1 {
        push_char(&mut out, b64(b0 >> 2));
        push_char(&mut out, b64((b0 & 3) << 4));
        out.push_str("==");
    } else if n == 2 {
        push_char(&mut out, b64(b0 >> 2));
        push_char(&mut out, b64(((b0 & 3) << 4) | (b1 >> 4)));
        push_char(&mut out, b64((b1 & 15) << 2));
        out.push('=');
    }
    out
}

pub fn password_ok(text: &str) -> bool {
    let s = text.as_bytes();
    if s.is_empty() {
        return false;
    }
    let mut i: usize = 0;
    while i < s.len() {
        if s[i] == 13 || s[i] == 10 || s[i] == 0 {
            return false;
        }
        i += 1;
    }
    true
}

pub fn key_line_ok(text: &str, key_count: i64) -> bool {
    let s = text.as_bytes();
    let mut i: usize = 0;
    while i < s.len() {
        if s[i] == 13 || s[i] == 10 {
            return false;
        }
        i += 1;
    }
    key_count == 1
}

pub fn key_write(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 3);
    out.push('\n');
    out.push_str(line);
    out.push('\n');
    out.push('\u{4}');
    out
}

// 0 keep polling, 1 cancelled, 2 tunnel exited (the host reports its failure), 3 opened, 4 timeout.
pub fn poll_verdict(aborted: bool, exited: bool, connected: bool, now: i64, deadline: i64) -> i64 {
    if aborted {
        return 1;
    }
    if exited {
        return 2;
    }
    if connected {
        return 3;
    }
    if now >= deadline {
        return 4;
    }
    0
}

// 0 done, 1 auth, 2 hostkey, 3 refused, 4 timeout, 5 forward, 6 other, 7 cancelled.
// failure_code is the pty_failure code (1..5 stay, 6 negotiate and 7 other become 6).
pub fn install_outcome(closed: bool, timed_out: bool, auth_failed: bool, exit_code: i64, marker: bool, failure_code: i64) -> i64 {
    if timed_out {
        if closed {
            return 7;
        }
        return 4;
    }
    if closed {
        return 7;
    }
    if auth_failed {
        return 1;
    }
    if exit_code == 0 && marker {
        return 0;
    }
    if failure_code >= 1 && failure_code <= 5 {
        return failure_code;
    }
    6
}
