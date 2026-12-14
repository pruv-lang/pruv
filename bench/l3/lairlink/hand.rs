// Lair 83dad069e. JS whitespace helpers adapted from unifieddiff.
use std::collections::HashMap;
#[derive(Debug, Clone, Copy)]
pub enum Reason {
    TooLong,
    BadUrl,
    BadScheme,
    UserInfo,
    Port,
    BadHost,
    DuplicateParam,
    BadPath,
    BadSession,
    BadEngine,
    BadConfig,
}
pub struct Clip {
    pub text: String,
    pub high: i64,
}
// Keep isolated UTF-16 escapes in JSON strings losslessly. Offsets
// identify only the U+FFFD scalars that stand for an unpaired unit.
#[derive(Clone, Copy)]
pub struct Unit {
    pub offset: usize,
    pub code: i64,
}
pub struct McpText {
    pub text: String,
    pub units: Vec<Unit>,
}
pub enum Link {
    Reject(Reason),
    Session(String, String),
    New(Clip, String, String, String),
    Http(String, McpText, Vec<String>, bool, String),
    Stdio(String, McpText, Vec<McpText>, Vec<String>, bool, String),
}
fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    s.get(lo..hi).unwrap_or("")
}
fn trim(s: &str) -> &str {
    let lo: usize = trim_start(s, 0, s.len());
    return part(s, lo, trim_end(s, lo, s.len()));
}
fn control(c: i64) -> bool {
    return c < 32 || (c >= 127 && c <= 159);
}
pub fn strip_unsafe_text(s: &str) -> String {
    let mut out: String = String::with_capacity(s.len());
    for ch in s.chars() {
        let c: i64 = ch as i64;
        if (control(c) && c != 9 && c != 10 && c != 13)
            || c == 1564
            || c == 8206
            || c == 8207
            || (c >= 8234 && c <= 8238)
            || (c >= 8294 && c <= 8297)
        {
            continue;
        }
        out.push(ch);
    }
    return out;
}
// If a folder ends halfway through a pair, retain the original high unit
// alongside its URLSearchParams scalar replacement.

fn clip(s: &str, limit: usize, folder: bool) -> Clip {
    let mut out: String = String::with_capacity(s.len().min(limit * 3));
    let mut units: usize = 0;
    for ch in s.chars() {
        if units == limit {
            break;
        }
        let c: i64 = ch as i64;
        if c > 65535 {
            units += 1;
            if units == limit {
                if folder {
                    out.push('�');
                    return Clip {
                        text: out,
                        high: 55296 + (c - 65536) / 1024,
                    };
                }
                break;
            }
        }
        units += 1;
        out.push(ch);
    }
    return Clip { text: out, high: 0 };
}
pub fn prompt_text(s: &str) -> String {
    let safe: String = strip_unsafe_text(s);
    let p: Clip = clip(&safe, 20000, false);
    if trim(&p.text).is_empty() {
        return String::new();
    }
    return p.text;
}
fn alpha(b: u8) -> bool {
    return (b >= 65 && b <= 90) || (b >= 97 && b <= 122);
}
fn digit(b: u8) -> bool {
    return b >= 48 && b <= 57;
}
fn hex_digit(c: u8) -> i64 {
    if digit(c) {
        return c as i64 - 48;
    }
    if c >= 65 && c <= 70 {
        return c as i64 - 55;
    }
    if c >= 97 && c <= 102 {
        return c as i64 - 87;
    }
    return -1;
}
fn decode(s: &str, form: bool) -> String {
    let mut bytes: Vec<u8> = Vec::with_capacity(s.len());
    let mut i: usize = 0;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        i += 1;
        if b == 37 && i + 1 < s.len() {
            let a: i64 = hex_digit(s.as_bytes()[i]);
            let d: i64 = hex_digit(s.as_bytes()[i + 1]);
            if a >= 0 && d >= 0 {
                bytes.push((a * 16 + d) as u8);
                i += 2;
                continue;
            }
        }
        if form && b == 43 {
            bytes.push(32);
        } else {
            bytes.push(b);
        }
    }
    return String::from_utf8_lossy(&bytes).into_owned();
}
fn form_value(out: &mut String, s: &str) {
    let hex: &str = "0123456789ABCDEF";
    for i in 0..s.len() {
        let b: u8 = s.as_bytes()[i];
        if alpha(b) || digit(b) || b == 42 || b == 45 || b == 46 || b == 95 {
            out.push(b as char);
        } else if b == 32 {
            out.push('+');
        } else {
            out.push('%');
            out.push(hex.as_bytes()[b as usize / 16] as char);
            out.push(hex.as_bytes()[b as usize % 16] as char);
        }
    }
}
fn session(path: &str) -> Link {
    if !path.starts_with("/") {
        return Link::Reject(Reason::BadPath);
    }
    let mut end: usize = path.len();
    if end > 1 && path.ends_with("/") {
        end -= 1;
    }
    let segment: &str = part(path, 1, end);
    if segment.is_empty() || segment.contains("/") {
        return Link::Reject(Reason::BadPath);
    }
    // Every malformed escape leaves a '%' or U+FFFD, both outside the ID alphabet.
    let id: String = decode(segment, false);
    if id.is_empty() || id.len() > 128 {
        return Link::Reject(Reason::BadSession);
    }
    for i in 0..id.len() {
        let c: u8 = id.as_bytes()[i];
        if !alpha(c) && !digit(c) && c != 46 && c != 95 && c != 45 {
            return Link::Reject(Reason::BadSession);
        }
    }
    let mut norm: String = "lair://session/".to_owned();
    norm.push_str(&id);
    return Link::Session(id, norm);
}
fn param(params: &mut HashMap<String, String>, key: &str) -> String {
    match params.remove(key) {
        Some(v) => {
            return v;
        }
        None => {
            return String::new();
        }
    }
}
fn prefill(params: &mut HashMap<String, String>, engines: &[String]) -> Link {
    let f: Clip = clip(&param(params, "folder"), 4096, true);
    let p: String = prompt_text(&param(params, "prompt"));
    let engine: String = param(params, "engine");
    if !engine.is_empty() {
        let mut found: bool = false;
        for i in 0..engines.len() {
            if engines[i] == engine {
                found = true;
                break;
            }
        }
        if !found {
            return Link::Reject(Reason::BadEngine);
        }
    }
    let mut norm: String = "lair://new".to_owned();
    if !f.text.is_empty() {
        norm.push_str("?folder=");
        form_value(&mut norm, &f.text);
    }
    if !p.is_empty() {
        if norm.len() == 10 {
            norm.push('?');
        } else {
            norm.push('&');
        }
        norm.push_str("prompt=");
        form_value(&mut norm, &p);
    }
    if !engine.is_empty() {
        if norm.len() == 10 {
            norm.push('?');
        } else {
            norm.push('&');
        }
        norm.push_str("engine=");
        form_value(&mut norm, &engine);
    }
    return Link::New(f, p, engine, norm);
}

