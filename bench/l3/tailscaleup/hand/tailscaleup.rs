// The Pruv string catalogue caps a String at 2^40 bytes; the guards mirror its pushes.
const CAP: usize = 1099511627776;

// JS whitespace restricted to ASCII (KD): tab..CR and space.
fn is_ws(b: u8) -> bool
{
    return (b >= 9 && b <= 13) || b == 32;
}

fn low(b: u8) -> u8
{
    if b >= 65 && b <= 90 { return b + 32; }
    return b;
}

// End of the `https?://\S+` run that starts at i inside [0, b), or 0 when none starts there.
fn url_end(t: &[u8], i: usize, b: usize) -> usize
{
    if i + 4 > b { return 0; }
    if low(t[i]) != 104 || low(t[i + 1]) != 116 || low(t[i + 2]) != 116 || low(t[i + 3]) != 112 { return 0; }
    let mut p: usize = i + 4;
    if p < b && low(t[p]) == 115 { p += 1; }
    if p + 3 >= b { return 0; }
    if t[p] != 58 || t[p + 1] != 47 || t[p + 2] != 47 { return 0; }
    p += 3;
    if is_ws(t[p]) { return 0; }
    while p < b && !is_ws(t[p]) {
        p += 1;
    }
    return p;
}

// reason(): urls become [url], trim, then at most 200 UTF-16 units (KD-2: whole code points kept).
pub fn reason_text(text: &str) -> String
{
    let mut out = String::new();
    let t: &[u8] = text.as_bytes();
    let n: usize = t.len();
    if n == 0 { return out; }
    let mut a: usize = 0;
    while a < n && is_ws(t[a]) {
        a += 1;
    }
    let mut b: usize = n;
    while b > a && is_ws(t[b - 1]) {
        b -= 1;
    }
    let mut copied: usize = a;
    let mut i: usize = a;
    let mut units: usize = 0;
    while i < b {
        let c: u8 = t[i];
        let mut e: usize = 0;
        if c == 104 || c == 72 { e = url_end(t, i, b); }
        if e > 0 {
            if text.is_char_boundary(copied) && text.is_char_boundary(i) && out.len() + (i - copied) <= CAP {
                out.push_str(&text[copied..i]);
            }
            if units + 5 > 200 {
                let room: usize = 200 - units;
                if room == 1 { out.push_str("["); }
                if room == 2 { out.push_str("[u"); }
                if room == 3 { out.push_str("[ur"); }
                if room == 4 { out.push_str("[url"); }
                return out;
            }
            out.push_str("[url]");
            units += 5;
            i = e;
            copied = e;
        } else {
            if c < 128 || 192 <= c {
                let mut w: usize = 1;
                if c >= 240 { w = 2; }
                if units + w > 200 {
                    if text.is_char_boundary(copied) && text.is_char_boundary(i) && out.len() + (i - copied) <= CAP {
                        out.push_str(&text[copied..i]);
                    }
                    return out;
                }
                units += w;
            }
            i += 1;
        }
    }
    if text.is_char_boundary(copied) && text.is_char_boundary(b) && out.len() + (b - copied) <= CAP {
        out.push_str(&text[copied..b]);
    }
    return out;
}

// reason(err || out): a whitespace-only err still wins over out, then the host falls back to `exit <code>`.
pub fn failed_reason(err: &str, out: &str) -> String
{
    if err.len() > 0 { return reason_text(err); }
    return reason_text(out);
}

// 0: no hint (Windows), 1: the `sudo tailscale up` text.
pub fn denied_hint(win32: bool) -> i64
{
    if win32 { return 0; }
    return 1;
}

// err + "\n" + out without building it.
fn byte_at(e: &[u8], o: &[u8], i: usize) -> u8
{
    if i < e.len() { return e[i]; }
    if i == e.len() { return 10; }
    return o[i - e.len() - 1];
}

