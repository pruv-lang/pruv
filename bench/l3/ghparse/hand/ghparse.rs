
pub struct Span { pub start: usize, pub end: usize }
pub struct ActionIds { pub run_start: usize, pub run_end: usize, pub job_start: usize, pub job_end: usize }

pub struct Remote {
    pub host_start: usize, pub host_end: usize,
    pub owner_start: usize, pub owner_end: usize,
    pub repo_start: usize, pub repo_end: usize,
}
pub struct Summary {
    pub code: i64, pub pass: i64, pub fail: i64, pub pending: i64,
    pub cancel: i64, pub skip: i64, pub unknown: i64,
}

fn fold(b: u8) -> u8 {
    if b >= 65 && b <= 90 { return b + 32; }
    return b;
}

fn at(t: &str, p: usize, word: &str, ci: bool) -> bool {
    if p > t.len() || word.len() > t.len() - p { return false; }
    let mut j: usize = 0;
    while j < word.len() {
        let b: u8 = t.as_bytes()[p + j];
        let w: u8 = word.as_bytes()[j];
        if (ci && fold(b) != fold(w)) || (!ci && b != w) { return false; }
        j = j + 1;
    }
    return true;
}

fn has(t: &str, group: i64) -> bool {
    let mut i: usize = 0;
    while i < t.len() {
        if group == 1 && at(t, i, "unknown flag", true) { return true; }
        if group == 4 && (at(t, i, "api rate limit", true) ||
            at(t, i, "secondary rate limit", true) || at(t, i, "abuse detection", true)) { return true; }
        if group == 3 && (at(t, i, "http 401", true) || at(t, i, "bad credentials", true) ||
            at(t, i, "gh auth login", true) || at(t, i, "not logged in", true) ||
            at(t, i, "authentication required", true) || at(t, i, "requires authentication", true)) { return true; }
        if group == 2 && (at(t, i, "http 403", true) || at(t, i, "http 404", true) ||
            at(t, i, "could not resolve to a repository", true) || at(t, i, "not found", true) ||
            at(t, i, "resource not accessible", true)) { return true; }
        i = i + 1;
    }
    return false;
}

fn eq(t: &str, word: &str) -> bool {
    return t.len() == word.len() && at(t, 0, word, true);
}

pub fn classify_code(t: &str) -> i64 {
    if has(t, 1) { return 1; }
    if has(t, 4) { return 4; }
    if has(t, 3) { return 3; }
    if has(t, 2) { return 2; }
    return 5;
}

fn digit(b: u8) -> bool { return b >= 48 && b <= 57; }

fn digits(t: &str, p: usize) -> usize {
    let mut e: usize = p;
    while e < t.len() && digit(t.as_bytes()[e]) {
        e = e + 1;
    }
    return e;
}

pub fn rate_limit_at(t: &str) -> Span {
    let n: usize = t.len();
    let mut i: usize = 0;
    while n - i >= 12 {
        if digit(t.as_bytes()[i]) && digit(t.as_bytes()[i + 1]) && digit(t.as_bytes()[i + 2]) &&
            digit(t.as_bytes()[i + 3]) && t.as_bytes()[i + 4] == 45 &&
            digit(t.as_bytes()[i + 5]) && digit(t.as_bytes()[i + 6]) && t.as_bytes()[i + 7] == 45 &&
            digit(t.as_bytes()[i + 8]) && digit(t.as_bytes()[i + 9]) && t.as_bytes()[i + 10] == 84 {
            let mut e: usize = i + 11;
            while e < n && (digit(t.as_bytes()[e]) || t.as_bytes()[e] == 58 || t.as_bytes()[e] == 46) {
                e = e + 1;
            }
            if e > i + 11 {
                if e < n && t.as_bytes()[e] == 90 {
                    e = e + 1;
                } else if n - e >= 5 && (t.as_bytes()[e] == 43 || t.as_bytes()[e] == 45) &&
                    digit(t.as_bytes()[e + 1]) && digit(t.as_bytes()[e + 2]) {
                    let mut m: usize = e + 3;
                    if t.as_bytes()[m] == 58 { m = m + 1; }
                    if n - m >= 2 && digit(t.as_bytes()[m]) && digit(t.as_bytes()[m + 1]) { e = m + 2; }
                }
                return Span { start: i, end: e };
            }
        }
        i = i + 1;
    }
    return Span { start: 0, end: 0 };
}

