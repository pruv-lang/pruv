// LMAP-UH hand Rust: git failure verdicts of Lair 18e452470 src/backend/git-changes.ts (commitFailure, pushFailure,
// remoteFailureCode, gitFailure, gitProblem, chunked, chunkedPaths, decode, encodeLike, splitFields and the pure picks of
// readRepo / target / glance / countOne). Written first; root.pruv has the same functions, loops and branches.
// Bytes are walked as u8 with usize positions (LMAPHE-S1). JS `trim()` uses the exact JS white-space set.
// strip_user_info and its helpers (the block marked "copied") are bench/l3/gitremote/hand/gitremote.rs, unchanged
// except that `pub` is dropped (they are not entries here).
#![allow(dead_code)]

// ---------------------------------------------------------------- copied from bench/l3/gitremote (stripUserInfo)
fn at(t: &[u8], i: i64) -> i64 { t[i as usize] as i64 }
fn sub(t: &str, a: i64, b: i64) -> &str { &t[a as usize..b as usize] }
fn is_space(b: i64) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_alnum(b: i64) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_alpha(b: i64) -> bool { (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_word(b: i64) -> bool { is_alnum(b) || b == 95 }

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

fn strip_user_info(text: &str) -> String {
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

// ---------------------------------------------------------------- types
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommitWhy { Timeout, NoIdentity, Gpg, Unmerged, IndexLock, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PushWhy { Timeout, Rejected, Auth, Network, Failed }
// GitFailureCode (shared/schedule-lists.ts GIT_FAILURE_CODES), in the Lair order
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Code { Auth, HostKey, Network, Timeout, RejectedNonFf, Dirty, Conflict, Diverged, NoUpstream, Detached, TargetChanged, OverwriteUntracked, Other }
pub struct CommitFail { pub why: CommitWhy, pub output: String }
pub struct PushFail { pub why: PushWhy, pub output: String, pub terminal: String }
pub struct GitFail { pub code: Code, pub output: String }
pub enum Problem { IndexLock, Dubious, Detail { line: String, message: String }, ExitCode { message: String } }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eol { Lf, Crlf, Mixed, NoEol }
pub struct QuickRepo { pub top: String, pub oid: String, pub branch: Option<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathCheck { Invalid, Outside, Inside }
struct Breaks { crlf: usize, lf: usize, cr: usize }

// ---------------------------------------------------------------- JS trim: copied from bench/l3/ccsettings (unchanged)
// JS trim byte table from acctname (LMAPRB-P2).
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

// String.prototype.trim()
fn trimmed(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut lo = 0;
    let mut hi = bytes.len();
    while lo < hi {
        let width = space_at(bytes, lo, hi);
        if width == 0 { break; }
        lo += width;
    }
    while lo < hi {
        let width = space_before(bytes, lo, hi);
        if width == 0 { break; }
        hi -= width;
    }
    &text[lo..hi]
}

// ---------------------------------------------------------------- byte helpers
// `lit` (lower-case ASCII) occurs in t, ASCII case-insensitive (JS `/i` without `u` folds no non-ASCII letter to ASCII)
fn has_ci(t: &[u8], lit: &[u8]) -> bool {
    t.windows(lit.len()).any(|w| w.eq_ignore_ascii_case(lit))
}

// `lit` occurs in t exactly
fn has(t: &[u8], lit: &[u8]) -> bool {
    t.windows(lit.len()).any(|w| w == lit)
}

fn word_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }

// /\b40[13]\b/
fn has_401_403(t: &[u8]) -> bool {
    let n = t.len();
    let mut i = 0;
    while i + 3 <= n {
        if t[i] == b'4' && t[i + 1] == b'0' && (t[i + 2] == b'1' || t[i + 2] == b'3')
            && (i == 0 || !word_byte(t[i - 1])) && (i + 3 == n || !word_byte(t[i + 3])) {
            return true;
        }
        i += 1;
    }
    false
}

// UTF-16 units of the char whose UTF-8 lead byte is b
fn lead_units(b: u8) -> usize { if b >= 0xF0 { 2 } else { 1 } }
fn is_cont(b: u8) -> bool { b >= 0x80 && b < 0xC0 }

// UTF-16 length of t[..n]
fn units_of(t: &[u8], n: usize) -> usize {
    let mut u = 0;
    for &b in &t[..n] {
        if !is_cont(b) { u += lead_units(b); }
    }
    u
}

// end of the longest char prefix of t[..end] within `max` UTF-16 units (`slice(0, max)`, a split pair dropped: KD-2)
fn head_end(t: &[u8], end: usize, max: usize) -> usize {
    let mut i = 0;
    let mut u = 0;
    while i < end {
        let w = lead_units(t[i]);
        if u + w > max { break; }
        u += w;
        i += 1;
        while i < end && is_cont(t[i]) { i += 1; }
    }
    i
}

// start of the longest char suffix of t within `max` UTF-16 units (`slice(-max)`, a split pair dropped: KD-2)
fn tail_start(t: &[u8], max: usize) -> usize {
    let mut i = t.len();
    let mut u = 0;
    while i > 0 {
        let mut j = i - 1;
        while j > 0 && is_cont(t[j]) { j -= 1; }
        let w = lead_units(t[j]);
        if u + w > max { break; }
        u += w;
        i = j;
    }
    i
}

// ---------------------------------------------------------------- commitFailure / pushFailure / remoteFailureCode
pub fn commit_failure(timed_out: bool, stderr: &str) -> CommitFail {
    let output = trimmed(stderr);
    let t = output.as_bytes();
    let why = if timed_out {
        CommitWhy::Timeout
    } else if has_ci(t, b"please tell me who you are") || has_ci(t, b"author identity unknown") || has_ci(t, b"empty ident") {
        CommitWhy::NoIdentity
    } else if has_ci(t, b"gpg failed") || has_ci(t, b"failed to sign") || has_ci(t, b"error: cannot run gpg") {
        CommitWhy::Gpg
    } else if has_ci(t, b"unmerged files") || has_ci(t, b"committing is not possible") {
        CommitWhy::Unmerged
    } else if has(t, b"index.lock") {
        CommitWhy::IndexLock
    } else {
        CommitWhy::Failed
    };
    CommitFail { why, output: output.to_string() }
}

fn rejected(t: &[u8]) -> bool {
    has_ci(t, b"[rejected]") || has_ci(t, b"non-fast-forward") || has_ci(t, b"fetch first") || has_ci(t, b"updates were rejected")
}

fn auth_common(t: &[u8]) -> bool {
    has_ci(t, b"permission denied") || has_ci(t, b"authentication failed") || has_ci(t, b"could not read username")
        || has_ci(t, b"could not read password") || has_ci(t, b"terminal prompts disabled")
}

fn network_common(t: &[u8]) -> bool {
    has_ci(t, b"could not resolve host") || has_ci(t, b"unable to access") || has_ci(t, b"connection refused")
        || has_ci(t, b"connection timed out")
}

pub fn push_failure(timed_out: bool, stderr: &str, command: &str) -> PushFail {
    let output = trimmed(stderr);
    let t = output.as_bytes();
    let why = if timed_out {
        PushWhy::Timeout
    } else if rejected(t) {
        PushWhy::Rejected
    } else if auth_common(t) || has_ci(t, b"host key verification failed") || has_ci(t, b"publickey") || has(t, b"403") || has(t, b"401") {
        PushWhy::Auth
    } else if network_common(t) || has_ci(t, b"network is unreachable") || has_ci(t, b"could not read from remote repository") {
        PushWhy::Network
    } else {
        PushWhy::Failed
    };
    let terminal = if why == PushWhy::Rejected { "git pull".to_string() } else { command.to_string() };
    PushFail { why, output: output.to_string(), terminal }
}

pub fn remote_failure_code(timed_out: bool, stderr: &str) -> Code {
    let t = stderr.as_bytes();
    if timed_out {
        return Code::Timeout;
    }
    if has_ci(t, b"host key verification failed") || has_ci(t, b"remote host identification has changed") {
        return Code::HostKey;
    }
    if auth_common(t) || has_ci(t, b"publickey") || has_401_403(t) {
        return Code::Auth;
    }
    if rejected(t) {
        return Code::RejectedNonFf;
    }
    if network_common(t) || has_ci(t, b"connection reset") || has_ci(t, b"network is unreachable")
        || has_ci(t, b"could not read from remote repository") || has_ci(t, b"does not appear to be a git repository")
        || has_ci(t, b"unable to connect") {
        return Code::Network;
    }
    Code::Other
}

// ---------------------------------------------------------------- gitFailure / gitProblem
pub fn git_failure(code: Code, stderr: &str) -> GitFail {
    let stripped = strip_user_info(trimmed(stderr));
    let start = tail_start(stripped.as_bytes(), 2000);
    let output = if start == 0 { stripped } else { stripped[start..].to_string() };
    GitFail { code, output }
}

pub fn git_problem(code: i64, stderr: &str, action: &str) -> Problem {
    let text = trimmed(stderr);
    let t = text.as_bytes();
    if has(t, b"index.lock") {
        return Problem::IndexLock;
    }
    if has_ci(t, b"dubious ownership") {
        return Problem::Dubious;
    }
    let mut message = String::with_capacity(action.len() + 64);
    message.push_str(action);
    message.push_str("하지 못했어. Git: ");
    if t.is_empty() {
        message.push_str("종료 코드 ");
        message.push_str(&code.to_string());
        return Problem::ExitCode { message };
    }
    // the text is trimmed, so its first line is not blank (the `find(item => item.trim())` pick)
    let mut end = 0;
    while end < t.len() && t[end] != b'\n' { end += 1; }
    let line = &text[..head_end(t, end, 300)];
    message.push_str(line);
    Problem::Detail { line: line.to_string(), message }
}

// ---------------------------------------------------------------- chunked / chunkedPaths
pub fn chunked(weights: &[u64], size: usize, max_weight: u64) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut count = 0;
    let mut weight = 0;
    let mut i = 0;
    while i < weights.len() {
        let w = weights[i];
        if count > 0 && (count >= size || weight > max_weight || w > max_weight - weight) {
            ends.push(i);
            count = 0;
            weight = 0;
        }
        count += 1;
        weight += w;
        i += 1;
    }
    if count > 0 {
        ends.push(weights.len());
    }
    ends
}

pub fn chunked_paths(paths: &[String]) -> Vec<&[String]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut weight = 0;
    let mut i = 0;
    while i < paths.len() {
        let w = units_of(paths[i].as_bytes(), paths[i].len()) + 1;
        if i > start && (i - start >= 100 || weight > 20000 || w > 20000 - weight) {
            parts.push(&paths[start..i]);
            start = i;
            weight = 0;
        }
        weight += w;
        i += 1;
    }
    if paths.len() > start {
        parts.push(&paths[start..]);
    }
    parts
}

// ---------------------------------------------------------------- decode / encodeLike / countOne
// \r\n pairs, lone \n and lone \r in t[from..]
fn breaks(t: &[u8], from: usize) -> Breaks {
    let mut b = Breaks { crlf: 0, lf: 0, cr: 0 };
    let mut i = from;
    while i < t.len() {
        if t[i] == b'\r' {
            if i + 1 < t.len() && t[i + 1] == b'\n' {
                b.crlf += 1;
                i += 1;
            } else {
                b.cr += 1;
            }
        } else if t[i] == b'\n' {
            b.lf += 1;
        }
        i += 1;
    }
    b
}

// no NUL in the first 8000 bytes and valid UTF-8 (TextDecoder fatal)
fn is_text(bytes: &[u8]) -> bool {
    !bytes[..bytes.len().min(8000)].contains(&0) && std::str::from_utf8(bytes).is_ok()
}

pub fn decode_eol(bytes: &[u8]) -> Option<Eol> {
    if !is_text(bytes) {
        return None;
    }
    let b = breaks(bytes, 0);
    if b.cr > 0 || (b.crlf > 0 && b.lf > 0) {
        return Some(Eol::Mixed);
    }
    if b.crlf > 0 {
        return Some(Eol::Crlf);
    }
    if b.lf > 0 {
        return Some(Eol::Lf);
    }
    Some(Eol::NoEol)
}

fn has_bom(bytes: &[u8]) -> bool { bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF }

pub fn encode_like(before: &[u8], text: &str) -> Vec<u8> {
    let crlf = decode_eol(before) == Some(Eol::Crlf);
    let t = text.as_bytes();
    let bom: &[u8] = if has_bom(before) { &[0xEF, 0xBB, 0xBF] } else { &[] };
    if !crlf {
        let mut out = Vec::with_capacity(bom.len() + t.len());
        out.extend_from_slice(bom);
        out.extend_from_slice(t);
        return out;
    }
    let mut lone = 0;
    let mut k = 0;
    while k < t.len() {
        if t[k] == b'\n' && (k == 0 || t[k - 1] != b'\r') { lone += 1; }
        k += 1;
    }
    let mut out = Vec::with_capacity(bom.len() + t.len() + lone);
    out.extend_from_slice(bom);
    let mut run = 0;
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'\n' && (i == 0 || t[i - 1] != b'\r') {
            out.extend_from_slice(&t[run..i]);
            out.push(b'\r');
            run = i;
        }
        i += 1;
    }
    out.extend_from_slice(&t[run..]);
    out
}

// countOne: lines of a small untracked file (`split(/\r\n|\r|\n/).length` less a final break), None when binary
pub fn text_lines(bytes: &[u8]) -> Option<usize> {
    if !is_text(bytes) {
        return None;
    }
    let from = if has_bom(bytes) { 3 } else { 0 };
    if from == bytes.len() {
        return Some(0);
    }
    let b = breaks(bytes, from);
    let last = bytes[bytes.len() - 1];
    let closed = if last == b'\n' || last == b'\r' { 1 } else { 0 };
    Some(b.crlf + b.lf + b.cr + 1 - closed)
}

// ---------------------------------------------------------------- splitFields
pub fn split_fields(line: &str, count: usize) -> Vec<&str> {
    let t = line.as_bytes();
    let mut fields = Vec::new();
    let mut start = 0;
    let mut k = 1;
    while k < count {
        let mut at = start;
        while at < t.len() && t[at] != b' ' { at += 1; }
        if at == t.len() { break; }
        fields.push(&line[start..at]);
        start = at + 1;
        k += 1;
    }
    fields.push(&line[start..]);
    fields
}

// ---------------------------------------------------------------- readRepo quick path / target / glance
fn line_end(t: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < t.len() && t[i] != b'\n' { i += 1; }
    i
}

fn is_oid(t: &[u8]) -> bool {
    t.len() >= 40 && t.len() <= 64 && t.iter().all(|&b| b.is_ascii_digit() || (b >= b'a' && b <= b'f'))
}

pub fn quick_repo(code: i64, stdout: &str) -> Option<QuickRepo> {
    if code != 0 {
        return None;
    }
    let t = stdout.as_bytes();
    let e0 = line_end(t, 0);
    if e0 == t.len() { return None; }
    let e1 = line_end(t, e0 + 1);
    if e1 == t.len() { return None; }
    let e2 = line_end(t, e1 + 1);
    if e2 == t.len() { return None; }
    let e3 = line_end(t, e2 + 1);
    if e3 + 1 != t.len() { return None; }
    let (top, inside, oid, head) = (&stdout[..e0], &t[e0 + 1..e1], &t[e1 + 1..e2], &stdout[e2 + 1..e3]);
    if top.is_empty() || inside != b"true" || !is_oid(oid) {
        return None;
    }
    let branch = if head == "HEAD" {
        None
    } else if head.len() >= 11 && &head.as_bytes()[..11] == b"refs/heads/" {
        if head.len() == 11 { None } else { Some(head[11..].to_string()) }
    } else {
        return None;
    };
    Some(QuickRepo { top: top.to_string(), oid: stdout[e1 + 1..e2].to_string(), branch })
}

fn bad_part(t: &[u8], a: usize, b: usize) -> bool {
    b == a || (b - a == 1 && t[a] == b'.') || (b - a == 2 && t[a] == b'.' && t[a + 1] == b'.')
}

pub fn target_path(path: &str, folder_rel: &str) -> PathCheck {
    let t = path.as_bytes();
    let mut n = t.len();
    if n > 0 && t[n - 1] == b'/' { n -= 1; }
    if n == 0 || units_of(t, n) > 4096 {
        return PathCheck::Invalid;
    }
    let mut a = 0;
    let mut i = 0;
    while i <= n {
        if i == n || t[i] == b'/' {
            if bad_part(t, a, i) || (a == 0 && i == 4 && t[0..4].eq_ignore_ascii_case(b".git")) {
                return PathCheck::Invalid;
            }
            a = i + 1;
        } else if t[i] == 0 || t[i] == b'\\' {
            return PathCheck::Invalid;
        }
        i += 1;
    }
    let f = folder_rel.as_bytes();
    if !f.is_empty() && !(n == f.len() && &t[..n] == f) && !(n > f.len() && &t[..f.len()] == f && t[f.len()] == b'/') {
        return PathCheck::Outside;
    }
    PathCheck::Inside
}

// a JS line terminator (`.` does not match it) at t[i]
fn line_term(t: &[u8], i: usize) -> bool {
    t[i] == b'\n' || t[i] == b'\r' || (i + 3 <= t.len() && t[i] == 0xE2 && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9))
}

// /^# branch\.head (.+)$/ on the NUL record t[a..b]: true when it matches (the head is t[a + 14..b])
fn head_of(t: &[u8], a: usize, b: usize) -> bool {
    if b - a <= 14 || &t[a..a + 14] != b"# branch.head " {
        return false;
    }
    let mut i = a + 14;
    while i < b {
        if line_term(t, i) { return false; }
        i += 1;
    }
    true
}

// the head name raw[h..b], None for `(detached)`
fn head_name(raw: &str, h: usize, b: usize) -> Option<String> {
    if &raw[h..b] == "(detached)" {
        return None;
    }
    Some(raw[h..b].to_string())
}

pub fn glance_branch(raw: &str) -> Option<String> {
    let t = raw.as_bytes();
    let mut a = 0;
    let mut i = 0;
    while i < t.len() {
        if t[i] == 0 {
            if head_of(t, a, i) {
                return head_name(raw, a + 14, i);
            }
            a = i + 1;
        }
        i += 1;
    }
    if head_of(t, a, t.len()) {
        return head_name(raw, a + 14, t.len());
    }
    None
}
