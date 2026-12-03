// LMAP-U hand Rust (written first): tunnel arguments and names of Lair 657ef63e src/remote/cloudflare-route.ts.
// The regexes are byte loops. ASCII rules where the TS uses Unicode ones (KD-1 trim / \s, KD-2 toLowerCase), and
// version parts are exact i64 where the TS rounds past 2^53 (KD-3); README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- byte classes
pub fn is_digit(b: i64) -> bool {
    b >= 48 && b <= 57
}

// [a-z0-9]
pub fn is_low_alnum(b: i64) -> bool {
    (b >= 48 && b <= 57) || (b >= 97 && b <= 122)
}

// ASCII `\s` / trim set (KD-1)
pub fn is_space(b: i64) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// ASCII toLowerCase of one byte (KD-2)
pub fn lower(b: i64) -> i64 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

fn at(s: &str, k: i64) -> i64 {
    s.as_bytes()[k as usize] as i64
}

fn len(s: &str) -> i64 {
    s.len() as i64
}

fn word(s: &str) -> String {
    String::from(s)
}

// ---------------------------------------------------------------- parseCloudflaredVersion (l44)
// /version/i at p
fn version_word_at(t: &str, p: i64) -> bool {
    if p + 7 > len(t) {
        return false;
    }
    lower(at(t, p)) == 118 && lower(at(t, p + 1)) == 101 && lower(at(t, p + 2)) == 114 && lower(at(t, p + 3)) == 115
        && lower(at(t, p + 4)) == 105 && lower(at(t, p + 5)) == 111 && lower(at(t, p + 6)) == 110
}

// \d+ from i: the end, or -1 when no digit
fn digits_end(t: &str, i: i64) -> i64 {
    let mut k = i;
    while k < len(t) && is_digit(at(t, k)) {
        k += 1;
    }
    if k == i {
        return -1;
    }
    k
}

// `\d+\.\d+\.\d+` from i: the end, or -1
fn triple_end(t: &str, i: i64) -> i64 {
    let mut k = i;
    let mut part = 0;
    while part < 3 {
        let e = digits_end(t, k);
        if e < 0 {
            return -1;
        }
        k = e;
        part += 1;
        if part < 3 {
            if k >= len(t) || at(t, k) != 46 {
                return -1;
            }
            k += 1;
        }
    }
    k
}

pub fn parse_cloudflared_version(output: &str) -> Option<String> {
    let mut p = 0;
    while p + 7 <= len(output) {
        if version_word_at(output, p) {
            let mut i = p + 7;
            while i < len(output) && is_space(at(output, i)) {
                i += 1;
            }
            if i > p + 7 {
                let e = triple_end(output, i);
                if e >= 0 {
                    return Some(String::from(&output[i as usize..e as usize]));
                }
            }
        }
        p += 1;
    }
    None
}

// ---------------------------------------------------------------- versionParts / versionAtLeast (l49, l55)
pub struct VersionParts {
    major: i64,
    minor: i64,
    patch: i64,
}

// /^(\d+)\.(\d+)\.(\d+)$/ on version.trim(): the three parts, None when the shape is wrong. The caller keeps
// len(version) <= 20, so a part has at most 16 digits; the 10^17 guard never fires and only bounds the i64 (KD-3).
fn version_parts(version: &str) -> Option<VersionParts> {
    let mut lo = 0;
    let mut hi = len(version);
    while lo < hi && is_space(at(version, lo)) {
        lo += 1;
    }
    while hi > lo && is_space(at(version, hi - 1)) {
        hi -= 1;
    }
    let mut k = lo;
    let mut part = 0;
    let mut major: i64 = 0;
    let mut minor: i64 = 0;
    let mut patch: i64 = 0;
    while part < 3 {
        let start = k;
        let mut v: i64 = 0;
        while k < hi && is_digit(at(version, k)) {
            if v > 99999999999999999 {
                return None;
            }
            v = v * 10 + (at(version, k) - 48);
            k += 1;
        }
        if k == start {
            return None;
        }
        if part == 0 {
            major = v;
        } else if part == 1 {
            minor = v;
        } else {
            patch = v;
        }
        part += 1;
        if part < 3 {
            if k >= hi || at(version, k) != 46 {
                return None;
            }
            k += 1;
        }
    }
    if k != hi {
        return None;
    }
    Some(VersionParts { major, minor, patch })
}

