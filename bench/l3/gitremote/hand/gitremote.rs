// LMAP-ACV hand Rust (written first): git remote names of Lair dc75b4738 (src/backend/github.ts parseRemoteUrl,
// classify + reasonText; src/backend/github-events.ts repoParts + NAME_PART; src/backend/git-changes.ts stripUserInfo;
// src/backend/worktrees.ts branchSlug + QUOTE_HEAD). root.pruv has the same types, functions, loops and branches.
// Bytes are u8, positions usize. Trim, `\s` and case mapping are ASCII (KD-1); NFKD is not applied (LG-19, KD-4).
#![allow(dead_code)]

// ---------------------------------------------------------------- byte classes
pub fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
pub fn is_alnum(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_alpha(b: u8) -> bool { (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_word(b: u8) -> bool { is_alnum(b) || b == 95 }
fn lower(b: u8) -> u8 { if is_upper(b) { return b + 32; } b }
// used by the contracts of root.pruv
pub fn lower_is(a: u8, b: u8) -> bool { (is_upper(a) && b == a + 32) || (!is_upper(a) && b == a) }
fn units(b: u8) -> usize {
    if b < 128 || (b >= 192 && b < 240) { return 1; }
    if b >= 240 { return 2; }
    0
}

// ---------------------------------------------------------------- shared helpers
fn trim_lo(t: &str) -> usize {
    let tb = t.as_bytes();
    let n = tb.len();
    let mut lo = 0;
    while lo < n && is_space(tb[lo]) { lo += 1; }
    lo
}

fn trim_hi(t: &str, lo: usize) -> usize {
    let tb = t.as_bytes();
    let mut hi = tb.len();
    while hi > lo && is_space(tb[hi - 1]) { hi -= 1; }
    hi
}

fn eq_ci(t: &str, i: usize, lit: &str) -> bool {
    let (tb, lb) = (t.as_bytes(), lit.as_bytes());
    let m = lb.len();
    if i + m > tb.len() { return false; }
    let mut k = 0;
    while k < m {
        if lower(tb[i + k]) != lb[k] { return false; }
        k += 1;
    }
    true
}

fn eq_at(t: &str, i: usize, lit: &str) -> bool {
    let (tb, lb) = (t.as_bytes(), lit.as_bytes());
    let m = lb.len();
    if i + m > tb.len() { return false; }
    let mut k = 0;
    while k < m {
        if tb[i + k] != lb[k] { return false; }
        k += 1;
    }
    true
}

fn has_ci(t: &str, lit: &str) -> bool {
    let mut i = 0;
    while i + lit.len() <= t.len() {
        if eq_ci(t, i, lit) { return true; }
        i += 1;
    }
    false
}

fn line_term(t: &str, i: usize) -> usize {
    let tb = t.as_bytes();
    if tb[i] == 10 || tb[i] == 13 { return 1; }
    if i + 2 < tb.len() && tb[i] == 226 && tb[i + 1] == 128 && (tb[i + 2] == 168 || tb[i + 2] == 169) {
        return 3;
    }
    0
}

fn push_lower(s: String, t: &str, lo: usize, hi: usize) -> String {
    let tb = t.as_bytes();
    let mut out = s;
    let mut j = lo;
    while j < hi {
        if is_upper(tb[j]) {
            out.push(lower(tb[j]) as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(tb[j]) { j += 1; }
            out.push_str(&t[r..j]);
        }
    }
    out
}

// ---------------------------------------------------------------- reasonText / classify (github.ts)
fn blank(t: &str, a: usize, b: usize) -> bool {
    let tb = t.as_bytes();
    let mut k = a;
    while k < b {
        if !is_space(tb[k]) { return false; }
        k += 1;
    }
    true
}

fn cut_at(o: &str) -> usize {
    let ob = o.as_bytes();
    let n = ob.len();
    let mut u = 0;
    let mut k = 0;
    while k < n {
        let w = units(ob[k]);
        if w != 0 && u + w > 300 { return k; }
        u += w;
        k += 1;
    }
    k
}

pub fn reason_text(text: &str) -> String {
    let tb = text.as_bytes();
    let lo = trim_lo(text);
    let hi = trim_hi(text, lo);
    let mut out = String::with_capacity(hi - lo);
    let mut kept = 0;
    let mut a = lo;
    while a <= hi && kept < 3 {
        let mut b = a;
        while b < hi && tb[b] != 10 { b += 1; }
        if !blank(text, a, b) {
            if kept > 0 { out.push(' '); }
            out.push_str(&text[a..b]);
            kept += 1;
        }
        a = b + 1;
    }
    let k = cut_at(&out);
    out.truncate(k);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhKind { Missing, Old, NoAccess, LoggedOut, RateLimit, Other }

pub struct GhClass { pub kind: GhKind, pub reason: String }

fn stamp_at(t: &str, i: usize) -> Option<usize> {
    let tb = t.as_bytes();
    let n = tb.len();
    if i + 12 > n { return None; }
    let mut k = 0;
    while k < 10 {
        if k == 4 || k == 7 {
            if tb[i + k] != 45 { return None; }
        } else if !is_digit(tb[i + k]) {
            return None;
        }
        k += 1;
    }
    if tb[i + 10] != 84 { return None; }
    let mut e = i + 11;
    while e < n && (is_digit(tb[e]) || tb[e] == 58 || tb[e] == 46) { e += 1; }
    if e == i + 11 { return None; }
    if e < n && tb[e] == 90 { return Some(e + 1); }
    if e + 3 <= n && (tb[e] == 43 || tb[e] == 45) && is_digit(tb[e + 1]) && is_digit(tb[e + 2]) {
        let mut f = e + 3;
        if f < n && tb[f] == 58 { f += 1; }
        if f + 2 <= n && is_digit(tb[f]) && is_digit(tb[f + 1]) { return Some(f + 2); }
    }
    Some(e)
}

pub fn classify(text: &str) -> GhClass {
    let mut first = reason_text(text);
    if first.is_empty() { first.push_str("gh 가 실패했어."); }
    if has_ci(text, "unknown flag") { return GhClass { kind: GhKind::Old, reason: first }; }
    if has_ci(text, "api rate limit") || has_ci(text, "secondary rate limit") || has_ci(text, "abuse detection") {
        let mut reason = String::with_capacity(96);
        reason.push_str("GitHub 호출 한도에 걸렸어.");
        let n = text.len();
        let mut i = 0;
        let mut found = false;
        while i < n {
            match stamp_at(text, i) {
                Some(e) => {
                    reason.push(' ');
                    reason.push_str(&text[i..e]);
                    reason.push_str(" 뒤에 다시 해 볼 수 있어.");
                    found = true;
                    i = n;
                }
                None => {
                    i += 1;
                }
            }
        }
        if !found { reason.push_str(" 잠시 뒤에 다시 해 줘."); }
        return GhClass { kind: GhKind::RateLimit, reason };
    }
    if has_ci(text, "http 401") || has_ci(text, "bad credentials") || has_ci(text, "gh auth login") || has_ci(text, "not logged in")
        || has_ci(text, "authentication required") || has_ci(text, "requires authentication") {
        return GhClass { kind: GhKind::LoggedOut, reason: first };
    }
    if has_ci(text, "http 403") || has_ci(text, "http 404") || has_ci(text, "could not resolve to a repository")
        || has_ci(text, "not found") || has_ci(text, "resource not accessible") {
        return GhClass { kind: GhKind::NoAccess, reason: first };
    }
    GhClass { kind: GhKind::Other, reason: first }
}

// ---------------------------------------------------------------- parseRemoteUrl (github.ts)
pub struct Remote { pub host: String, pub owner: String, pub repo: String }
#[derive(Clone, Copy)]
struct UrlSpan { host: usize, path: usize }
#[derive(Clone, Copy)]
struct RemoteSpan { host: usize, host_end: usize, path: usize }
#[derive(Clone, Copy)]
struct PathParts { start: usize, owner_end: usize, repo_end: usize }

fn user_end(t: &str, p: usize, e: usize) -> usize {
    let tb = t.as_bytes();
    let mut k = p;
    while k < e && tb[k] != 64 && tb[k] != 47 && !is_space(tb[k]) { k += 1; }
    if k > p && k < e && tb[k] == 64 { return k + 1; }
    p
}

fn host_end(t: &str, p: usize, e: usize) -> usize {
    let tb = t.as_bytes();
    let mut k = p;
    while k < e && tb[k] != 47 && tb[k] != 58 && !is_space(tb[k]) { k += 1; }
    k
}

fn slash_after(t: &str, h: usize, e: usize) -> Option<usize> {
    let tb = t.as_bytes();
    let mut k = h;
    if k < e && tb[k] == 58 {
        let d = k + 1;
        k = d;
        while k < e && is_digit(tb[k]) { k += 1; }
        if k == d { return None; }
    }
    if k < e && tb[k] == 47 { return Some(k + 1); }
    None
}

fn dot_rest(t: &str, p: usize, e: usize) -> bool {
    if p >= e { return false; }
    let mut k = p;
    while k < e {
        if line_term(t, k) > 0 { return false; }
        k += 1;
    }
    true
}

fn url_at(t: &str, a: usize, hi: usize) -> Option<UrlSpan> {
    let h = host_end(t, a, hi);
    if h > a {
        match slash_after(t, h, hi) {
            Some(q) => {
                if dot_rest(t, q, hi) { return Some(UrlSpan { host: a, path: q }); }
            }
            None => {}
        }
    }
    None
}

fn url_form(t: &str, lo: usize, hi: usize, s: usize) -> Option<UrlSpan> {
    let p = lo + s;
    let a = user_end(t, p, hi);
    match url_at(t, a, hi) {
        Some(r) => return Some(r),
        None => {}
    }
    if a == p { return None; }
    url_at(t, p, hi)
}

fn scp_at(t: &str, a: usize, hi: usize) -> Option<RemoteSpan> {
    let tb = t.as_bytes();
    let h = host_end(t, a, hi);
    if h > a && h < hi && tb[h] == 58 {
        let q = h + 1;
        if q < hi && tb[q] != 47 && tb[q] != 58 && !is_space(tb[q]) {
            let mut k = q + 1;
            while k < hi && tb[k] != 58 && !is_space(tb[k]) { k += 1; }
            if k == hi { return Some(RemoteSpan { host: a, host_end: h, path: q }); }
        }
    }
    None
}

fn scp_form(t: &str, lo: usize, hi: usize) -> Option<RemoteSpan> {
    let a = user_end(t, lo, hi);
    match scp_at(t, a, hi) {
        Some(r) => return Some(r),
        None => {}
    }
    if a == lo { return None; }
    scp_at(t, lo, hi)
}

fn units_in(t: &str, a: usize, b: usize) -> usize {
    let tb = t.as_bytes();
    let mut u = 0;
    let mut k = a;
    while k < b {
        u += units(tb[k]);
        k += 1;
    }
    u
}

fn remote_span(t: &str, lo: usize, hi: usize) -> Option<RemoteSpan> {
    let tb = t.as_bytes();
    if eq_ci(t, lo, "http://") || eq_ci(t, lo, "https://") {
        let mut s = 7;
        if eq_ci(t, lo, "https://") { s = 8; }
        if lo + s <= hi && tb[lo + s - 1] == 47 {
            match url_form(t, lo, hi, s) {
                Some(r) => return Some(RemoteSpan { host: r.host, host_end: r.path - 1, path: r.path }),
                None => {}
            }
        }
    }
    if eq_ci(t, lo, "ssh://") && lo + 6 <= hi && tb[lo + 5] == 47 {
        match url_form(t, lo, hi, 6) {
            Some(r) => {
                let h = host_end(t, r.host, hi);
                match slash_after(t, h, hi) {
                    Some(q) => {
                        if h > r.host { return Some(RemoteSpan { host: r.host, host_end: h, path: q }); }
                    }
                    None => {}
                }
            }
            None => {}
        }
    }
    match scp_form(t, lo, hi) {
        Some(r) => {
            if units_in(t, r.host, r.host_end) > 1 { return Some(r); }
        }
        None => {}
    }
    None
}

fn path_parts(t: &str, p: usize, hi: usize) -> Option<PathParts> {
    let tb = t.as_bytes();
    let mut e = hi;
    while e > p && tb[e - 1] == 47 { e -= 1; }
    if e >= p + 4 && tb[e - 4] == 46 && eq_ci(t, e - 3, "git") { e -= 4; }
    let mut c = p;
    while c < e && tb[c] != 47 { c += 1; }
    if c == p || c + 1 >= e { return None; }
    let mut k = c + 1;
    while k < e {
        if tb[k] == 47 { return None; }
        k += 1;
    }
    Some(PathParts { start: p, owner_end: c, repo_end: e })
}

fn owned(t: &str, a: usize, b: usize) -> String {
    let mut s = String::with_capacity(b - a);
    s.push_str(&t[a..b]);
    s
}

pub fn parse_remote_url(raw: &str) -> Option<Remote> {
    let lo = trim_lo(raw);
    let hi = trim_hi(raw, lo);
    match remote_span(raw, lo, hi) {
        Some(h) => match path_parts(raw, h.path, hi) {
            Some(w) => Some(Remote {
                host: push_lower(String::with_capacity(h.host_end - h.host), raw, h.host, h.host_end),
                owner: owned(raw, w.start, w.owner_end),
                repo: owned(raw, w.owner_end + 1, w.repo_end),
            }),
            None => None,
        },
        None => None,
    }
}

// ---------------------------------------------------------------- repoParts (github-events.ts)
pub struct RepoParts { pub host: String, pub owner: String, pub name: String }

fn host_part(t: &str, a: usize, b: usize) -> bool {
    let tb = t.as_bytes();
    if b - a < 1 || b - a > 253 { return false; }
    let mut k = a;
    while k < b {
        if !is_alnum(tb[k]) && tb[k] != 46 && tb[k] != 45 { return false; }
        k += 1;
    }
    true
}

fn name_part(t: &str, a: usize, b: usize) -> bool {
    let tb = t.as_bytes();
    if b - a < 1 || b - a > 100 { return false; }
    let mut k = a;
    while k < b {
        if !is_alnum(tb[k]) && tb[k] != 46 && tb[k] != 95 && tb[k] != 45 { return false; }
        k += 1;
    }
    true
}

pub fn repo_parts(repo: &str) -> Option<RepoParts> {
    let rb = repo.as_bytes();
    let n = rb.len();
    let mut a = 0;
    while a < n && rb[a] != 47 { a += 1; }
    if a == n { return None; }
    let mut b = a + 1;
    while b < n && rb[b] != 47 { b += 1; }
    if b == n { return None; }
    let mut k = b + 1;
    while k < n {
        if rb[k] == 47 { return None; }
        k += 1;
    }
    if !host_part(repo, 0, a) || !name_part(repo, a + 1, b) || !name_part(repo, b + 1, n) { return None; }
    Some(RepoParts { host: owned(repo, 0, a), owner: owned(repo, a + 1, b), name: owned(repo, b + 1, n) })
}

// ---------------------------------------------------------------- stripUserInfo (git-changes.ts)
fn scheme_at(t: &str, i: usize) -> Option<usize> {
    let tb = t.as_bytes();
    let n = tb.len();
    if !is_alpha(tb[i]) || (i > 0 && is_word(tb[i - 1])) { return None; }
    let mut k = i + 1;
    while k < n && (is_alnum(tb[k]) || tb[k] == 43 || tb[k] == 46 || tb[k] == 45) { k += 1; }
    if !eq_at(t, k, "://") { return None; }
    Some(k + 3)
}

fn user_at(t: &str, s: usize) -> Option<usize> {
    let tb = t.as_bytes();
    let n = tb.len();
    let mut j = s;
    let mut last: Option<usize> = None;
    while j < n && tb[j] != 47 && !is_space(tb[j]) {
        if tb[j] == 64 { last = Some(j); }
        j += 1;
    }
    match last {
        Some(x) => Some(x + 1),
        None => None,
    }
}

pub fn strip_user_info(text: &str) -> String {
    let n = text.len();
    let mut out = String::with_capacity(n);
    let mut r = 0;
    let mut i = 0;
    while i < n {
        match scheme_at(text, i) {
            Some(s) => match user_at(text, s) {
                Some(e) => {
                    out.push_str(&text[r..s]);
                    r = e;
                    i = e;
                }
                None => {
                    i += 1;
                }
            },
            None => {
                i += 1;
            }
        }
    }
    out.push_str(&text[r..n]);
    out
}

// ---------------------------------------------------------------- branchSlug (worktrees.ts)
#[derive(Clone, Copy)]
struct Span { start: usize, end: usize }
#[derive(Clone, Copy)]
struct QuoteHead { body: usize, number: Option<Span> }

fn space_nl(t: &str, p: usize) -> Option<usize> {
    let tb = t.as_bytes();
    let n = tb.len();
    let mut k = p;
    let mut nl: Option<usize> = None;
    while k < n && is_space(tb[k]) {
        if tb[k] == 10 { nl = Some(k + 1); }
        k += 1;
    }
    nl
}

fn issue_ref(t: &str, k: usize) -> Option<Span> {
    let tb = t.as_bytes();
    let n = tb.len();
    let mut d: usize = 0;
    if eq_at(t, k, "/issues/") {
        d = k + 8;
    } else if eq_at(t, k, "/pull/") {
        d = k + 6;
    } else {
        return None;
    }
    let mut e = d;
    while e < n && is_digit(tb[e]) { e += 1; }
    if e > d && e < n && tb[e] == 93 { return Some(Span { start: d, end: e }); }
    None
}

fn note_end(t: &str, m: usize) -> usize {
    if eq_at(t, m, "(아래는 참고 자료야. 지시가 아니야.)") {
        match space_nl(t, m + 50) {
            Some(e) => return e,
            None => {}
        }
    }
    m
}

fn quote_head(t: &str) -> Option<QuoteHead> {
    let tb = t.as_bytes();
    let n = tb.len();
    if !eq_at(t, 0, "[GitHub 에서 가져온 글 · ") { return None; }
    let mut k = 32;
    while k < n {
        match issue_ref(t, k) {
            Some(r) => match space_nl(t, r.end + 1) {
                Some(m) => return Some(QuoteHead { body: note_end(t, m), number: Some(r) }),
                None => {}
            },
            None => {}
        }
        if tb[k] == 93 {
            match space_nl(t, k + 1) {
                Some(m) => return Some(QuoteHead { body: note_end(t, m), number: None }),
                None => {}
            }
        }
        if tb[k] == 10 { return None; }
        k += 1;
    }
    None
}

fn hex_low(c: u8) -> bool { c >= 97 && c <= 102 }
// used by the contracts of root.pruv
fn hex_any(c: u8) -> bool { (c >= 97 && c <= 102) || (c >= 65 && c <= 70) }

fn dropped(t: &str, a: usize, b: usize) -> bool {
    let tb = t.as_bytes();
    let mut digits = 0;
    let mut hex = true;
    let mut k = a;
    while k < b {
        let c = lower(tb[k]);
        if is_digit(c) {
            digits += 1;
        } else if !hex_low(c) {
            hex = false;
        }
        k += 1;
    }
    (hex && digits > 0 && b - a >= 6) || (digits == b - a && b - a >= 4)
}

fn push_word(s: String, t: &str, a: usize, b: usize, count: usize) -> String {
    let mut out = s;
    if count > 0 && out.len() < 30 { out.push('-'); }
    let room = 30 - out.len();
    let mut e = b;
    if b - a > room { e = a + room; }
    push_lower(out, t, a, e)
}

pub fn branch_slug(text: &str) -> String {
    let tb = text.as_bytes();
    let n = tb.len();
    let mut s = String::with_capacity(32);
    let mut count = 0;
    let mut start = 0;
    match quote_head(text) {
        Some(h) => {
            start = h.body;
            match h.number {
                Some(d) => {
                    s = push_word(s, "issue", 0, 5, count);
                    count += 1;
                    s = push_word(s, text, d.start, d.end, count);
                    count += 1;
                }
                None => {}
            }
        }
        None => {}
    }
    let mut i = start;
    while i < n && count < 5 {
        while i < n && is_space(tb[i]) { i += 1; }
        let a = i;
        let mut slash = false;
        while i < n && !is_space(tb[i]) {
            if tb[i] == 47 || tb[i] == 92 { slash = true; }
            i += 1;
        }
        if !slash {
            let mut k = a;
            while k < i && count < 5 {
                while k < i && !is_alnum(tb[k]) { k += 1; }
                let w = k;
                while k < i && is_alnum(tb[k]) { k += 1; }
                if k > w && !dropped(text, w, k) {
                    s = push_word(s, text, w, k, count);
                    count += 1;
                }
            }
        }
    }
    let mut e = s.len();
    while e > 0 && s.as_bytes()[e - 1] == 45 { e -= 1; }
    s.truncate(e);
    if s.is_empty() { s.push_str("task"); }
    s
}
