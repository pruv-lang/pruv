// Browser path catalog from Lair catalog.ts at 8bd72631.
#![allow(dead_code)]

// Join callees copied unchanged from bench/l3/enginepath/hand/enginepath.rs.
pub fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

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

fn is_letter(b: u8) -> bool {
    (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z')
}

fn up(b: u8) -> u8 {
    if b >= b'a' && b <= b'z' { b - 32 } else { b }
}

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

fn win_tail(rest: &str, abs: bool) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    win_spans(rest.as_bytes(), !abs, &mut lo, &mut hi);
    win_push_spans(String::new(), rest, &lo, &hi)
}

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

fn bs_end(p: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < p.len() && p[j] != b'\\' {
        j += 1;
    }
    j
}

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

fn add_part(mut s: String, win32: bool, part: &str) -> String {
    if !part.is_empty() {
        if !s.is_empty() {
            s.push(if win32 { '\\' } else { '/' });
        }
        s.push_str(part);
    }
    s
}

fn join_end(win32: bool, s: String, first: &str) -> String {
    let out = if win32 { win_join(&s, first.len() == 1 && is_sep(true, first.as_bytes()[0])) } else { normalize(&s) };
    if out.is_empty() {
        return String::from(".");
    }
    out
}

fn mac_dir(i: i64) -> &'static str {
    if i == 0 {
        return "Google/Chrome";
    }
    if i == 1 {
        return "Microsoft Edge";
    }
    if i == 2 {
        return "BraveSoftware/Brave-Browser";
    }
    if i == 3 {
        return "Vivaldi";
    }
    if i == 4 {
        return "com.operasoftware.Opera";
    }
    if i == 5 {
        return "Chromium";
    }
    if i == 6 {
        return "Arc/User Data";
    }
    if i == 7 {
        return "Naver/Whale";
    }
    return "";
}

fn win_dir(i: i64) -> &'static str {
    if i == 0 {
        return "Google\\Chrome\\User Data";
    }
    if i == 1 {
        return "Microsoft\\Edge\\User Data";
    }
    if i == 2 {
        return "BraveSoftware\\Brave-Browser\\User Data";
    }
    if i == 3 {
        return "Vivaldi\\User Data";
    }
    if i == 4 {
        return "Chromium\\User Data";
    }
    if i == 5 {
        return "Naver\\Naver Whale\\User Data";
    }
    if i == 6 {
        return "Packages\\TheBrowserCompany.Arc_ttt1ap7aakyb4\\LocalCache\\Local\\Arc\\User Data";
    }
    if i == 7 {
        return "Opera Software\\Opera Stable";
    }
    if i == 8 {
        return "Opera Software\\Opera GX Stable";
    }
    return "";
}

fn win_base_local(i: i64) -> bool {
    if 0 <= i && i < 7 {
        return true;
    }
    return false;
}

fn linux_dir(i: i64) -> &'static str {
    if i == 0 {
        return "google-chrome";
    }
    if i == 1 {
        return ".var/app/com.google.Chrome/config/google-chrome";
    }
    if i == 2 {
        return "microsoft-edge";
    }
    if i == 3 {
        return ".var/app/com.microsoft.Edge/config/microsoft-edge";
    }
    if i == 4 {
        return "BraveSoftware/Brave-Browser";
    }
    if i == 5 {
        return "snap/brave/current/.config/BraveSoftware/Brave-Browser";
    }
    if i == 6 {
        return ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser";
    }
    if i == 7 {
        return "vivaldi";
    }
    if i == 8 {
        return ".var/app/com.vivaldi.Vivaldi/config/vivaldi";
    }
    if i == 9 {
        return "opera";
    }
    if i == 10 {
        return "snap/opera/current/.config/opera";
    }
    if i == 11 {
        return "chromium";
    }
    if i == 12 {
        return "snap/chromium/common/chromium";
    }
    if i == 13 {
        return ".var/app/org.chromium.Chromium/config/chromium";
    }
    if i == 14 {
        return "naver-whale";
    }
    return "";
}

