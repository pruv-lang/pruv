// LMAP-U hand Rust (written first): tunnel arguments and names of Lair dc75b4738 src/remote/cloudflare-route.ts.
// The regexes are byte loops. ASCII rules where the TS uses Unicode ones (KD-1 trim / \s, KD-2 toLowerCase), and
// version parts are exact u64 where the TS rounds past 2^53 (KD-3); README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- byte classes
pub fn is_digit(b: u8) -> bool {
    b >= 48 && b <= 57
}

// [a-z0-9]
pub fn is_low_alnum(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 97 && b <= 122)
}

// ASCII `\s` / trim set (KD-1)
pub fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// ASCII toLowerCase of one byte (KD-2)
pub fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

// ---------------------------------------------------------------- parseCloudflaredVersion (l44)
// /version/i at p
fn version_word_at(t: &str, p: usize) -> bool {
    let s = t.as_bytes();
    if p + 7 > s.len() {
        return false;
    }
    lower(s[p]) == 118 && lower(s[p + 1]) == 101 && lower(s[p + 2]) == 114 && lower(s[p + 3]) == 115
        && lower(s[p + 4]) == 105 && lower(s[p + 5]) == 111 && lower(s[p + 6]) == 110
}

// \d+ from i: the end, None when no digit
fn digits_end(t: &str, i: usize) -> Option<usize> {
    let s = t.as_bytes();
    let mut k = i;
    while k < s.len() && is_digit(s[k]) {
        k += 1;
    }
    if k == i {
        return None;
    }
    Some(k)
}

// `\d+\.\d+\.\d+` from i: the end
fn triple_end(t: &str, i: usize) -> Option<usize> {
    let s = t.as_bytes();
    let mut k = i;
    let mut part: usize = 0;
    while part < 3 {
        match digits_end(t, k) {
            Some(e) => k = e,
            None => return None,
        }
        part += 1;
        if part < 3 {
            if k >= s.len() || s[k] != 46 {
                return None;
            }
            k += 1;
        }
    }
    Some(k)
}

pub fn parse_cloudflared_version(output: &str) -> Option<String> {
    let s = output.as_bytes();
    let n = s.len();
    let mut p: usize = 0;
    while p + 7 <= n {
        if version_word_at(output, p) {
            let mut i = p + 7;
            while i < n && is_space(s[i]) {
                i += 1;
            }
            if i > p + 7 {
                if let Some(e) = triple_end(output, i) {
                    return Some(String::from(&output[i..e]));
                }
            }
        }
        p += 1;
    }
    None
}

// ---------------------------------------------------------------- versionParts / versionAtLeast (l49, l55)
struct VersionParts {
    major: u64,
    minor: u64,
    patch: u64,
}