// URL preprocessing after the caller's optional JS trim.
fn clean_url(s: &str) -> String {
    let mut lo: usize = 0;
    let mut hi: usize = s.len();
    while lo < hi && s.as_bytes()[lo] <= 32 {
        lo += 1;
    }
    while lo < hi && s.as_bytes()[hi - 1] <= 32 {
        hi -= 1;
    }
    let middle: &str = part(s, lo, hi);
    let mut out: String = String::with_capacity(middle.len());
    for c in middle.chars() {
        if c != '\n' && c != '\t' && c != '\r' {
            out.push(c);
        }
    }
    return out;
}
fn scheme_end(s: &str) -> usize {
    if s.is_empty() || !alpha(s.as_bytes()[0]) {
        return 0;
    }
    for i in 1..s.len() {
        let c: u8 = s.as_bytes()[i];
        if c == 58 {
            return i;
        }
        if !alpha(c) && !digit(c) && c != 43 && c != 45 && c != 46 {
            return 0;
        }
    }
    return 0;
}
fn until(s: &str, start: usize, special: bool) -> usize {
    for i in start..s.len() {
        let c: u8 = s.as_bytes()[i];
        if c == 47 || c == 63 || c == 35 || (special && c == 92) {
            return i;
        }
    }
    return s.len();
}
fn port_ok(s: &str) -> bool {
    let mut n: i64 = 0;
    for i in 0..s.len() {
        let c: u8 = s.as_bytes()[i];
        if !digit(c) {
            return false;
        }
        n = n * 10 + c as i64 - 48;
        if n > 65535 {
            return false;
        }
    }
    return true;
}
// IPv4 decimal, octal and 0x pieces. -1 denotes a malformed number.
fn ip_number(s: &str, embedded: bool) -> i64 {
    if s.is_empty() {
        return -1;
    }
    let mut start: usize = 0;
    let mut base: i64 = 10;
    if s.len() >= 2 && s.as_bytes()[0] == 48 {
        if embedded {
            return -1;
        }
        if s.as_bytes()[1] == 120 || s.as_bytes()[1] == 88 {
            start = 2;
            base = 16;
        } else {
            start = 1;
            base = 8;
        }
    }
    let mut n: i64 = 0;
    for i in start..s.len() {
        let d: i64 = hex_digit(s.as_bytes()[i]);
        if d < 0 || d >= base {
            return -1;
        }
        n = n * base + d;
        if n > 4294967295 {
            return -1;
        }
    }
    return n;
}
fn ipv4(s: &str, embedded: bool) -> i64 {
    if s.len() > 65536 {
        return -1;
    }
    let mut n: i64 = 0;
    let mut remaining: i64 = 4294967296;
    let mut start: usize = 0;
    for i in 0..s.len() {
        if s.as_bytes()[i] != 46 {
            continue;
        }
        if remaining <= 256 {
            return -1;
        }
        let d: i64 = ip_number(part(s, start, i), embedded);
        if d < 0 || d > 255 {
            return -1;
        }
        remaining /= 256;
        n += d * remaining;
        start = i + 1;
    }
    let last: i64 = ip_number(part(s, start, s.len()), embedded);
    if last < 0 || last >= remaining || (embedded && remaining != 256) {
        return -1;
    }
    return n + last;
}
#[derive(Clone, Copy, PartialEq)]
enum Host {
    Invalid,
    Local,
    Other,
}
fn ipv6(s: &str) -> Host {
    if s.is_empty() {
        return Host::Invalid;
    }
    let mut count: usize = 0;
    let mut compressed: bool = false;
    let mut local: bool = true;
    let mut i: usize = 0;
    while i < s.len() {
        if s.as_bytes()[i] == 58 {
            if compressed || i + 1 >= s.len() || s.as_bytes()[i + 1] != 58 {
                return Host::Invalid;
            }
            compressed = true;
            i += 2;
            if i == s.len() {
                local = false;
            }
            continue;
        }
        let start: usize = i;
        let mut value: i64 = 0;
        while i < s.len() && s.as_bytes()[i] != 58 {
            if s.as_bytes()[i] == 46 {
                let tail: i64 = ipv4(part(s, start, s.len()), true);
                if tail < 0 {
                    return Host::Invalid;
                }
                value = tail;
                i = s.len();
                count += 1;
                break;
            }
            let d: i64 = hex_digit(s.as_bytes()[i]);
            if d < 0 || i - start >= 4 {
                return Host::Invalid;
            }
            value = value * 16 + d;
            i += 1;
        }
        count += 1;
        if count > 8 {
            return Host::Invalid;
        }
        if i == s.len() {
            local = local && value == 1;
        } else {
            local = local && value == 0;
            if i + 1 >= s.len() {
                return Host::Invalid;
            }
            if s.as_bytes()[i + 1] != 58 {
                i += 1;
            }
        }
    }
    if (compressed && count >= 8) || (!compressed && count != 8) {
        return Host::Invalid;
    }
    if local {
        return Host::Local;
    }
    return Host::Other;
}
// IDNA checks used by special URLs. Validate RFC 3492 deltas without
// materializing Unicode labels: only the scalar and insertion rank matter.
fn invalid_domain_scalar(c: i64) -> bool {
    return (c >= 127 && c <= 160)
        || c == 1564
        || c == 5760
        || (c >= 8192 && c <= 8202)
        || (c >= 8204 && c <= 8207)
        || (c >= 8232 && c <= 8239)
        || (c >= 8294 && c <= 8303)
        || c == 8287
        || c == 12288
        || (c >= 55296 && c <= 63743)
        || (c >= 64976 && c <= 65007)
        || c == 65533
        || c >= 983040
        || c % 65536 >= 65534;
}
fn ace_label(label: &str) -> bool {
    if !label.starts_with("xn--") {
        return true;
    }
    if label.len() <= 4 || label.len() > 65536 {
        return false;
    }
    let payload: &str = part(label, 4, label.len());
    let mut pos: usize = 0;
    let mut count: i64 = 0;
    if let Some(dash) = payload.rfind('-') {
        if dash == 0 {
            return false;
        }
        for j in 0..dash {
            if payload.as_bytes()[j] >= 128 {
                return false;
            }
        }
        pos = dash + 1;
        count = dash as i64;
    }
    if pos == payload.len() {
        return false;
    }
    let mut n: i64 = 128;
    let mut bias: i64 = 72;
    let mut rank: i64 = 0;
    let mut weight: i64 = 1;
    let mut k: i64 = 36;
    let mut delta: i64 = 0;
    let mut first: bool = true;
    for j in pos..payload.len() {
        let c: u8 = payload.as_bytes()[j];
        let mut d: i64 = 0;
        if c >= 97 && c <= 122 {
            d = c as i64 - 97;
        } else if digit(c) {
            d = c as i64 - 22;
        } else {
            return false;
        }
        delta += d * weight;
        if delta > 4294967295 {
            return false;
        }
        let t: i64 = if k <= bias + 1 {
            1
        } else if k >= bias + 26 {
            26
        } else {
            k - bias
        };
        if d >= t {
            weight *= 36 - t;
            if weight > 4294967295 {
                return false;
            }
            k += 36;
            continue;
        }
        count += 1;
        rank += delta;
        n += rank / count;
        if n > 1114111 || invalid_domain_scalar(n) || n == 173 || n == 8203 || n == 65279 {
            return false;
        }
        rank = rank % count + 1;
        if first {
            delta /= 700;
            first = false;
        } else {
            delta /= 2;
        }
        delta += delta / count;
        bias = 0;
        while delta > 455 {
            delta /= 35;
            bias += 36;
        }
        bias += 36 * delta / (delta + 38);
        weight = 1;
        k = 36;
        delta = 0;
    }
    return weight == 1;
}
fn host_kind(s: &str, special: bool) -> Host {
    if s.starts_with("[") && s.ends_with("]") && s.len() >= 2 {
        return ipv6(part(s, 1, s.len() - 1));
    }
    for ch in s.chars() {
        let c: i64 = ch as i64;
        if c == 0
            || c == 32
            || c == 35
            || c == 47
            || c == 58
            || c == 60
            || c == 62
            || c == 63
            || c == 64
            || c == 91
            || c == 92
            || c == 93
            || c == 94
            || c == 124
        {
            return Host::Invalid;
        }
    }
    if !special {
        return Host::Other;
    }
    let decoded: String = decode(s, false);
    let mut domain: String = String::with_capacity(decoded.len());
    for ch in decoded.chars() {
        let mut c: i64 = ch as i64;
        if c >= 65281 && c <= 65374 {
            c -= 65248;
        }
        if c == 12290 || c == 65377 {
            c = 46;
        }
        if c == 9450 {
            c = 48;
        }
        if c >= 9312 && c <= 9320 {
            c = c - 9263;
        }
        if c >= 9424 && c <= 9449 {
            c = c - 9327;
        }
        if c >= 9398 && c <= 9423 {
            c = c - 9301;
        }
        if c == 8490 {
            c = 107;
        }
        if invalid_domain_scalar(c) {
            return Host::Invalid;
        }
        if c == 173
            || c == 8203
            || c == 65279
            || c == 847
            || (c >= 8288 && c <= 8292)
            || (c >= 65024 && c <= 65039)
        {
            continue;
        }
        if c <= 32
            || (c >= 127 && c <= 160)
            || c == 37
            || c == 65533
            || c == 35
            || c == 47
            || c == 58
            || c == 60
            || c == 62
            || c == 63
            || c == 64
            || c == 91
            || c == 92
            || c == 93
            || c == 94
            || c == 124
            || c == 8204
            || c == 8205
        {
            return Host::Invalid;
        }
        if c >= 65 && c <= 90 {
            c += 32;
        }
        domain.push(char::from_u32(c as u32).unwrap());
    }
    if domain.is_empty() {
        return Host::Invalid;
    }
    for label in domain.split('.') {
        if !ace_label(label) {
            return Host::Invalid;
        }
    }
    if domain == "localhost" {
        return Host::Local;
    }
    let mut end: usize = domain.len();
    if domain.ends_with(".") {
        end -= 1;
    }
    let number: &str = part(&domain, 0, end);
    let mut start: usize = 0;
    for i in 0..number.len() {
        if number.as_bytes()[i] == 46 {
            start = i + 1;
        }
    }
    let last: &str = part(number, start, number.len());
    if last.is_empty() {
        return Host::Other;
    }
    let mut numeric: bool = true;
    for i in 0..last.len() {
        if !digit(last.as_bytes()[i]) {
            numeric = false;
            break;
        }
    }
    if !numeric && ip_number(last, false) < 0 {
        return Host::Other;
    }
    let ip: i64 = ipv4(number, false);
    if ip < 0 {
        return Host::Invalid;
    }
    if ip == 2130706433 {
        return Host::Local;
    }
    return Host::Other;
}
struct Authority {
    user: bool,
    port: bool,
    lo: usize,
    hi: usize,
    kind: Host,
}
fn authority(s: &str, special: bool) -> Option<Authority> {
    let mut lo: usize = 0;
    let mut user: bool = false;
    if let Some(at) = s.rfind('@') {
        lo = at + 1;
        user = at > 0 && !(at == 1 && s.as_bytes()[0] == 58);
    }
    let mut hi: usize = s.len();
    let mut port: bool = false;
    if let Some(colon) = s.rfind(':') {
        if colon >= lo && !s.ends_with("]") {
            hi = colon;
            if !port_ok(part(s, colon + 1, s.len())) {
                return None;
            }
            port = colon + 1 < s.len();
        }
    }
    if lo == hi && (special || !s.is_empty()) {
        return None;
    }
    let kind: Host = host_kind(part(s, lo, hi), special);
    if kind == Host::Invalid {
        return None;
    }
    return Some(Authority {
        user: user,
        port: port,
        lo: lo,
        hi: hi,
        kind: kind,
    });
}
fn special_start(s: &str, pos: usize) -> usize {
    let mut i: usize = pos;
    while i < s.len() && (s.as_bytes()[i] == 47 || s.as_bytes()[i] == 92) {
        i += 1;
    }
    return i;
}
fn address_ok(address: &str) -> bool {
    if address.contains("?") || address.contains("#") || address.encode_utf16().count() > 2048 {
        return false;
    }
    let s: String = clean_url(address);
    let end: usize = scheme_end(&s);
    if end == 0 {
        return false;
    }
    let scheme: String = part(&s, 0, end).to_lowercase();
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let a: usize = special_start(&s, end + 1);
    let b: usize = until(&s, a, true);
    if let Some(auth) = authority(part(&s, a, b), true) {
        return !auth.user && (scheme == "https" || auth.kind == Host::Local);
    }
    return false;
}