fn linux_base_config(i: i64) -> bool {
    if i == 0 {
        return true;
    }
    if i == 1 {
        return false;
    }
    if i == 2 {
        return true;
    }
    if i == 3 {
        return false;
    }
    if i == 4 {
        return true;
    }
    if i == 5 {
        return false;
    }
    if i == 6 {
        return false;
    }
    if i == 7 {
        return true;
    }
    if i == 8 {
        return false;
    }
    if i == 9 {
        return true;
    }
    if i == 10 {
        return false;
    }
    if i == 11 {
        return true;
    }
    if i == 12 {
        return false;
    }
    if i == 13 {
        return false;
    }
    if i == 14 {
        return true;
    }
    return false;
}

pub fn linux_brand(i: i64) -> i64 {
    if i == 0 {
        return 0;
    }
    if i == 1 {
        return 0;
    }
    if i == 2 {
        return 1;
    }
    if i == 3 {
        return 1;
    }
    if i == 4 {
        return 2;
    }
    if i == 5 {
        return 2;
    }
    if i == 6 {
        return 2;
    }
    if i == 7 {
        return 3;
    }
    if i == 8 {
        return 3;
    }
    if i == 9 {
        return 4;
    }
    if i == 10 {
        return 4;
    }
    if i == 11 {
        return 5;
    }
    if i == 12 {
        return 5;
    }
    if i == 13 {
        return 5;
    }
    if i == 14 {
        return 6;
    }
    return -1;
}

pub fn mac_has_account(i: i64) -> bool {
    if 0 <= i && i < 7 {
        return true;
    }
    return false;
}

pub fn secret_app_count(brand: i64) -> i64 {
    if brand == 0 {
        return 2;
    }
    if brand == 1 {
        return 4;
    }
    if brand == 2 {
        return 3;
    }
    if brand == 3 {
        return 3;
    }
    if brand == 4 {
        return 3;
    }
    if brand == 5 {
        return 2;
    }
    if brand == 6 {
        return 3;
    }
    return 0;
}

pub fn secret_app(brand: i64, k: i64) -> i64 {
    if brand == 0 && k == 0 {
        return 0;
    }
    if brand == 0 && k == 1 {
        return 6;
    }
    if brand == 1 && k == 0 {
        return 1;
    }
    if brand == 1 && k == 1 {
        return 2;
    }
    if brand == 1 && k == 2 {
        return 6;
    }
    if brand == 1 && k == 3 {
        return 0;
    }
    if brand == 2 && k == 0 {
        return 3;
    }
    if brand == 2 && k == 1 {
        return 6;
    }
    if brand == 2 && k == 2 {
        return 0;
    }
    if brand == 3 && k == 0 {
        return 4;
    }
    if brand == 3 && k == 1 {
        return 6;
    }
    if brand == 3 && k == 2 {
        return 0;
    }
    if brand == 4 && k == 0 {
        return 5;
    }
    if brand == 4 && k == 1 {
        return 6;
    }
    if brand == 4 && k == 2 {
        return 0;
    }
    if brand == 5 && k == 0 {
        return 6;
    }
    if brand == 5 && k == 1 {
        return 0;
    }
    if brand == 6 && k == 0 {
        return 7;
    }
    if brand == 6 && k == 1 {
        return 6;
    }
    if brand == 6 && k == 2 {
        return 0;
    }
    return -1;
}

pub fn candidate_count(platform: i64) -> i64 {
    if platform == 0 {
        return 8;
    }
    if platform == 1 {
        return 15;
    }
    if platform == 2 {
        return 9;
    }
    return 0;
}

pub fn firefox_count(platform: i64) -> i64 {
    if platform == 0 {
        return 1;
    }
    if platform == 1 {
        return 5;
    }
    if platform == 2 {
        return 1;
    }
    return 0;
}

fn non_empty(value: &str) -> bool {
    return value.len() > 0;
}

fn linux_config_home(home: &str, xdg: &str) -> String {
    if non_empty(xdg) {
        return xdg.to_owned();
    }
    let mut s = add_part(String::new(), false, home);
    s = add_part(s, false, ".config");
    return join_end(false, s, home);
}

fn win_local(home: &str, local: &str) -> String {
    if non_empty(local) {
        return local.to_owned();
    }
    let mut s = add_part(String::new(), true, home);
    s = add_part(s, true, "AppData");
    s = add_part(s, true, "Local");
    return join_end(true, s, home);
}

fn win_roaming(home: &str, roaming: &str) -> String {
    if non_empty(roaming) {
        return roaming.to_owned();
    }
    let mut s = add_part(String::new(), true, home);
    s = add_part(s, true, "AppData");
    s = add_part(s, true, "Roaming");
    return join_end(true, s, home);
}

