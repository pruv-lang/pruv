// LMAP-AC hand Rust: git remote names of Lair 657ef63e (github.ts parseRemoteUrl, classify + reasonText;
// github-events.ts repoParts + NAME_PART; git-changes.ts stripUserInfo; worktrees.ts branchSlug + QUOTE_HEAD).
// Written first; root.pruv has the same functions, loops and branches. Positions are i64 byte offsets.
// Trim, `\s` and case mapping are ASCII (KD-1); NFKD is not applied (LG-19, KD-4).
#![allow(dead_code)]

fn at(t: &[u8], i: i64) -> i64 { t[i as usize] as i64 }
fn sub(t: &str, a: i64, b: i64) -> &str { &t[a as usize..b as usize] }

// ---------------------------------------------------------------- byte classes
pub fn is_space(b: i64) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_upper(b: i64) -> bool { b >= 65 && b <= 90 }
fn is_digit(b: i64) -> bool { b >= 48 && b <= 57 }
pub fn is_alnum(b: i64) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_alpha(b: i64) -> bool { (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_word(b: i64) -> bool { is_alnum(b) || b == 95 }
fn lower(b: i64) -> i64 { if is_upper(b) { return b + 32; } b }
fn units(b: i64) -> i64 {
    if b < 128 || (b >= 192 && b < 240) { return 1; }
    if b >= 240 { return 2; }
    0
}

// ---------------------------------------------------------------- shared helpers
fn trim_lo(t: &[u8]) -> i64 {
    let n = t.len() as i64;
    let mut lo = 0;
    while lo < n && is_space(at(t, lo)) { lo += 1; }
    lo
}

fn trim_hi(t: &[u8], lo: i64) -> i64 {
    let mut hi = t.len() as i64;
    while hi > lo && is_space(at(t, hi - 1)) { hi -= 1; }
    hi
}

fn eq_ci(t: &[u8], i: i64, lit: &[u8]) -> bool {
    let m = lit.len() as i64;
    if i + m > t.len() as i64 { return false; }
    let mut k = 0;
    while k < m {
        if lower(at(t, i + k)) != at(lit, k) { return false; }
        k += 1;
    }
    true
}

fn eq_at(t: &[u8], i: i64, lit: &[u8]) -> bool {
    let m = lit.len() as i64;
    if i + m > t.len() as i64 { return false; }
    let mut k = 0;
    while k < m {
        if at(t, i + k) != at(lit, k) { return false; }
        k += 1;
    }
    true
}

fn has_ci(t: &[u8], lit: &[u8]) -> bool {
    let mut i = 0;
    while i + lit.len() as i64 <= t.len() as i64 {
        if eq_ci(t, i, lit) { return true; }
        i += 1;
    }
    false
}

fn line_term(t: &[u8], i: i64) -> i64 {
    if at(t, i) == 10 || at(t, i) == 13 { return 1; }
    if i + 2 < t.len() as i64 && at(t, i) == 226 && at(t, i + 1) == 128 && (at(t, i + 2) == 168 || at(t, i + 2) == 169) {
        return 3;
    }
    0
}

fn push_lower(s: String, t: &str, lo: i64, hi: i64) -> String {
    let tb = t.as_bytes();
    let mut out = s;
    let mut j = lo;
    while j < hi {
        if is_upper(at(tb, j)) {
            out.push(lower(at(tb, j)) as u8 as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(at(tb, j)) { j += 1; }
            out.push_str(sub(t, r, j));
        }
    }
    out
}

// ---------------------------------------------------------------- reasonText / classify (github.ts)
fn blank(t: &[u8], a: i64, b: i64) -> bool {
    let mut k = a;
    while k < b {
        if !is_space(at(t, k)) { return false; }
        k += 1;
    }
    true
}

fn cut_at(o: &[u8]) -> i64 {
    let n = o.len() as i64;
    let mut u = 0;
    let mut k = 0;
    while k < n {
        let w = units(at(o, k));
        if w != 0 && u + w > 300 { return k; }
        u += w;
        k += 1;
    }
    k
}

pub fn reason_text(text: &str) -> String {
    let tb = text.as_bytes();
    let lo = trim_lo(tb);
    let hi = trim_hi(tb, lo);
    let mut out = String::with_capacity((hi - lo) as usize);
    let mut kept = 0;
    let mut a = lo;
    while a <= hi && kept < 3 {
        let mut b = a;
        while b < hi && at(tb, b) != 10 { b += 1; }
        if !blank(tb, a, b) {
            if kept > 0 { out.push(' '); }
            out.push_str(sub(text, a, b));
            kept += 1;
        }
        a = b + 1;
    }
    let k = cut_at(out.as_bytes());
    out.truncate(k as usize);
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum GhKind { Missing, Old, NoAccess, LoggedOut, RateLimit, Other }

fn kind_code(k: GhKind) -> i64 {
    match k {
        GhKind::Missing => 0,
        GhKind::Old => 1,
        GhKind::NoAccess => 2,
        GhKind::LoggedOut => 3,
        GhKind::RateLimit => 4,
        GhKind::Other => 5,
    }
}

struct GhClass { kind: GhKind, reason: String }

fn stamp_at(t: &[u8], i: i64) -> i64 {
    let n = t.len() as i64;
    if i + 12 > n { return -1; }
    let mut k = 0;
    while k < 10 {
        if k == 4 || k == 7 {
            if at(t, i + k) != 45 { return -1; }
        } else if !is_digit(at(t, i + k)) {
            return -1;
        }
        k += 1;
    }
    if at(t, i + 10) != 84 { return -1; }
    let mut e = i + 11;
    while e < n && (is_digit(at(t, e)) || at(t, e) == 58 || at(t, e) == 46) { e += 1; }
    if e == i + 11 { return -1; }
    if e < n && at(t, e) == 90 { return e + 1; }
    if e + 3 <= n && (at(t, e) == 43 || at(t, e) == 45) && is_digit(at(t, e + 1)) && is_digit(at(t, e + 2)) {
        let mut f = e + 3;
        if f < n && at(t, f) == 58 { f += 1; }
        if f + 2 <= n && is_digit(at(t, f)) && is_digit(at(t, f + 1)) { return f + 2; }
    }
    e
}

fn classify(text: &str) -> GhClass {
    let tb = text.as_bytes();
    let mut first = reason_text(text);
    if first.is_empty() { first.push_str("gh 가 실패했어."); }
    if has_ci(tb, b"unknown flag") { return GhClass { kind: GhKind::Old, reason: first }; }
    if has_ci(tb, b"api rate limit") || has_ci(tb, b"secondary rate limit") || has_ci(tb, b"abuse detection") {
        let mut reason = String::with_capacity(96);
        reason.push_str("GitHub 호출 한도에 걸렸어.");
        let n = tb.len() as i64;
        let mut i = 0;
        let mut found = false;
        while i < n {
            let e = stamp_at(tb, i);
            if e != -1 {
                reason.push(' ');
                reason.push_str(sub(text, i, e));
                reason.push_str(" 뒤에 다시 해 볼 수 있어.");
                found = true;
                i = n;
            } else {
                i += 1;
            }
        }
        if !found { reason.push_str(" 잠시 뒤에 다시 해 줘."); }
        return GhClass { kind: GhKind::RateLimit, reason };
    }
    if has_ci(tb, b"http 401") || has_ci(tb, b"bad credentials") || has_ci(tb, b"gh auth login") || has_ci(tb, b"not logged in")
        || has_ci(tb, b"authentication required") || has_ci(tb, b"requires authentication") {
        return GhClass { kind: GhKind::LoggedOut, reason: first };
    }
    if has_ci(tb, b"http 403") || has_ci(tb, b"http 404") || has_ci(tb, b"could not resolve to a repository")
        || has_ci(tb, b"not found") || has_ci(tb, b"resource not accessible") {
        return GhClass { kind: GhKind::NoAccess, reason: first };
    }
    GhClass { kind: GhKind::Other, reason: first }
}

pub fn classify_kind(text: &str) -> i64 { kind_code(classify(text).kind) }
pub fn classify_reason(text: &str) -> String { classify(text).reason }

#[derive(Clone, Copy)]
struct Hit { a: i64, b: i64, c: i64 }
fn no_hit() -> Hit { Hit { a: -1, b: 0, c: 0 } }

// ---------------------------------------------------------------- parseRemoteUrl (github.ts)
fn user_end(t: &[u8], p: i64, e: i64) -> i64 {
    let mut k = p;
    while k < e && at(t, k) != 64 && at(t, k) != 47 && !is_space(at(t, k)) { k += 1; }
    if k > p && k < e && at(t, k) == 64 { return k + 1; }
    p
}

fn host_end(t: &[u8], p: i64, e: i64) -> i64 {
    let mut k = p;
    while k < e && at(t, k) != 47 && at(t, k) != 58 && !is_space(at(t, k)) { k += 1; }
    k
}

fn slash_after(t: &[u8], h: i64, e: i64) -> i64 {
    let mut k = h;
    if k < e && at(t, k) == 58 {
        let d = k + 1;
        k = d;
        while k < e && is_digit(at(t, k)) { k += 1; }
        if k == d { return -1; }
    }
    if k < e && at(t, k) == 47 { return k + 1; }
    -1
}

fn dot_rest(t: &[u8], p: i64, e: i64) -> bool {
    if p >= e { return false; }
    let mut k = p;
    while k < e {
        if line_term(t, k) > 0 { return false; }
        k += 1;
    }
    true
}

fn url_at(t: &[u8], a: i64, hi: i64) -> Hit {
    let h = host_end(t, a, hi);
    if h > a {
        let q = slash_after(t, h, hi);
        if q != -1 && dot_rest(t, q, hi) { return Hit { a, b: q, c: 0 }; }
    }
    no_hit()
}

fn url_form(t: &[u8], lo: i64, hi: i64, s: i64) -> Hit {
    let p = lo + s;
    let a = user_end(t, p, hi);
    let r = url_at(t, a, hi);
    if r.a != -1 || a == p { return r; }
    url_at(t, p, hi)
}

fn scp_at(t: &[u8], a: i64, hi: i64) -> Hit {
    let h = host_end(t, a, hi);
    if h > a && h < hi && at(t, h) == 58 {
        let q = h + 1;
        if q < hi && at(t, q) != 47 && at(t, q) != 58 && !is_space(at(t, q)) {
            let mut k = q + 1;
            while k < hi && at(t, k) != 58 && !is_space(at(t, k)) { k += 1; }
            if k == hi { return Hit { a, b: h, c: q }; }
        }
    }
    no_hit()
}

fn scp_form(t: &[u8], lo: i64, hi: i64) -> Hit {
    let a = user_end(t, lo, hi);
    let r = scp_at(t, a, hi);
    if r.a != -1 || a == lo { return r; }
    scp_at(t, lo, hi)
}

fn units_in(t: &[u8], a: i64, b: i64) -> i64 {
    let mut u = 0;
    let mut k = a;
    while k < b {
        u += units(at(t, k));
        k += 1;
    }
    u
}

fn remote_span(t: &[u8], lo: i64, hi: i64) -> Hit {
    if eq_ci(t, lo, b"http://") || eq_ci(t, lo, b"https://") {
        let mut s = 7;
        if eq_ci(t, lo, b"https://") { s = 8; }
        if lo + s <= hi && at(t, lo + s - 1) == 47 {
            let r = url_form(t, lo, hi, s);
            if r.a != -1 { return Hit { a: r.a, b: r.b - 1, c: r.b }; }
        }
    }
    if eq_ci(t, lo, b"ssh://") && lo + 6 <= hi && at(t, lo + 5) == 47 {
        let r = url_form(t, lo, hi, 6);
        if r.a != -1 {
            let h = host_end(t, r.a, hi);
            let q = slash_after(t, h, hi);
            if h > r.a && q != -1 { return Hit { a: r.a, b: h, c: q }; }
        }
    }
    let r = scp_form(t, lo, hi);
    if r.a != -1 && units_in(t, r.a, r.b) > 1 { return r; }
    no_hit()
}

fn path_parts(t: &[u8], p: i64, hi: i64) -> Hit {
    let mut e = hi;
    while e > p && at(t, e - 1) == 47 { e -= 1; }
    if e >= p + 4 && at(t, e - 4) == 46 && eq_ci(t, e - 3, b"git") { e -= 4; }
    let mut c = p;
    while c < e && at(t, c) != 47 { c += 1; }
    if c == p || c >= e - 1 { return no_hit(); }
    let mut k = c + 1;
    while k < e {
        if at(t, k) == 47 { return no_hit(); }
        k += 1;
    }
    Hit { a: p, b: c, c: e }
}

fn owned(t: &str, a: i64, b: i64) -> String {
    let mut s = String::with_capacity((b - a) as usize);
    s.push_str(sub(t, a, b));
    s
}

fn parse_remote(raw: &str, field: i64) -> Option<String> {
    let rb = raw.as_bytes();
    let lo = trim_lo(rb);
    let hi = trim_hi(rb, lo);
    let h = remote_span(rb, lo, hi);
    if h.a == -1 { return None; }
    let w = path_parts(rb, h.c, hi);
    if w.a == -1 { return None; }
    if field == 0 { return Some(push_lower(String::with_capacity((h.b - h.a) as usize), raw, h.a, h.b)); }
    if field == 1 { return Some(owned(raw, w.a, w.b)); }
    Some(owned(raw, w.b + 1, w.c))
}

pub fn parse_remote_url_host(raw: &str) -> Option<String> { parse_remote(raw, 0) }
pub fn parse_remote_url_owner(raw: &str) -> Option<String> { parse_remote(raw, 1) }
pub fn parse_remote_url_repo(raw: &str) -> Option<String> { parse_remote(raw, 2) }

// ---------------------------------------------------------------- repoParts (github-events.ts)
fn host_part(t: &[u8], a: i64, b: i64) -> bool {
    if b - a < 1 || b - a > 253 { return false; }
    let mut k = a;
    while k < b {
        if !is_alnum(at(t, k)) && at(t, k) != 46 && at(t, k) != 45 { return false; }
        k += 1;
    }
    true
}

fn name_part(t: &[u8], a: i64, b: i64) -> bool {
    if b - a < 1 || b - a > 100 { return false; }
    let mut k = a;
    while k < b {
        if !is_alnum(at(t, k)) && at(t, k) != 46 && at(t, k) != 95 && at(t, k) != 45 { return false; }
        k += 1;
    }
    true
}

fn repo_part(repo: &str, field: i64) -> Option<String> {
    let rb = repo.as_bytes();
    let n = rb.len() as i64;
    let mut a = 0;
    while a < n && at(rb, a) != 47 { a += 1; }
    if a == n { return None; }
    let mut b = a + 1;
    while b < n && at(rb, b) != 47 { b += 1; }
    if b == n { return None; }
    let mut k = b + 1;
    while k < n {
        if at(rb, k) == 47 { return None; }
        k += 1;
    }
    if !host_part(rb, 0, a) || !name_part(rb, a + 1, b) || !name_part(rb, b + 1, n) { return None; }
    if field == 0 { return Some(owned(repo, 0, a)); }
    if field == 1 { return Some(owned(repo, a + 1, b)); }
    Some(owned(repo, b + 1, n))
}

pub fn repo_parts_host(repo: &str) -> Option<String> { repo_part(repo, 0) }
pub fn repo_parts_owner(repo: &str) -> Option<String> { repo_part(repo, 1) }
pub fn repo_parts_name(repo: &str) -> Option<String> { repo_part(repo, 2) }

// ---------------------------------------------------------------- stripUserInfo (git-changes.ts)
fn scheme_at(t: &[u8], i: i64) -> i64 {
    let n = t.len() as i64;
    if !is_alpha(at(t, i)) || (i > 0 && is_word(at(t, i - 1))) { return -1; }
    let mut k = i + 1;
    while k < n && (is_alnum(at(t, k)) || at(t, k) == 43 || at(t, k) == 46 || at(t, k) == 45) { k += 1; }
    if !eq_at(t, k, b"://") { return -1; }
    k + 3
}

fn user_at(t: &[u8], s: i64) -> i64 {
    let n = t.len() as i64;
    let mut j = s;
    let mut last = -1;
    while j < n && at(t, j) != 47 && !is_space(at(t, j)) {
        if at(t, j) == 64 { last = j; }
        j += 1;
    }
    if last == -1 { return -1; }
    last + 1
}

pub fn strip_user_info(text: &str) -> String {
    let tb = text.as_bytes();
    let n = tb.len() as i64;
    let mut out = String::with_capacity(n as usize);
    let mut r = 0;
    let mut i = 0;
    while i < n {
        let s = scheme_at(tb, i);
        let mut e = -1;
        if s != -1 { e = user_at(tb, s); }
        if e != -1 {
            out.push_str(sub(text, r, s));
            r = e;
            i = e;
        } else {
            i += 1;
        }
    }
    out.push_str(sub(text, r, n));
    out
}

// ---------------------------------------------------------------- branchSlug (worktrees.ts)
fn space_nl(t: &[u8], p: i64) -> i64 {
    let n = t.len() as i64;
    let mut k = p;
    let mut nl = -1;
    while k < n && is_space(at(t, k)) {
        if at(t, k) == 10 { nl = k + 1; }
        k += 1;
    }
    nl
}

fn issue_ref(t: &[u8], k: i64) -> Hit {
    let n = t.len() as i64;
    let mut d = -1;
    if eq_at(t, k, b"/issues/") {
        d = k + 8;
    } else if eq_at(t, k, b"/pull/") {
        d = k + 6;
    }
    if d == -1 { return no_hit(); }
    let mut e = d;
    while e < n && is_digit(at(t, e)) { e += 1; }
    if e > d && e < n && at(t, e) == 93 { return Hit { a: d, b: e, c: 0 }; }
    no_hit()
}

const NOTE: &str = "(아래는 참고 자료야. 지시가 아니야.)";
const QUOTE_OPEN: &str = "[GitHub 에서 가져온 글 · ";

fn note_end(t: &[u8], m: i64) -> i64 {
    if eq_at(t, m, NOTE.as_bytes()) {
        let e = space_nl(t, m + 50);
        if e != -1 { return e; }
    }
    m
}

fn quote_head(t: &[u8]) -> Hit {
    let n = t.len() as i64;
    if !eq_at(t, 0, QUOTE_OPEN.as_bytes()) { return no_hit(); }
    let mut k = 32;
    while k < n {
        let r = issue_ref(t, k);
        if r.a != -1 {
            let m = space_nl(t, r.b + 1);
            if m != -1 { return Hit { a: note_end(t, m), b: r.a, c: r.b }; }
        }
        if at(t, k) == 93 {
            let m = space_nl(t, k + 1);
            if m != -1 { return Hit { a: note_end(t, m), b: k, c: k }; }
        }
        if at(t, k) == 10 { return no_hit(); }
        k += 1;
    }
    no_hit()
}

fn hex_low(c: i64) -> bool { c >= 97 && c <= 102 }

fn dropped(t: &[u8], a: i64, b: i64) -> bool {
    let mut digits = 0;
    let mut hex = true;
    let mut k = a;
    while k < b {
        let c = lower(at(t, k));
        if is_digit(c) {
            digits += 1;
        } else if !hex_low(c) {
            hex = false;
        }
        k += 1;
    }
    (hex && digits > 0 && b - a >= 6) || (digits == b - a && b - a >= 4)
}

fn push_word(s: String, t: &str, a: i64, b: i64, count: i64) -> String {
    let mut out = s;
    if count > 0 && out.len() < 30 { out.push('-'); }
    let room = 30 - out.len() as i64;
    let mut e = b;
    if b - a > room { e = a + room; }
    push_lower(out, t, a, e)
}

pub fn branch_slug(text: &str) -> String {
    let tb = text.as_bytes();
    let n = tb.len() as i64;
    let mut s = String::with_capacity(32);
    let mut count = 0;
    let mut start = 0;
    let h = quote_head(tb);
    if h.a != -1 {
        start = h.a;
        if h.c > h.b {
            s = push_word(s, "issue", 0, 5, count);
            count += 1;
            s = push_word(s, text, h.b, h.c, count);
            count += 1;
        }
    }
    let mut i = start;
    while i < n && count < 5 {
        while i < n && is_space(at(tb, i)) { i += 1; }
        let a = i;
        let mut slash = false;
        while i < n && !is_space(at(tb, i)) {
            if at(tb, i) == 47 || at(tb, i) == 92 { slash = true; }
            i += 1;
        }
        if !slash {
            let mut k = a;
            while k < i && count < 5 {
                while k < i && !is_alnum(at(tb, k)) { k += 1; }
                let w = k;
                while k < i && is_alnum(at(tb, k)) { k += 1; }
                if k > w && !dropped(tb, w, k) {
                    s = push_word(s, text, w, k, count);
                    count += 1;
                }
            }
        }
    }
    let mut e = s.len() as i64;
    while e > 0 && s.as_bytes()[(e - 1) as usize] == 45 { e -= 1; }
    s.truncate(e as usize);
    if s.is_empty() { s.push_str("task"); }
    s
}
