// LMAP-CA hand Rust: the remote door reach verdict of Lair 653ace14 (src/remote/reach-probe.ts `reasonItem` / `reason`
// and `classify`). Written first; root.pruv has the same fns in the same order. The regexes are byte loops: /i without u
// folds ASCII only (U+017F and U+212A do not fold to ASCII in non-unicode mode), so no KD row is needed for them.
// The host keeps node:https, timers, JSON.parse of the body (LG-16), `new URL(location, address).hostname.toLowerCase()`
// (LMAPBE-G1, '' on a throw), the headers record read and the `wire(...)` keys; it passes the plain values below.
// Codes:
//   reason kind   name-not-found 0, refused 1, dropped 2, unreachable 3, cert 4, raw 5
//   verdict       lair-answered 0 (result 'lair'), guarded 1 ('guarded'), lair-other 2, redirected 3, not-lair 4 ('other')
#![allow(dead_code)]
use std::fmt::Write;

const MAX_TEXT: usize = 1 << 30;
const RAW_UNITS: i64 = 160;

// ---------------------------------------------------------------- byte searches
// byte b matches the upper-case pattern byte c, ASCII case-free
fn eq_ci(b: u8, c: u8) -> bool { b == c || (b.is_ascii_lowercase() && b - 32 == c) }

// the upper-case ASCII word w occurs at i, ASCII case-free
fn at_ci(t: &[u8], i: usize, w: &[u8]) -> bool {
    if i > t.len() || w.len() > t.len() - i { return false; }
    let mut k = 0;
    while k < w.len() && eq_ci(t[i + k], w[k]) { k += 1; }
    k == w.len()
}

// the word w occurs at i, case kept
fn at_eq(t: &[u8], i: usize, w: &[u8]) -> bool {
    if i > t.len() || w.len() > t.len() - i { return false; }
    let mut k = 0;
    while k < w.len() && t[i + k] == w[k] { k += 1; }
    k == w.len()
}

// /w/i.test(t)
fn has_ci(t: &[u8], w: &[u8]) -> bool {
    let mut i = 0;
    while i + w.len() <= t.len() {
        if at_ci(t, i, w) { return true; }
        i += 1;
    }
    false
}

// /CERT|TLS|SSL|SELF_SIGNED|UNABLE_TO_VERIFY|ALTNAME/i.test(code)
fn cert_like(code: &str) -> bool {
    let t = code.as_bytes();
    has_ci(t, b"CERT") || has_ci(t, b"TLS") || has_ci(t, b"SSL") || has_ci(t, b"SELF_SIGNED")
        || has_ci(t, b"UNABLE_TO_VERIFY") || has_ci(t, b"ALTNAME")
}

// ---------------------------------------------------------------- reasonItem (l20-28), reason (l17)
pub fn reason_kind(code: &str) -> i64 {
    if code == "ENOTFOUND" || code == "EAI_AGAIN" { return 0; }
    if code == "ECONNREFUSED" { return 1; }
    if code == "ECONNRESET" || code == "EPIPE" { return 2; }
    if code == "ETIMEDOUT" || code == "EHOSTUNREACH" || code == "ENETUNREACH" { return 3; }
    if cert_like(code) { return 4; }
    5
}

// UTF-8 width and UTF-16 units of the char whose lead byte is b
fn width(b: u8) -> usize { if b < 0x80 { 1 } else if b < 0xE0 { 2 } else if b < 0xF0 { 3 } else { 4 } }
fn units(b: u8) -> i64 { if b >= 0xF0 { 2 } else { 1 } }

// the byte end of message.slice(0, limit) (UTF-16 units); an astral char cut in half is dropped (KD-1)
fn utf16_cut(message: &str, limit: i64) -> usize {
    let t = message.as_bytes();
    let (mut at, mut u) = (0usize, 0i64);
    while at < t.len() {
        let (w, n) = (width(t[at]), units(t[at]));
        if u + n > limit || at + w > t.len() { break; }
        u += n;
        at += w;
    }
    at
}

// the `detail` field of reasonItem (`reason` is this field); `detailI18n` is the host's wire key for reason_kind
pub fn reason_detail(code: &str, message: &str) -> String {
    let kind = reason_kind(code);
    if kind == 0 { return String::from("주소 이름을 찾지 못했어."); }
    if kind == 1 { return String::from("연결을 거절했어."); }
    if kind == 2 { return String::from("연결이 끊겼어."); }
    if kind == 3 { return String::from("그 주소에 닿지 않아."); }
    if kind == 4 {
        let mut s = String::with_capacity(code.len() + 40);
        s.push_str("인증서를 확인하지 못했어(");
        s.push_str(code);
        s.push_str(").");
        return s;
    }
    let cut = utf16_cut(message, RAW_UNITS);
    let mut out = String::with_capacity(cut);
    out.push_str(&message[..cut]);
    out
}

// ---------------------------------------------------------------- classify (l31-49)
// headers['cf-ray'] !== undefined || /cloudflare/i.test(server)
fn cloudflare(has_cf_ray: bool, server: &str) -> bool { has_cf_ray || has_ci(server.as_bytes(), b"CLOUDFLARE") }

// target === 'cloudflareaccess.com' || target.endsWith('.cloudflareaccess.com'), target already lower-cased by the host
fn access(location_host: &str) -> bool {
    if location_host == "cloudflareaccess.com" { return true; }
    let n = location_host.len();
    if n < 21 { return false; }
    at_eq(location_host.as_bytes(), n - 21, b".cloudflareaccess.com")
}

pub fn classify_verdict(status: i64, lair: bool, code: &str, has_cf_ray: bool, server: &str, location_host: &str) -> i64 {
    if status == 401 && lair && code == "no-key" { return 0; }
    let guarded_status = (status >= 300 && status < 400 && access(location_host)) || status == 401 || status == 403;
    if cloudflare(has_cf_ray, server) && !lair && guarded_status { return 1; }
    if lair { return 2; }
    if status >= 300 && status < 400 { return 3; }
    4
}

// the `detail` field of classify's ReachItem (`address`, `result` and `detailI18n` are the host's)
pub fn classify_detail(status: i64, lair: bool, code: &str, has_cf_ray: bool, server: &str, location_host: &str) -> String {
    let verdict = classify_verdict(status, lair, code, has_cf_ray, server, location_host);
    if verdict == 0 {
        return String::from("이 컴퓨터에서 Lair 응답 확인(열쇠 없는 요청을 원격 문이 거절). Lair가 답한 정황이지 이 컴퓨터가 맞다는 증명은 아니야.");
    }
    let mut s = String::with_capacity(code.len() + 128);
    if verdict == 1 {
        s.push_str("클라우드플레어 보호 단계까지 응답(HTTP ");
        write!(s, "{}", status).unwrap();
        s.push_str("). Lair 도달은 확인 못 함.");
    } else if verdict == 2 {
        s.push_str("Lair 거절 모양이지만 다른 이유야(HTTP ");
        write!(s, "{}", status).unwrap();
        s.push_str(", ");
        s.push_str(code);
        s.push_str(").");
    } else if verdict == 3 {
        s.push_str("다른 곳으로 보내려 해(HTTP ");
        write!(s, "{}", status).unwrap();
        s.push_str("). 따라가지 않았어.");
    } else {
        s.push_str("Lair가 아닌 응답이야(HTTP ");
        write!(s, "{}", status).unwrap();
        s.push_str(").");
    }
    s
}