fn catalog_join(windows: bool, first: &str, dir: &str) -> String {
    let mut parts = add_part(String::new(), windows, first);
    parts = add_part(parts, windows, dir);
    return join_end(windows, parts, first);
}

pub fn chromium_roots(platform: i64, home: &str, local: &str, roaming: &str, xdg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let count = candidate_count(platform);
    if platform == 0 {
        let mut base_parts = add_part(String::new(), false, home);
        base_parts = add_part(base_parts, false, "Library");
        base_parts = add_part(base_parts, false, "Application Support");
        let base = join_end(false, base_parts, home);
        let mut i = 0i64;
        while i < count {
            let root = catalog_join(false, base.as_str(), mac_dir(i));
            out.push(root);
            i = i + 1;
        }
        return out;
    }
    if platform == 2 {
        let local_base = win_local(home, local);
        let roaming_base = win_roaming(home, roaming);
        let mut i = 0i64;
        while i < count {
            let mut root = String::new();
            if win_base_local(i) {
                root = catalog_join(true, local_base.as_str(), win_dir(i));
            } else {
                root = catalog_join(true, roaming_base.as_str(), win_dir(i));
            }
            out.push(root);
            i = i + 1;
        }
        return out;
    }
    if platform == 1 {
        let config = linux_config_home(home, xdg);
        let mut i = 0i64;
        while i < count {
            let mut root = String::new();
            if linux_base_config(i) {
                root = catalog_join(false, config.as_str(), linux_dir(i));
            } else {
                root = catalog_join(false, home, linux_dir(i));
            }
            out.push(root);
            i = i + 1;
        }
        return out;
    }
    return out;
}

pub fn firefox_roots(platform: i64, home: &str, roaming: &str, xdg: &str) -> Vec<String> {
    let mut out = Vec::new();
    if platform == 0 {
        let mut s0 = add_part(String::new(), false, home);
        s0 = add_part(s0, false, "Library");
        s0 = add_part(s0, false, "Application Support");
        s0 = add_part(s0, false, "Firefox");
        let s0_root = join_end(false, s0, home);
        out.push(s0_root);
        return out;
    }
    if platform == 2 {
        let base = win_roaming(home, roaming);
        let first = base.as_str();
        let mut s0 = add_part(String::new(), true, first);
        s0 = add_part(s0, true, "Mozilla");
        s0 = add_part(s0, true, "Firefox");
        let s0_root = join_end(true, s0, first);
        out.push(s0_root);
        return out;
    }
    if platform == 1 {
        let config = linux_config_home(home, xdg);
        let first = config.as_str();
        let mut s0 = add_part(String::new(), false, first);
        s0 = add_part(s0, false, "mozilla");
        s0 = add_part(s0, false, "firefox");
        let s0_root = join_end(false, s0, first);
        out.push(s0_root);
        let mut s1 = add_part(String::new(), false, home);
        s1 = add_part(s1, false, ".mozilla");
        s1 = add_part(s1, false, "firefox");
        let s1_root = join_end(false, s1, home);
        out.push(s1_root);
        let mut s2 = add_part(String::new(), false, home);
        s2 = add_part(s2, false, "snap");
        s2 = add_part(s2, false, "firefox");
        s2 = add_part(s2, false, "common");
        s2 = add_part(s2, false, ".mozilla");
        s2 = add_part(s2, false, "firefox");
        let s2_root = join_end(false, s2, home);
        out.push(s2_root);
        let mut s3 = add_part(String::new(), false, home);
        s3 = add_part(s3, false, ".var");
        s3 = add_part(s3, false, "app");
        s3 = add_part(s3, false, "org.mozilla.firefox");
        s3 = add_part(s3, false, ".mozilla");
        s3 = add_part(s3, false, "firefox");
        let s3_root = join_end(false, s3, home);
        out.push(s3_root);
        let mut s4 = add_part(String::new(), false, home);
        s4 = add_part(s4, false, ".var");
        s4 = add_part(s4, false, "app");
        s4 = add_part(s4, false, "org.mozilla.firefox");
        s4 = add_part(s4, false, "config");
        s4 = add_part(s4, false, "mozilla");
        s4 = add_part(s4, false, "firefox");
        let s4_root = join_end(false, s4, home);
        out.push(s4_root);
        return out;
    }
    return out;
}