pub fn version_at_least(a: &str, b: &str) -> bool {
    match version_parts(a) {
        Some(left) => match version_parts(b) {
            Some(right) => {
                if left.major != right.major {
                    return left.major > right.major;
                }
                if left.minor != right.minor {
                    return left.minor > right.minor;
                }
                if left.patch != right.patch {
                    return left.patch > right.patch;
                }
                true
            }
            None => false,
        },
        None => false,
    }
}

// ---------------------------------------------------------------- parseLoginUrl (l117)
// https://dash.cloudflare.com/argotunnel at p
fn login_prefix_at(t: &str, p: i64) -> bool {
    p + 38 <= len(t) && &t.as_bytes()[p as usize..p as usize + 38] == b"https://dash.cloudflare.com/argotunnel"
}

// [^\s"'<>]
fn url_byte(b: i64) -> bool {
    !is_space(b) && b != 34 && b != 39 && b != 60 && b != 62
}

pub fn parse_login_url(text: &str) -> Option<String> {
    let mut p = 0;
    while p + 38 <= len(text) {
        if login_prefix_at(text, p) {
            let mut e = p + 38;
            while e < len(text) && url_byte(at(text, e)) {
                e += 1;
            }
            return Some(String::from(&text[p as usize..e as usize]));
        }
        p += 1;
    }
    None
}

// ---------------------------------------------------------------- names (l259..l290)
// LABEL /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/ on s[lo..hi]
fn label_in(s: &str, lo: i64, hi: i64) -> bool {
    if hi - lo < 1 || hi - lo > 63 {
        return false;
    }
    if !is_low_alnum(at(s, lo)) || !is_low_alnum(at(s, hi - 1)) {
        return false;
    }
    let mut k = lo + 1;
    while k < hi - 1 {
        if !is_low_alnum(at(s, k)) && at(s, k) != 45 {
            return false;
        }
        k += 1;
    }
    true
}

pub fn is_subdomain_label(name: &str) -> bool {
    label_in(name, 0, len(name))
}

pub fn is_domain_name(value: &str) -> bool {
    let n = len(value);
    if n < 3 || n > 253 {
        return false;
    }
    let mut labels = 1;
    let mut lo = 0;
    let mut k = 0;
    while k < n {
        if at(value, k) == 46 {
            if !label_in(value, lo, k) {
                return false;
            }
            labels += 1;
            lo = k + 1;
        }
        k += 1;
    }
    labels >= 2 && label_in(value, lo, n)
}

// computerName.toLowerCase().replace(/\.local$/, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '')
//   .slice(0, room).replace(/-+$/g, '') || 'pc', appended to s. A run of other bytes is one pending dash, written
// only between two kept letters and only when the letter after it still fits in room (the slice would cut it and the
// last replace drop it).
fn push_cleaned(mut s: String, name: &str, room: i64) -> String {
    let mut end = len(name);
    if end >= 6 && at(name, end - 6) == 46 && lower(at(name, end - 5)) == 108 && lower(at(name, end - 4)) == 111
        && lower(at(name, end - 3)) == 99 && lower(at(name, end - 2)) == 97 && lower(at(name, end - 1)) == 108 {
        end -= 6;
    }
    let mut kept: i64 = 0;
    let mut dash = false;
    let mut k = 0;
    while k < end && kept < room {
        let c = lower(at(name, k));
        if is_low_alnum(c) {
            if dash && kept > 0 {
                if kept + 1 >= room {
                    break;
                }
                s.push('-');
                kept += 1;
            }
            dash = false;
            s.push(c as u8 as char);
            kept += 1;
        } else {
            dash = true;
        }
        k += 1;
    }
    if kept == 0 {
        s.push_str("pc");
    }
    s
}

// hostId.toLowerCase().replace(/[^a-z0-9]/g, '').slice(0, 4).length
fn suffix_count(host_id: &str) -> i64 {
    let mut count = 0;
    let mut k = 0;
    while k < len(host_id) && count < 4 {
        if is_low_alnum(lower(at(host_id, k))) {
            count += 1;
        }
        k += 1;
    }
    count
}