// Config codec. An empty decoded string is also invalid JSON.
fn sextet(c: u8) -> i64 {
    if c >= 65 && c <= 90 {
        return c as i64 - 65;
    }
    if c >= 97 && c <= 122 {
        return c as i64 - 71;
    }
    if digit(c) {
        return c as i64 + 4;
    }
    if c == 43 || c == 45 || c == 32 {
        return 62;
    }
    if c == 47 || c == 95 {
        return 63;
    }
    return -1;
}
fn decode_config(s: &str) -> String {
    let mut end: usize = s.len();
    while end > 0 && s.as_bytes()[end - 1] == 61 {
        end -= 1;
    }
    if end % 4 == 1 {
        return String::new();
    }
    let mut bytes: Vec<u8> = Vec::with_capacity(end);
    let mut bits: i64 = 0;
    for i in 0..end {
        let d: i64 = sextet(s.as_bytes()[i]);
        if d < 0 {
            return String::new();
        }
        if i % 4 == 0 {
            bits = d;
        } else if i % 4 == 1 {
            bytes.push((bits * 4 + d / 16) as u8);
            bits = d % 16;
        } else if i % 4 == 2 {
            bytes.push((bits * 16 + d / 4) as u8);
            bits = d % 4;
        } else {
            bytes.push((bits * 64 + d) as u8);
        }
    }
    if let Ok(t) = std::str::from_utf8(&bytes) {
        if t.starts_with("\u{feff}") {
            return part(t, 3, t.len()).to_owned();
        }
        return t.to_owned();
    }
    return String::new();
}
fn encode_config(out: &mut String, s: &str) {
    let table: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut bits: usize = 0;
    for i in 0..s.len() {
        let b: usize = s.as_bytes()[i] as usize;
        if i % 3 == 0 {
            out.push(table.as_bytes()[b / 4] as char);
            bits = b % 4 * 16;
        } else if i % 3 == 1 {
            out.push(table.as_bytes()[bits + b / 16] as char);
            bits = b % 16 * 4;
        } else {
            out.push(table.as_bytes()[bits + b / 64] as char);
            out.push(table.as_bytes()[b % 64] as char);
        }
    }
    if s.len() % 3 != 0 {
        out.push(table.as_bytes()[bits] as char);
    }
}
fn hex4(s: &str, start: usize) -> i64 {
    if start > s.len() || start + 4 > s.len() {
        return -1;
    }
    let mut n: i64 = 0;
    for i in start..start + 4 {
        let d: i64 = hex_digit(s.as_bytes()[i]);
        if d < 0 {
            return -1;
        }
        n = n * 16 + d;
    }
    return n;
}
struct Quoted {
    units: Vec<Unit>,
    text: String,
    end: usize,
}
fn quoted(s: &str, start: usize) -> Option<Quoted> {
    let mut out: String = String::new();
    let mut units: Vec<Unit> = Vec::new();
    let mut run: usize = start + 1;
    let mut i: usize = run;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b < 32 {
            return None;
        }
        if b != 34 && b != 92 {
            i += 1;
            continue;
        }
        out.push_str(part(s, run, i));
        i += 1;
        if b == 34 {
            return Some(Quoted {
                units: units,
                text: out,
                end: i,
            });
        }
        if i >= s.len() {
            return None;
        }
        let e: u8 = s.as_bytes()[i];
        i += 1;
        if e == 34 || e == 47 || e == 92 {
            out.push(e as char);
        } else if e == 98 {
            out.push('\u{8}');
        } else if e == 102 {
            out.push('\u{c}');
        } else if e == 110 {
            out.push('\n');
        } else if e == 114 {
            out.push('\r');
        } else if e == 116 {
            out.push('\t');
        } else if e == 117 {
            let mut c: i64 = hex4(s, i);
            if c < 0 {
                return None;
            }
            i += 4;
            if c >= 55296
                && c < 56320
                && i + 6 <= s.len()
                && s.as_bytes()[i] == 92
                && s.as_bytes()[i + 1] == 117
            {
                let low: i64 = hex4(s, i + 2);
                if low >= 56320 && low < 57344 {
                    c = 65536 + (c - 55296) * 1024 + (low - 56320);
                    i += 6;
                }
            }
            if c >= 55296 && c < 57344 {
                units.push(Unit {
                    offset: out.len(),
                    code: c,
                });
                c = 65533;
            }
            out.push(char::from_u32(c as u32).unwrap());
        } else {
            return None;
        }
        run = i;
    }
    return None;
}
fn atom_end(s: &str, start: usize) -> usize {
    let rest: &str = part(s, start, s.len());
    if rest.starts_with("true") || rest.starts_with("null") {
        return start + 4;
    }
    if rest.starts_with("false") {
        return start + 5;
    }
    let mut i: usize = start;
    if s.as_bytes()[i] == 45 {
        i += 1;
    }
    if i >= s.len() || !digit(s.as_bytes()[i]) {
        return start;
    }
    if s.as_bytes()[i] == 48 {
        i += 1;
    } else {
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    if i < s.len() && s.as_bytes()[i] == 46 {
        i += 1;
        if i >= s.len() || !digit(s.as_bytes()[i]) {
            return start;
        }
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    if i < s.len() && (s.as_bytes()[i] == 69 || s.as_bytes()[i] == 101) {
        i += 1;
        if i < s.len() && (s.as_bytes()[i] == 43 || s.as_bytes()[i] == 45) {
            i += 1;
        }
        if i >= s.len() || !digit(s.as_bytes()[i]) {
            return start;
        }
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    return i;
}
// Preorder tokens. No recursion on user-controlled nesting.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Object,
    Array,
    Key,
    Text,
    Atom,
}
struct Token {
    units: Vec<Unit>,
    kind: Kind,
    depth: usize,
    text: String,
}
#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Value,
    FirstItem,
    FirstKey,
    Key,
    Colon,
    After,
}
fn config_tokens(s: &str) -> Option<Vec<Token>> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut objects: Vec<bool> = Vec::new();
    let mut state: Expect = Expect::Value;
    let mut i: usize = 0;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b == 32 || b == 9 || b == 10 || b == 13 {
            i += 1;
            continue;
        }
        let depth: usize = objects.len();
        if b == 125 || b == 93 {
            if depth == 0 || objects[depth - 1] != (b == 125) {
                return None;
            }
            if state != Expect::After && state != Expect::FirstKey && state != Expect::FirstItem {
                return None;
            }
            let popped: Option<bool> = objects.pop();
            state = Expect::After;
            i += 1;
            continue;
        }
        if state == Expect::After {
            if depth == 0 || b != 44 {
                return None;
            }
            if objects[depth - 1] {
                state = Expect::Key;
            } else {
                state = Expect::Value;
            }
            i += 1;
            continue;
        }
        if state == Expect::Colon {
            if b != 58 {
                return None;
            }
            state = Expect::Value;
            i += 1;
            continue;
        }
        let key: bool = state == Expect::FirstKey || state == Expect::Key;
        if b == 34 {
            if let Some(mut q) = quoted(s, i) {
                i = q.end;
                let kind: Kind = if key { Kind::Key } else { Kind::Text };
                tokens.push(Token {
                    units: std::mem::take(&mut q.units),
                    kind: kind,
                    depth: depth,
                    text: std::mem::take(&mut q.text),
                });
                if key {
                    state = Expect::Colon;
                } else {
                    state = Expect::After;
                }
            } else {
                return None;
            }
        } else if key {
            return None;
        } else if b == 123 || b == 91 {
            let object: bool = b == 123;
            let tag: Kind = if object { Kind::Object } else { Kind::Array };
            tokens.push(Token {
                units: Vec::new(),
                kind: tag,
                depth: depth,
                text: String::new(),
            });
            objects.push(object);
            if object {
                state = Expect::FirstKey;
            } else {
                state = Expect::FirstItem;
            }
            i += 1;
        } else {
            let end: usize = atom_end(s, i);
            if end <= i {
                return None;
            }
            tokens.push(Token {
                units: Vec::new(),
                kind: Kind::Atom,
                depth: depth,
                text: String::new(),
            });
            i = end;
            state = Expect::After;
        }
    }
    if !objects.is_empty() || state != Expect::After {
        return None;
    }
    return Some(tokens);
}

