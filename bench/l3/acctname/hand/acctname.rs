// LMAP-CW hand Rust: Lair src/backend/accounts.ts (a5814a70) MAX_ACCOUNTS, ID, validAccountId, accountName,
// checkAccountName, accountHome; written first. Texts are UTF-8 `&str`; the engine is a code 0..9 in EngineId type order
// (core-types.ts:7,12; ENGINE_IDS in contracts.ts:472 puts agy before grok, the host maps).
#![allow(dead_code)]

/// MAX_ACCOUNTS: extra accounts per engine.
pub fn max_accounts() -> i64 { 8 }

fn is_hex_lower(c: u8) -> bool { (c >= 48 && c <= 57) || (c >= 97 && c <= 102) }

/// `/^acc_[a-f\d]{16}$/.test(value)`.
pub fn valid_account_id(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 20 {
        return false;
    }
    if b[0] != 97 || b[1] != 99 || b[2] != 99 || b[3] != 95 {
        return false;
    }
    let mut k = 4;
    while k < 20 {
        if !is_hex_lower(b[k]) {
            return false;
        }
        k += 1;
    }
    true
}

/// Byte length of a JS white space / line terminator char starting at `k` within t[k..hi), 0 if none.
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 {
        return 2;
    }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at `hi` within t[lo..hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 0xE1 && d == 0x9A && c == 0x80)
            || (a == 0xE2 && d == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && d == 0x81 && c == 0x9F)
            || (a == 0xE3 && d == 0x80 && c == 0x80)
            || (a == 0xEF && d == 0xBB && c == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// accountName: JS `trim()`, then 1..=40 code points and no C0 / DEL / C1 / U+2028 / U+2029; None otherwise.
pub fn account_name(value: &str) -> Option<String> {
    let t = value.as_bytes();
    let n = t.len();
    let mut lo = 0;
    while lo < n {
        let s = space_at(t, lo, n);
        if s == 0 {
            break;
        }
        lo += s;
    }
    let mut hi = n;
    while hi > lo {
        let s = space_before(t, lo, hi);
        if s == 0 {
            break;
        }
        hi -= s;
    }
    if lo == hi {
        return None;
    }
    let mut count = 0;
    let mut k = lo;
    while k < hi {
        let c = t[k];
        if c < 32 || c == 127 {
            return None;
        }
        if c == 0xC2 && k + 1 < hi && t[k + 1] >= 0x80 && t[k + 1] <= 0x9F {
            return None;
        }
        if c == 0xE2 && k + 2 < hi && t[k + 1] == 0x80 && (t[k + 2] == 0xA8 || t[k + 2] == 0xA9) {
            return None;
        }
        if c < 128 || c >= 192 {
            count += 1;
            if count > 40 {
                return None;
            }
        }
        k += 1;
    }
    Some(String::from(&value[lo..hi]))
}

fn fold(c: u8) -> u8 { if c >= 65 && c <= 90 { c + 32 } else { c } }

/// `a.toLowerCase() === b.toLowerCase()` with an ASCII fold (KD-2), in place.
fn eq_fold(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut k = 0;
    while k < x.len() {
        if fold(x[k]) != fold(y[k]) {
            return false;
        }
        k += 1;
    }
    true
}

fn same_text(a: &str, b: &str) -> bool { a == b }

/// checkAccountName: Err(1) bad name shape, Err(2) the name is taken in this engine (case-folded), else Ok(name).
pub fn check_account_name(engine: i64, raw: &str, acc_engine: &[i64], acc_id: &Vec<String>, acc_name: &Vec<String>,
    login_name: &Option<String>, except_account: &Option<String>, except_login: bool) -> Result<String, i64> {
    let name = match account_name(raw) {
        Some(x) => x,
        None => return Err(1),
    };
    let mut i = 0;
    while i < acc_engine.len() {
        if acc_engine[i] == engine && eq_fold(&acc_name[i], &name) {
            let skip = match except_account {
                Some(e) => same_text(&acc_id[i], e),
                None => false,
            };
            if !skip {
                return Err(2);
            }
        }
        i += 1;
    }
    if !except_login {
        if let Some(l) = login_name {
            if eq_fold(l, &name) {
                return Err(2);
            }
        }
    }
    Ok(name)
}

/// The engine id text of a code in EngineId type order.
fn engine_name(engine: i64) -> &'static str {
    match engine {
        0 => "codex",
        1 => "claude",
        2 => "grok",
        3 => "agy",
        4 => "opencode",
        5 => "kiro",
        6 => "qwen",
        7 => "gemini",
        8 => "copilot",
        _ => "cursor",
    }
}

/// accountHome: Err(1) for a bad id, else `<dataDir>/engine-homes/<engine>/<id>` (POSIX join; KD-3 for a non-normal
/// dataDir).
pub fn account_home(data_dir: &str, engine: i64, id: &str) -> Result<String, i64> {
    if !valid_account_id(id) {
        return Err(1);
    }
    let e = engine_name(engine);
    let mut out = String::with_capacity(data_dir.len() + 34 + e.len());
    out.push_str(data_dir);
    let d = data_dir.as_bytes();
    if !d.is_empty() && d[d.len() - 1] != 47 {
        out.push('/');
    }
    out.push_str("engine-homes/");
    out.push_str(e);
    out.push('/');
    out.push_str(id);
    Ok(out)
}