// `-${suffix}`: the first `count` [a-z0-9] of the lower-cased hostId
fn push_suffix(mut s: String, host_id: &str, count: i64) -> String {
    s.push('-');
    let mut pushed = 0;
    let mut k = 0;
    while k < len(host_id) && pushed < count {
        let c = lower(at(host_id, k));
        if is_low_alnum(c) {
            s.push(c as u8 as char);
            pushed += 1;
        }
        k += 1;
    }
    s
}

pub fn default_subdomain(computer_name: &str, host_id: &str) -> String {
    let count = suffix_count(host_id);
    let mut tail = 0;
    if count > 0 {
        tail = 1 + count;
    }
    let room = 63 - 5 - tail;
    let mut s = String::with_capacity(63);
    s.push_str("lair-");
    s = push_cleaned(s, computer_name, room);
    if count > 0 {
        s = push_suffix(s, host_id, count);
    }
    s
}

// `${tunnelId.toLowerCase()}.cfargotunnel.com`: runs without A-Z copied, each A-Z pushed lower-cased (KD-2)
pub fn tunnel_cname_target(tunnel_id: &str) -> String {
    let n = len(tunnel_id);
    let mut s = String::with_capacity(tunnel_id.len() + 17);
    let mut lo = 0;
    let mut k = 0;
    while k < n {
        let c = at(tunnel_id, k);
        if c >= 65 && c <= 90 {
            s.push_str(&tunnel_id[lo as usize..k as usize]);
            s.push((c + 32) as u8 as char);
            lo = k + 1;
        }
        k += 1;
    }
    s.push_str(&tunnel_id[lo as usize..n as usize]);
    s.push_str(".cfargotunnel.com");
    s
}

pub fn fqdn_of(subdomain: &str, zone: &str) -> String {
    let mut s = String::with_capacity(subdomain.len() + 1 + zone.len());
    s.push_str(subdomain);
    s.push_str(".");
    s.push_str(zone);
    s
}

// ---------------------------------------------------------------- arguments (l71..l93)
// Bare Vec<String> results (LG-27 entries on rs/rust; rs/llvm waits).
pub fn login_args() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(word("tunnel"));
    v.push(word("login"));
    v
}

pub fn create_args(cert_path: &str, credentials_file: &str, name: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(word("tunnel"));
    v.push(word("--origincert"));
    v.push(word(cert_path));
    v.push(word("create"));
    v.push(word("--credentials-file"));
    v.push(word(credentials_file));
    v.push(word("-o"));
    v.push(word("json"));
    v.push(word(name));
    v
}

pub fn route_dns_args(cert_path: &str, tunnel_id: &str, fqdn: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(word("tunnel"));
    v.push(word("--origincert"));
    v.push(word(cert_path));
    v.push(word("route"));
    v.push(word("dns"));
    v.push(word(tunnel_id));
    v.push(word(fqdn));
    v
}

pub fn delete_args(cert_path: &str, tunnel_id: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(word("tunnel"));
    v.push(word("--origincert"));
    v.push(word(cert_path));
    v.push(word("delete"));
    v.push(word(tunnel_id));
    v
}

// `127.0.0.1:${metricsPort}`
fn metrics_address(metrics_port: i64) -> String {
    let mut s = String::with_capacity(32);
    s.push_str("127.0.0.1:");
    s.push_str(&metrics_port.to_string());
    s
}

pub fn run_args(metrics_port: i64, config_path: &str, tunnel_id: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(word("tunnel"));
    v.push(word("--no-autoupdate"));
    v.push(word("--loglevel"));
    v.push(word("info"));
    v.push(word("--metrics"));
    v.push(metrics_address(metrics_port));
    v.push(word("--config"));
    v.push(word(config_path));
    v.push(word("run"));
    v.push(word(tunnel_id));
    v
}

pub fn run_token_args(metrics_port: i64) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(word("tunnel"));
    v.push(word("--no-autoupdate"));
    v.push(word("--loglevel"));
    v.push(word("info"));
    v.push(word("--metrics"));
    v.push(metrics_address(metrics_port));
    v.push(word("run"));
    v
}