// Top-level fields use last-write semantics. Missing = tokens.len().
fn member(tokens: &[Token], key: &str) -> usize {
    let mut pos: usize = tokens.len();
    for i in 0..tokens.len() {
        let t: &Token = &tokens[i];
        if t.depth == 1 && t.kind == Kind::Key && t.text == key {
            pos = i + 1;
        }
    }
    return pos;
}
fn valid_name(s: &str, header: bool) -> bool {
    if s.is_empty() || s.len() > 128 || (!header && s.len() > 64) {
        return false;
    }
    let extra: &str = "!#$%&'*+.^_\u{60}|~-";
    for i in 0..s.len() {
        let b: u8 = s.as_bytes()[i];
        if alpha(b) || b == 95 || (digit(b) && (header || i > 0)) {
            continue;
        }
        if !header || b > 127 || !extra.contains(b as char) {
            return false;
        }
    }
    return true;
}
fn forbidden(s: &str) -> bool {
    return s == "host"
        || s == "content-length"
        || s == "content-type"
        || s == "accept"
        || s == "mcp-session-id"
        || s == "mcp-protocol-version";
}
// Object.entries puts array-index keys first, in numeric order.
fn key_rank(s: &str) -> i64 {
    if s.is_empty() || s.len() > 10 || (s.len() > 1 && s.as_bytes()[0] == 48) {
        return 4294967295;
    }
    let mut rank: i64 = 0;
    for i in 0..s.len() {
        let b: u8 = s.as_bytes()[i];
        if !digit(b) {
            return 4294967295;
        }
        rank = rank * 10 + b as i64 - 48;
        if rank >= 4294967295 {
            return 4294967295;
        }
    }
    return rank;
}
struct Names {
    items: Vec<String>,
    dropped: bool,
}
fn names_of(tokens: &[Token], pos: usize, header: bool) -> Option<Names> {
    let mut items: Vec<String> = Vec::new();
    let mut dropped: bool = false;
    if pos >= tokens.len() {
        return Some(Names {
            items: items,
            dropped: false,
        });
    }
    if tokens[pos].kind != Kind::Object {
        return None;
    }
    let mut folded: HashMap<String, bool> = HashMap::new();
    for i in pos + 1..tokens.len() {
        let t: &Token = &tokens[i];
        if t.depth < 2 {
            break;
        }
        if t.depth != 2 || t.kind != Kind::Key {
            continue;
        }
        if !valid_name(&t.text, header) {
            return None;
        }
        let lower: String = t.text.to_lowercase();
        if header && forbidden(&lower) {
            return None;
        }
        if folded.contains_key(&lower) {
            let mut exact: bool = false;
            for j in 0..items.len() {
                if items[j] == t.text {
                    exact = true;
                    break;
                }
            }
            if !exact {
                return None;
            }
            continue;
        }
        if items.len() >= 32 {
            return None;
        }
        folded.insert(lower, true);
        let mut value: usize = i + 1;
        for j in i + 1..tokens.len() {
            let next: &Token = &tokens[j];
            if next.depth < 2 {
                break;
            }
            if next.depth == 2 && next.kind == Kind::Key && next.text == t.text {
                value = j + 1;
            }
        }
        if value >= tokens.len() || tokens[value].kind != Kind::Text {
            return None;
        }
        if !tokens[value].text.is_empty() {
            dropped = true;
        }
        let rank: i64 = key_rank(&t.text);
        let mut at: usize = items.len();
        if rank < 4294967295 {
            for k in 0..items.len() {
                if key_rank(&items[k]) > rank {
                    at = k;
                    break;
                }
            }
        }
        items.insert(at, t.text.to_owned());
    }
    return Some(Names {
        items: items,
        dropped: dropped,
    });
}
fn mcp_text(t: &Token) -> McpText {
    let mut units: Vec<Unit> = Vec::with_capacity(t.units.len());
    for i in 0..t.units.len() {
        units.push(t.units[i]);
    }
    return McpText {
        text: t.text.to_owned(),
        units: units,
    };
}
fn arguments(tokens: &[Token], pos: usize) -> Option<Vec<McpText>> {
    let mut args: Vec<McpText> = Vec::new();
    if pos >= tokens.len() {
        return Some(args);
    }
    if tokens[pos].kind != Kind::Array {
        return None;
    }
    for i in pos + 1..tokens.len() {
        let t: &Token = &tokens[i];
        if t.depth < 2 {
            break;
        }
        if t.kind != Kind::Text
            || args.len() >= 64
            || t.text.is_empty()
            || t.text.encode_utf16().count() > 1024
            || t.text.contains("\n")
            || t.text.contains("\r")
        {
            return None;
        }
        args.push(mcp_text(t));
    }
    return Some(args);
}
fn quote(out: &mut String, value: &McpText) {
    let s: &str = &value.text;
    let hex: &str = "0123456789abcdef";
    out.push('"');
    let mut next: usize = 0;
    for (offset, ch) in s.char_indices() {
        if next < value.units.len() && value.units[next].offset == offset {
            let u: usize = value.units[next].code as usize;
            out.push_str("\\ud");
            out.push(hex.as_bytes()[u / 256 % 16] as char);
            out.push(hex.as_bytes()[u / 16 % 16] as char);
            out.push(hex.as_bytes()[u % 16] as char);
            next += 1;
            continue;
        }
        let c: i64 = ch as i64;
        if c == 34 || c == 92 {
            out.push('\\');
            out.push(ch);
        } else if c == 8 {
            out.push_str("\\b");
        } else if c == 9 {
            out.push_str("\\t");
        } else if c == 10 {
            out.push_str("\\n");
        } else if c == 12 {
            out.push_str("\\f");
        } else if c == 13 {
            out.push_str("\\r");
        } else if c < 32 {
            out.push_str("\\u00");
            out.push(hex.as_bytes()[c as usize / 16] as char);
            out.push(hex.as_bytes()[c as usize % 16] as char);
        } else {
            out.push(ch);
        }
    }
    out.push('"');
}
fn normalize(
    name: &str,
    http: bool,
    target: &McpText,
    args: &[McpText],
    names: &[String],
    dropped: bool,
) -> String {
    let mut json: String = String::new();
    if http {
        json.push_str("{\"url\":");
    } else {
        json.push_str("{\"command\":");
    }
    quote(&mut json, target);
    if !args.is_empty() {
        json.push_str(",\"args\":[");
        for i in 0..args.len() {
            if i != 0 {
                json.push(',');
            }
            quote(&mut json, &args[i]);
        }
        json.push(']');
    }
    if !names.is_empty() {
        if http {
            json.push_str(",\"headers\":{");
        } else {
            json.push_str(",\"env\":{");
        }
        for i in 0..names.len() {
            if i != 0 {
                json.push(',');
            }
            json.push('"');
            json.push_str(&names[i]);
            json.push('"');
            json.push_str(":\"\"");
        }
        json.push('}');
    }
    json.push('}');
    let mut norm: String = "lair://mcp/add?name=".to_owned();
    form_value(&mut norm, name);
    norm.push_str("&config=");
    encode_config(&mut norm, &json);
    if dropped {
        norm.push_str("&dropped=1");
    }
    return norm;
}
fn bad_config() -> Link {
    return Link::Reject(Reason::BadConfig);
}
fn parse_config(tokens: &[Token], name: String, dropped: bool) -> Link {
    if tokens.is_empty() || tokens[0].kind != Kind::Object {
        return bad_config();
    }
    let url: usize = member(tokens, "url");
    let cmd: usize = member(tokens, "command");
    let env: usize = member(tokens, "env");
    let headers: usize = member(tokens, "headers");
    let argv: usize = member(tokens, "args");
    let http: bool = url < tokens.len();
    if http == (cmd < tokens.len()) {
        return bad_config();
    }
    let pos: usize = if http { url } else { cmd };
    if pos >= tokens.len() || tokens[pos].kind != Kind::Text {
        return bad_config();
    }
    let t: &Token = &tokens[pos];
    if http {
        if env < tokens.len() || argv < tokens.len() || !address_ok(&t.text) {
            return bad_config();
        }
    } else {
        if headers < tokens.len() || t.text.is_empty() || t.text.encode_utf16().count() > 1024 {
            return bad_config();
        }
        for ch in t.text.chars() {
            if control(ch as i64) {
                return bad_config();
            }
        }
    }
    let field: usize = if http { headers } else { env };
    if let Some(args) = arguments(tokens, argv) {
        if let Some(mut names) = names_of(tokens, field, http) {
            let flag: bool = dropped || names.dropped;
            let target: McpText = mcp_text(t);
            let norm: String = normalize(&name, http, &target, &args, &names.items, flag);
            if norm.len() > 8192 {
                return Link::Reject(Reason::TooLong);
            }
            if http {
                return Link::Http(name, target, std::mem::take(&mut names.items), flag, norm);
            }
            return Link::Stdio(
                name,
                target,
                args,
                std::mem::take(&mut names.items),
                flag,
                norm,
            );
        }
    }
    return bad_config();
}
fn mcp(params: &mut HashMap<String, String>) -> Link {
    let raw: String = param(params, "name");
    let safe: String = strip_unsafe_text(&raw);
    let name: &str = trim(&safe);
    if name.is_empty() || name.encode_utf16().count() > 40 {
        return bad_config();
    }
    let encoded: String = param(params, "config");
    let text: String = decode_config(&encoded);
    if let Some(tokens) = config_tokens(&text) {
        let flag: String = param(params, "dropped");
        return parse_config(&tokens, name.to_owned(), flag == "1");
    }
    return bad_config();
}

