fn space3(a: u8, b: u8, c: u8) -> bool {
    return (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191);
}

fn space_at(text: &str, lo: usize, hi: usize) -> usize {
    let bytes = text.as_bytes();
    let c = bytes[lo];
    if c == 32 || (9 <= c && c <= 13) { return 1; }
    if hi - lo >= 2 && c == 194 && bytes[lo + 1] == 160 { return 2; }
    if hi - lo >= 3 && space3(c, bytes[lo + 1], bytes[lo + 2]) { return 3; }
    return 0;
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    let bytes = text.as_bytes();
    let c = bytes[hi - 1];
    if c == 32 || (9 <= c && c <= 13) { return 1; }
    if hi - lo >= 2 && bytes[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 && space3(bytes[hi - 3], bytes[hi - 2], c) { return 3; }
    return 0;
}

fn matches(text: &str, lo: usize, hi: usize, name: &str, fold: bool) -> bool {
    let bytes = text.as_bytes();
    let expected = name.as_bytes();
    if hi - lo != expected.len() { return false; }
    let mut i = 0;
    while i < expected.len() {
        let mut c = bytes[lo + i];
        if fold && 65 <= c && c <= 90 { c = c + 32; }
        if c != expected[i] { return false; }
        i = i + 1;
    }
    return true;
}

fn push_key(out0: String, accelerator: &str, mac: bool) -> String {
    let mut out = out0;
    let bytes = accelerator.as_bytes();
    let n = bytes.len();
    let mut start = 0;
    let mut i = 0;
    let mut key_lo = 0;
    let mut key_hi = 0;
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut cmd = false;
    while i <= n {
        if i == n || bytes[i] == 43 {
            let mut lo = start;
            let mut hi = i;
            while lo < hi {
                let width = space_at(accelerator, lo, hi);
                if width == 0 { break; }
                lo = lo + width;
            }
            while lo < hi {
                let width = space_before(accelerator, lo, hi);
                if width == 0 { break; }
                hi = hi - width;
            }
            if lo < hi {
                if matches(accelerator, lo, hi, "commandorcontrol", true)
                    || matches(accelerator, lo, hi, "commandorctrl", true)
                    || matches(accelerator, lo, hi, "cmdorctrl", true)
                    || matches(accelerator, lo, hi, "cmdorcontrol", true)
                {
                    if mac { cmd = true; } else { ctrl = true; }
                } else if matches(accelerator, lo, hi, "command", true)
                    || matches(accelerator, lo, hi, "cmd", true)
                    || matches(accelerator, lo, hi, "super", true)
                    || matches(accelerator, lo, hi, "meta", true)
                {
                    cmd = true;
                } else if matches(accelerator, lo, hi, "control", true)
                    || matches(accelerator, lo, hi, "ctrl", true)
                {
                    ctrl = true;
                } else if matches(accelerator, lo, hi, "alt", true)
                    || matches(accelerator, lo, hi, "option", true)
                {
                    alt = true;
                } else if matches(accelerator, lo, hi, "shift", true) {
                    shift = true;
                } else {
                    key_lo = lo;
                    key_hi = hi;
                }
            }
            start = i + 1;
        }
        i = i + 1;
    }
    if mac {
        if ctrl { out.push_str("⌃"); }
        if alt { out.push_str("⌥"); }
        if shift { out.push_str("⇧"); }
        if cmd { out.push_str("⌘"); }
        if matches(accelerator, key_lo, key_hi, "Return", false) || matches(accelerator, key_lo, key_hi, "Enter", false) {
            out.push_str("↩");
            return out;
        }
        if matches(accelerator, key_lo, key_hi, "Up", false) { out.push_str("↑"); return out; }
        if matches(accelerator, key_lo, key_hi, "Down", false) { out.push_str("↓"); return out; }
        if matches(accelerator, key_lo, key_hi, "Left", false) { out.push_str("←"); return out; }
        if matches(accelerator, key_lo, key_hi, "Right", false) { out.push_str("→"); return out; }
        if matches(accelerator, key_lo, key_hi, "Tab", false) { out.push_str("⇥"); return out; }
        if matches(accelerator, key_lo, key_hi, "Backspace", false) { out.push_str("⌫"); return out; }
        if matches(accelerator, key_lo, key_hi, "Delete", false) { out.push_str("⌦"); return out; }
        if matches(accelerator, key_lo, key_hi, "Escape", false) { out.push_str("⎋"); return out; }
    } else {
        if ctrl { out.push_str("Ctrl+"); }
        if alt { out.push_str("Alt+"); }
        if shift { out.push_str("Shift+"); }
        if cmd { out.push_str("Super+"); }
    }
    if key_hi - key_lo == 1 {
        let c = bytes[key_lo];
        if 97 <= c && c <= 122 {
            out.push((c - 32) as char);
            return out;
        }
    }
    out.push_str(&accelerator[key_lo..key_hi]);
    return out;
}

pub fn format_key(accelerator: &str, mac: bool) -> String {
    let out = String::with_capacity(accelerator.len() + 24);
    return push_key(out, accelerator, mac);
}

pub fn format_accelerator(accelerator: &str, platform: &str) -> String {
    return format_key(accelerator, platform == "darwin");
}

pub fn format_keys(keys: &[String], mac: bool) -> String {
    let mut out = String::with_capacity(keys.len() * 8);
    let mut i = 0;
    while i < keys.len() {
        let key = keys[i].as_str();
        if i != 0 { out.push_str(" / "); }
        if key.len() <= 1048576 {
            out = push_key(out, key, mac);
        }
        i = i + 1;
    }
    return out;
}
