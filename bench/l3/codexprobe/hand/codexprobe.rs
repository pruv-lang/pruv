fn auth_token(kind: i64, text: &str) -> bool {
    if kind == 1 { return true; }
    if kind != 2 { return false; }
    if text.len() == 3 { return text == "401"; }
    if text.len() != 12 { return false; }
    let bytes = text.as_bytes();
    let want = b"unauthorized";
    let mut i: usize = 0;
    while i < 12 {
        let b: u8 = bytes[i];
        let lower = want[i];
        if b != lower && b != lower - 32 { return false; }
        i += 1;
    }
    true
}

pub fn auth_rejection(k0: i64, t0: &str, k1: i64, t1: &str, k2: i64, t2: &str,
                      k3: i64, t3: &str, k4: i64, t4: &str, k5: i64, t5: &str) -> bool {
    auth_token(k0, t0) || auth_token(k1, t1) || auth_token(k2, t2)
        || auth_token(k3, t3) || auth_token(k4, t4) || auth_token(k5, t5)
}

pub fn account_kind(requires_bool: bool, account: i64, tag: i64) -> i64 {
    if !requires_bool || account == 2 { return -1; }
    if account == 0 { return 0; }
    tag + 1
}

fn text_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i: usize = 0;
    let mut units: usize = 0;
    while i < n {
        if text.is_char_boundary(i) {
            let b: u8 = bytes[i];
            let count: usize = if b >= 240 { 2 } else { 1 };
            if units + count > 200 { return i; }
            units += count;
        }
        i += 1;
    }
    n
}

pub fn text_keep(text: &str) -> String {
    let end = text_end(text);
    text[..end].to_owned()
}

pub fn limited_code(valid: bool, allowed_kind: bool, allowed: bool, reached_is_string: bool) -> i64 {
    if !valid { return -1; }
    if (allowed_kind && !allowed) || (!allowed_kind && reached_is_string) { return 1; }
    0
}

pub fn window_end(percent_floor: i64, percent_kind: i64, resets_at: i64, resets_integer: bool) -> i64 {
    if (percent_kind == 2 || (percent_kind == 1 && percent_floor >= 100))
        && resets_integer && resets_at > 0 && resets_at <= 9007199254740991 {
        return resets_at;
    }
    0
}

pub fn limits_resets_at(limited: bool, primary: i64, secondary: i64) -> String {
    let end = if primary >= secondary { primary } else { secondary };
    if !limited || end == 0 { return String::new(); }
    if end > 8640000000000 { return "!".to_owned(); }
    if end <= 253402300799 { return iso_from_ms(end * 1000); }
    let cycles = (end - 253402300800) / 12622780800 + 1;
    let base = end - cycles * 12622780800;
    let iso = iso_from_ms(base * 1000);
    expanded_iso(&iso, cycles)
}

fn expanded_iso(iso: &str, cycles: i64) -> String {
    let bytes = iso.as_bytes();
    let a: u8 = bytes[0] % 16;
    let b: u8 = bytes[1] % 16;
    let c: u8 = bytes[2] % 16;
    let d: u8 = bytes[3] % 16;
    let base_year = u16::from(a) * 1000 + u16::from(b) * 100 + u16::from(c) * 10 + u16::from(d);
    let year = cycles * 400 + i64::from(base_year);
    if !iso.is_char_boundary(4) { return "!".to_owned(); }
    let mut out = String::with_capacity(27);
    out.push('+');
    push_int_pad(&mut out, year, 6);
    out.push_str(&iso[4..24]);
    out
}

// The write path of the shared isotime module.
fn iso_from_ms(ms: i64) -> String {
    let t0 = ms + 62167219200000;
    let n = t0 / 86400000;
    let t = t0 - n * 86400000;
    let zz = n + 146037;
    let era = zz / 146097;
    let doe = zz - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mut m = mp + 3;
    let mut y = yoe + era * 400 - 400;
    if mp >= 10 {
        m = mp - 9;
        y += 1;
    }
    let h = t / 3600000;
    let mi = (t / 60000) % 60;
    let s = (t / 1000) % 60;
    let f = t % 1000;
    let mut out = String::with_capacity(24);
    push_int_pad(&mut out, y, 4);
    out.push('-');
    push_int_pad(&mut out, m, 2);
    out.push('-');
    push_int_pad(&mut out, d, 2);
    out.push('T');
    push_int_pad(&mut out, h, 2);
    out.push(':');
    push_int_pad(&mut out, mi, 2);
    out.push(':');
    push_int_pad(&mut out, s, 2);
    out.push('.');
    push_int_pad(&mut out, f, 3);
    out.push('Z');
    out
}

fn push_int_pad(out: &mut String, value: i64, width: usize) {
    use std::fmt::Write;
    write!(out, "{value:0width$}").unwrap();
}