// ECMAScript whitespace widths at a UTF-8 byte position.
fn space(t: &str, p: usize) -> usize {
    let n: usize = t.len();
    if p >= n { return 0; }
    let a: u8 = t.as_bytes()[p];
    if a == 32 || (a >= 9 && a <= 13) { return 1; }
    if n - p >= 2 && a == 194 && t.as_bytes()[p + 1] == 160 { return 2; }
    if n - p < 3 { return 0; }
    let b: u8 = t.as_bytes()[p + 1];
    let c: u8 = t.as_bytes()[p + 2];
    if (a == 225 && b == 154 && c == 128) ||
        (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175)) ||
        (a == 226 && b == 129 && c == 159) || (a == 227 && b == 128 && c == 128) ||
        (a == 239 && b == 187 && c == 191) { return 3; }
    return 0;
}

fn trim_start(t: &str) -> usize {
    let mut lo: usize = 0;
    while lo < t.len() {
        let width: usize = space(t, lo);
        if width == 0 { return lo; }
        lo = lo + width;
    }
    return lo;
}

fn trim_end(t: &str, lo: usize) -> usize {
    let mut hi: usize = t.len();
    while lo < hi {
        let mut p: usize = hi - 1;
        while p > lo && t.as_bytes()[p] >= 128 && t.as_bytes()[p] <= 191 {
            p = p - 1;
        }
        if space(t, p) != hi - p { return hi; }
        hi = p;
    }
    return hi;
}

fn user_end(t: &str, lo: usize, hi: usize) -> usize {
    let mut i: usize = lo;
    while i < hi && t.as_bytes()[i] != 64 && t.as_bytes()[i] != 47 && space(t, i) == 0 {
        i = i + 1;
    }
    if i > lo && i < hi && t.as_bytes()[i] == 64 { return i + 1; }
    return lo;
}

// Modes 0/1/2 are SCP, HTTP(S), SSH. Preserve HTTP ports only.
fn remote_path(t: &str, lo: usize, hi: usize, mode: i64) -> Span {
    let mut h: usize = lo;
    while h < hi && t.as_bytes()[h] != 47 && t.as_bytes()[h] != 58 && space(t, h) == 0 {
        h = h + 1;
    }
    if h == lo || h == hi { return Span { start: 0, end: 0 }; }
    let mut sep: usize = h;
    if mode == 0 {
        if t.as_bytes()[sep] != 58 { return Span { start: 0, end: 0 }; }
    } else {
        if t.as_bytes()[sep] == 58 {
            sep = digits(t, h + 1);
            if sep == h + 1 { return Span { start: 0, end: 0 }; }
        }
        if sep >= hi || t.as_bytes()[sep] != 47 { return Span { start: 0, end: 0 }; }
    }
    let path: usize = sep + 1;
    if path >= hi || (mode == 0 && t.as_bytes()[path] == 47) { return Span { start: 0, end: 0 }; }
    let mut i: usize = path;
    while i < hi {
        let c: u8 = t.as_bytes()[i];
        if (mode == 0 && (c == 58 || space(t, i) != 0)) ||
            (mode != 0 && (c == 10 || c == 13 ||
                (hi - i >= 3 && c == 226 && t.as_bytes()[i + 1] == 128 &&
                    (t.as_bytes()[i + 2] == 168 || t.as_bytes()[i + 2] == 169)))) {
            return Span { start: 0, end: 0 };
        }
        i = i + 1;
    }
    if mode == 1 { h = sep; }
    return Span { start: h, end: path };
}

fn no_remote() -> Remote {
    return Remote { host_start: 0, host_end: 0, owner_start: 0, owner_end: 0, repo_start: 0, repo_end: 0 };
}

pub fn parse_remote_url(t: &str) -> Remote {
    let lo: usize = trim_start(t);
    let hi: usize = trim_end(t, lo);
    let mut mode: i64 = 0;
    let mut base: usize = lo;
    if at(t, lo, "https://", true) { mode = 1; base = lo + 8; }
    else if at(t, lo, "http://", true) { mode = 1; base = lo + 7; }
    else if at(t, lo, "ssh://", true) { mode = 2; base = lo + 6; }
    if base > hi { return no_remote(); }
    let mut host: usize = user_end(t, base, hi);
    let mut path: Span = remote_path(t, host, hi, mode);
    if path.end == 0 && host != base {
        host = base;
        path = remote_path(t, host, hi, mode);
    }
    let p: usize = path.end;
    if p == 0 { return no_remote(); }
    if mode == 0 && t.as_bytes()[host] < 240 {
        let mut next: usize = host + 1;
        while next < path.start && t.as_bytes()[next] >= 128 && t.as_bytes()[next] <= 191 {
            next = next + 1;
        }
        if next == path.start { return no_remote(); }
    }
    let mut e: usize = hi;
    while e > p && t.as_bytes()[e - 1] == 47 { e = e - 1; }
    if e - p >= 4 && at(t, e - 4, ".git", true) { e = e - 4; }
    let mut slash: usize = p;
    while slash < e && t.as_bytes()[slash] != 47 { slash = slash + 1; }
    if slash == p || slash >= e || e - slash <= 1 { return no_remote(); }
    let mut i: usize = slash + 1;
    while i < e {
        if t.as_bytes()[i] == 47 { return no_remote(); }
        i = i + 1;
    }
    return Remote { host_start: host, host_end: path.start,
        owner_start: p, owner_end: slash, repo_start: slash + 1, repo_end: e };
}