fn lit(e: &[u8], o: &[u8], n: usize, p: usize, w: &[u8]) -> bool
{
    if p + w.len() > n { return false; }
    let mut k: usize = 0;
    while k < w.len() {
        if low(byte_at(e, o, p + k)) != w[k] { return false; }
        k += 1;
    }
    return true;
}

fn skip_ws(e: &[u8], o: &[u8], n: usize, p: usize) -> usize
{
    let mut q: usize = p;
    while q < n && is_ws(byte_at(e, o, q)) {
        q += 1;
    }
    return q;
}

// /requires\s+mentioning\s+all\s+non-default\s+flags/i at position i.
fn needs_at(e: &[u8], o: &[u8], n: usize, i: usize) -> bool
{
    if !lit(e, o, n, i, "requires".as_bytes()) { return false; }
    let mut p: usize = i + 8;
    let mut q: usize = skip_ws(e, o, n, p);
    if q == p { return false; }
    if !lit(e, o, n, q, "mentioning".as_bytes()) { return false; }
    p = q + 10;
    q = skip_ws(e, o, n, p);
    if q == p { return false; }
    if !lit(e, o, n, q, "all".as_bytes()) { return false; }
    p = q + 3;
    q = skip_ws(e, o, n, p);
    if q == p { return false; }
    if !lit(e, o, n, q, "non-default".as_bytes()) { return false; }
    p = q + 11;
    q = skip_ws(e, o, n, p);
    if q == p { return false; }
    return lit(e, o, n, q, "flags".as_bytes());
}

// /Access denied|permission denied|profiles access denied|checkprefs access denied/i at position i.
fn denied_at(e: &[u8], o: &[u8], n: usize, i: usize) -> bool
{
    return lit(e, o, n, i, "access denied".as_bytes()) || lit(e, o, n, i, "permission denied".as_bytes())
        || lit(e, o, n, i, "profiles access denied".as_bytes()) || lit(e, o, n, i, "checkprefs access denied".as_bytes());
}

// 0: neither text test matches err + "\n" + out, 1: needs-app, 2: denied (needs-app is tested first).
pub fn up_text_class(err: &str, out: &str) -> i64
{
    let e: &[u8] = err.as_bytes();
    let o: &[u8] = out.as_bytes();
    let n: usize = e.len() + 1 + o.len();
    let mut i: usize = 0;
    while i < n {
        if needs_at(e, o, n, i) { return 1; }
        i += 1;
    }
    i = 0;
    while i < n {
        if denied_at(e, o, n, i) { return 2; }
        i += 1;
    }
    return 0;
}

// A launched tray, no login url, the first child timed out and the app is not closing: run exactly once more.
pub fn retry_up(launched: bool, login: bool, timed_out: bool, closing: bool) -> bool
{
    return launched && !login && timed_out && !closing;
}

// Before the first child: 0 run it, 1 missing binary, 2 already running, 3 error (closing).
pub fn pre_verdict(missing: bool, running: bool, closing: bool) -> i64
{
    if missing { return 1; }
    if running { return 2; }
    if closing { return 3; }
    return 0;
}

// After the retry check: 0 run again, 1 running, 2 error (closing).
pub fn retry_verdict(running: bool, closing: bool) -> i64
{
    if running { return 1; }
    if closing { return 2; }
    return 0;
}

// text_class 0 none / 1 needs-app / 2 denied; state_code 0 other / 1 Running / 2 NeedsMachineAuth.
// 0 login, 1 needs-app, 2 denied, 3 running, 4 machine-auth, 5 timeout, 6 error with a reason.
pub fn final_verdict(login: bool, text_class: i64, state_code: i64, timed_out: bool) -> i64
{
    if login { return 0; }
    if text_class == 1 { return 1; }
    if text_class == 2 { return 2; }
    if state_code == 1 { return 3; }
    if state_code == 2 { return 4; }
    if timed_out { return 5; }
    return 6;
}