fn url_path(path: &str) -> String {
    let mut out: String = String::with_capacity(path.len());
    let mut start: usize = 1;
    for i in 1..path.len() + 1 {
        if i < path.len() && path.as_bytes()[i] != 47 {
            continue;
        }
        let segment: &str = part(path, start, i);
        let dot: bool = segment == "." || segment == "%2e" || segment == "%2E";
        let back: bool = segment == ".."
            || segment == ".%2e"
            || segment == ".%2E"
            || segment == "%2e."
            || segment == "%2E."
            || segment == "%2e%2e"
            || segment == "%2E%2e"
            || segment == "%2e%2E"
            || segment == "%2E%2E";
        if back {
            if let Some(cut) = out.rfind('/') {
                out.truncate(cut);
            }
        }
        if !dot && !back {
            out.push('/');
            out.push_str(segment);
        } else if i == path.len() {
            out.push('/');
        }
        start = i + 1;
    }
    return out;
}
fn query_fields(params: &mut HashMap<String, String>, query: &str) -> bool {
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut end: usize = pair.len();
        let mut start: usize = end;
        if let Some(eq) = pair.find('=') {
            end = eq;
            start = eq + 1;
        }
        let key: String = decode(part(pair, 0, end), true);
        if params.contains_key(&key) {
            return false;
        }
        let value: String = decode(part(pair, start, pair.len()), true);
        params.insert(key, value);
    }
    return true;
}
fn route(host: &str, tail: &str, engines: &[String]) -> Link {
    let mut end: usize = tail.len();
    if let Some(hash) = tail.find('#') {
        end = hash;
    }
    let mut cut: usize = end;
    let mut start: usize = end;
    if let Some(q) = tail.find('?') {
        if q < end {
            cut = q;
            start = q + 1;
        }
    }
    let mut params: HashMap<String, String> = HashMap::new();
    if !query_fields(&mut params, part(tail, start, end)) {
        return Link::Reject(Reason::DuplicateParam);
    }
    let path: String = url_path(part(tail, 0, cut));
    if host == "session" {
        return session(&path);
    }
    if host == "mcp" {
        if path != "/add" && path != "/add/" {
            return Link::Reject(Reason::BadPath);
        }
        return mcp(&mut params);
    }
    if !path.is_empty() && path != "/" {
        return Link::Reject(Reason::BadPath);
    }
    return prefill(&mut params, engines);
}
pub fn parse_lair_link(raw: &str, engines: &[String]) -> Link {
    if raw.len() > 24576 || raw.encode_utf16().count() > 8192 {
        return Link::Reject(Reason::TooLong);
    }
    let s: String = clean_url(trim(raw));
    let end: usize = scheme_end(&s);
    if end == 0 {
        return Link::Reject(Reason::BadUrl);
    }
    let scheme: String = part(&s, 0, end).to_lowercase();
    let rest: &str = part(&s, end + 1, s.len());
    let special: bool = scheme == "http"
        || scheme == "https"
        || scheme == "ws"
        || scheme == "wss"
        || scheme == "ftp";
    let file: bool = scheme == "file";
    let mut start: usize = 2;
    if special {
        start = special_start(rest, 0);
    } else if !rest.starts_with("//")
        && !(file
            && (rest.starts_with("\\\\") || rest.starts_with("/\\") || rest.starts_with("\\/")))
    {
        if scheme == "lair" {
            return Link::Reject(Reason::BadHost);
        }
        return Link::Reject(Reason::BadScheme);
    }
    let stop: usize = until(rest, start, special || file);
    let raw_host: &str = part(rest, start, stop);
    if file
        && (raw_host.is_empty()
            || (raw_host.len() == 2
                && alpha(raw_host.as_bytes()[0])
                && (raw_host.as_bytes()[1] == 58 || raw_host.as_bytes()[1] == 124)))
    {
        return Link::Reject(Reason::BadScheme);
    }
    if let Some(auth) = authority(raw_host, special || file) {
        if file && (raw_host.contains("@") || auth.port || raw_host.ends_with(":")) {
            return Link::Reject(Reason::BadUrl);
        }
        if scheme != "lair" {
            return Link::Reject(Reason::BadScheme);
        }
        if auth.user {
            return Link::Reject(Reason::UserInfo);
        }
        if auth.port {
            return Link::Reject(Reason::Port);
        }
        let host: String = part(raw_host, auth.lo, auth.hi).to_lowercase();
        if host != "session" && host != "new" && host != "mcp" {
            return Link::Reject(Reason::BadHost);
        }
        return route(&host, part(rest, stop, rest.len()), engines);
    }
    return Link::Reject(Reason::BadUrl);
}