pub fn host_login_code(present: bool, state: &str, source: &str) -> i64 {
    if !present { return 0; }
    if state == "success" { return 1; }
    if source == "GH_TOKEN" || source == "GITHUB_TOKEN" ||
        source == "GH_ENTERPRISE_TOKEN" || source == "GITHUB_ENTERPRISE_TOKEN" { return 2; }
    if state.len() != 0 { return 3; }
    return 4;
}

pub fn failure_status_code(kind: i64) -> i64 {
    if kind == 2 { return 0; }
    if kind == 3 { return 1; }
    if kind == 0 { return 2; }
    return 3;
}

pub fn interpret_kind(object: bool, type_name: &str) -> i64 {
    if !object { return 0; }
    if type_name == "CheckRun" { return 1; }
    if type_name == "StatusContext" { return 2; }
    return 0;
}

pub fn action_ids(url: &str) -> ActionIds {
    let n: usize = url.len();
    if !at(url, 0, "https://", false) { return ActionIds { run_start: 0, run_end: 0, job_start: 0, job_end: 0 }; }
    let mut p: usize = 8;
    let mut segment: i64 = 0;
    while segment < 3 {
        let start: usize = p;
        while p < n && url.as_bytes()[p] != 47 { p = p + 1; }
        if p == start || p == n { return ActionIds { run_start: 0, run_end: 0, job_start: 0, job_end: 0 }; }
        p = p + 1;
        segment = segment + 1;
    }
    if !at(url, p, "actions/runs/", false) { return ActionIds { run_start: 0, run_end: 0, job_start: 0, job_end: 0 }; }
    let run: usize = p + 13;
    let end: usize = digits(url, run);
    if run == end { return ActionIds { run_start: 0, run_end: 0, job_start: 0, job_end: 0 }; }
    if at(url, end, "/job/", false) {
        let job: usize = end + 5;
        let last: usize = digits(url, job);
        if last != job {
            return ActionIds { run_start: run, run_end: end, job_start: job, job_end: last };
        }
    }
    return ActionIds { run_start: run, run_end: end, job_start: 0, job_end: 0 };
}

pub fn check_bucket(kind: i64, status: &str, conclusion: &str, state: &str) -> i64 {
    if kind == 1 {
        if !eq(status, "completed") { return 2; }
        if eq(conclusion, "success") { return 0; }
        if eq(conclusion, "failure") || eq(conclusion, "timed_out") ||
            eq(conclusion, "startup_failure") || eq(conclusion, "action_required") { return 1; }
        if eq(conclusion, "cancelled") { return 3; }
        if eq(conclusion, "skipped") || eq(conclusion, "neutral") { return 4; }
    } else {
        if eq(state, "success") { return 0; }
        if eq(state, "failure") || eq(state, "error") { return 1; }
        if eq(state, "pending") || eq(state, "expected") { return 2; }
    }
    return 5;
}

pub fn summarize_checks(buckets: &[i64], known: bool) -> Summary {
    let mut r: Summary = Summary { code: 0, pass: 0, fail: 0, pending: 0, cancel: 0, skip: 0, unknown: 0 };
    if !known { return r; }
    let mut i: usize = 0;
    while i < buckets.len() {
        let b: i64 = buckets[i];
        if b == 0 { r.pass = r.pass + 1; }
        else if b == 1 { r.fail = r.fail + 1; }
        else if b == 2 { r.pending = r.pending + 1; }
        else if b == 3 { r.cancel = r.cancel + 1; }
        else if b == 4 { r.skip = r.skip + 1; }
        else { r.unknown = r.unknown + 1; }
        i = i + 1;
    }
    if buckets.len() == 0 { r.code = 1; }
    else if r.fail > 0 { r.code = 2; }
    else if r.pending > 0 { r.code = 3; }
    else if r.cancel > 0 { r.code = 4; }
    else if r.unknown > 0 { r.code = 0; }
    else if r.pass > 0 { r.code = 5; }
    else { r.code = 6; }
    return r;
}