// /^(\d+)\.(\d+)\.(\d+)$/ on version.trim(): the three parts, None when the shape is wrong. The caller keeps
// len(version) <= 20, so a part has at most 16 digits; the 10^17 guard never fires and only bounds the u64 (KD-3).
fn version_parts(version: &str) -> Option<VersionParts> {
    let s = version.as_bytes();
    let mut lo: usize = 0;
    let mut hi = s.len();
    while lo < hi && is_space(s[lo]) {
        lo += 1;
    }
    while hi > lo && is_space(s[hi - 1]) {
        hi -= 1;
    }
    let mut k = lo;
    let mut part: usize = 0;
    let mut major: u64 = 0;
    let mut minor: u64 = 0;
    let mut patch: u64 = 0;
    while part < 3 {
        let start = k;
        let mut v: u64 = 0;
        while k < hi && is_digit(s[k]) {
            if v > 99999999999999999 {
                return None;
            }
            v = v * 10 + u64::from(s[k] - 48);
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
            if k >= hi || s[k] != 46 {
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
fn login_prefix_at(t: &str, p: usize) -> bool {
    let s = t.as_bytes();
    p + 38 <= s.len() && &s[p..p + 38] == b"https://dash.cloudflare.com/argotunnel"
}

// [^\s"'<>]
fn url_byte(b: u8) -> bool {
    !is_space(b) && b != 34 && b != 39 && b != 60 && b != 62
}

pub fn parse_login_url(text: &str) -> Option<String> {
    let s = text.as_bytes();
    let n = s.len();
    let mut p: usize = 0;
    while p + 38 <= n {
        if login_prefix_at(text, p) {
            let mut e = p + 38;
            while e < n && url_byte(s[e]) {
                e += 1;
            }
            return Some(String::from(&text[p..e]));
        }
        p += 1;
    }
    None
}

// ---------------------------------------------------------------- names (l259..l290)
// LABEL /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/ on s[lo..hi]
fn label_in(s: &str, lo: usize, hi: usize) -> bool {
    let b = s.as_bytes();
    if hi - lo < 1 || hi - lo > 63 {
        return false;
    }
    if !is_low_alnum(b[lo]) || !is_low_alnum(b[hi - 1]) {
        return false;
    }
    let mut k = lo + 1;
    while k < hi - 1 {
        if !is_low_alnum(b[k]) && b[k] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

pub fn is_subdomain_label(name: &str) -> bool {
    label_in(name, 0, name.len())
}

pub fn is_domain_name(value: &str) -> bool {
    let s = value.as_bytes();
    let n = s.len();
    if n < 3 || n > 253 {
        return false;
    }
    let mut labels: usize = 1;
    let mut lo: usize = 0;
    let mut k: usize = 0;
    while k < n {
        if s[k] == 46 {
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
fn push_cleaned(mut s: String, name: &str, room: usize) -> String {
    let b = name.as_bytes();
    let mut end = b.len();
    if end >= 6 && b[end - 6] == 46 && lower(b[end - 5]) == 108 && lower(b[end - 4]) == 111
        && lower(b[end - 3]) == 99 && lower(b[end - 2]) == 97 && lower(b[end - 1]) == 108 {
        end -= 6;
    }
    let mut kept: usize = 0;
    let mut dash = false;
    let mut k: usize = 0;
    while k < end && kept < room {
        let c = lower(b[k]);
        if is_low_alnum(c) {
            if dash && kept > 0 {
                if kept + 1 >= room {
                    break;
                }
                s.push('-');
                kept += 1;
            }
            dash = false;
            s.push(char::from(c));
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
fn suffix_count(host_id: &str) -> usize {
    let b = host_id.as_bytes();
    let mut count: usize = 0;
    let mut k: usize = 0;
    while k < b.len() && count < 4 {
        if is_low_alnum(lower(b[k])) {
            count += 1;
        }
        k += 1;
    }
    count
}

// `-${suffix}`: the first `count` [a-z0-9] of the lower-cased hostId
fn push_suffix(mut s: String, host_id: &str, count: usize) -> String {
    let b = host_id.as_bytes();
    s.push('-');
    let mut pushed: usize = 0;
    let mut k: usize = 0;
    while k < b.len() && pushed < count {
        let c = lower(b[k]);
        if is_low_alnum(c) {
            s.push(char::from(c));
            pushed += 1;
        }
        k += 1;
    }
    s
}

pub fn default_subdomain(computer_name: &str, host_id: &str) -> String {
    let count = suffix_count(host_id);
    let mut tail: usize = 0;
    if count > 0 {
        tail = 1 + count;
    }
    let room = 58 - tail; // 63 - "lair-" - tail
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
    let b = tunnel_id.as_bytes();
    let n = b.len();
    let mut s = String::with_capacity(n + 17);
    let mut lo: usize = 0;
    let mut k: usize = 0;
    while k < n {
        let c = b[k];
        if c >= 65 && c <= 90 {
            s.push_str(&tunnel_id[lo..k]);
            s.push(char::from(c + 32));
            lo = k + 1;
        }
        k += 1;
    }
    s.push_str(&tunnel_id[lo..n]);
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
pub fn login_args() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("tunnel"));
    v.push(String::from("login"));
    v
}

pub fn create_args(cert_path: &str, credentials_file: &str, name: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("tunnel"));
    v.push(String::from("--origincert"));
    v.push(String::from(cert_path));
    v.push(String::from("create"));
    v.push(String::from("--credentials-file"));
    v.push(String::from(credentials_file));
    v.push(String::from("-o"));
    v.push(String::from("json"));
    v.push(String::from(name));
    v
}

pub fn route_dns_args(cert_path: &str, tunnel_id: &str, fqdn: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("tunnel"));
    v.push(String::from("--origincert"));
    v.push(String::from(cert_path));
    v.push(String::from("route"));
    v.push(String::from("dns"));
    v.push(String::from(tunnel_id));
    v.push(String::from(fqdn));
    v
}

pub fn delete_args(cert_path: &str, tunnel_id: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("tunnel"));
    v.push(String::from("--origincert"));
    v.push(String::from(cert_path));
    v.push(String::from("delete"));
    v.push(String::from(tunnel_id));
    v
}

// `127.0.0.1:${metricsPort}`
fn metrics_address(metrics_port: i64) -> String {
    let mut s = String::with_capacity(32);
    s.push_str("127.0.0.1:");
    s.push_str(&metrics_port.to_string());
    s
}

pub struct RunOptions {
    pub metrics_port: i64,
    pub config_path: String,
    pub tunnel_id: String,
}

pub fn run_args(options: &RunOptions) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("tunnel"));
    v.push(String::from("--no-autoupdate"));
    v.push(String::from("--loglevel"));
    v.push(String::from("info"));
    v.push(String::from("--metrics"));
    v.push(metrics_address(options.metrics_port));
    v.push(String::from("--config"));
    v.push(String::from(options.config_path.as_str()));
    v.push(String::from("run"));
    v.push(String::from(options.tunnel_id.as_str()));
    v
}

#[derive(Clone, Copy)]
pub struct RunTokenOptions {
    pub metrics_port: i64,
}

pub fn run_token_args(options: RunTokenOptions) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("tunnel"));
    v.push(String::from("--no-autoupdate"));
    v.push(String::from("--loglevel"));
    v.push(String::from("info"));
    v.push(String::from("--metrics"));
    v.push(metrics_address(options.metrics_port));
    v.push(String::from("run"));
    v
}
