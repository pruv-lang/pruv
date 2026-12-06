#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FailureKind { Missing, Old, NoAccess, LoggedOut, RateLimit, Other }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FailureStatus { NoAccess, LoggedOut, GhMissing, Error }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoginState { NoEntry, Success, EnvToken, BadState, UnspecifiedBadState }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CheckKind { CheckRun, StatusContext }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucket { Pass, Fail, Pending, Cancel, Skip, Unknown }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SummaryKind { Unknown, NoChecks, Fail, Pending, Cancel, Pass, SkipOnly }

pub struct Span {
    pub start: usize,
    pub end: usize,
}

pub struct ActionIds {
    pub run: Span,
    pub job: Option<Span>,
}

pub struct Remote {
    pub host: Span,
    pub owner: Span,
    pub repo: Span,
}

pub struct Summary {
    pub kind: SummaryKind,
    pub pass: i64,
    pub fail: i64,
    pub pending: i64,
    pub cancel: i64,
    pub skip: i64,
    pub unknown: i64,
}

fn at(t: &str, p: usize, word: &str, ci: bool) -> bool {
    if p > t.len() || word.len() > t.len() - p {
        return false;
    }
    let bytes = &t.as_bytes()[p..p + word.len()];
    if ci {
        bytes.eq_ignore_ascii_case(word.as_bytes())
    } else {
        bytes == word.as_bytes()
    }
}

fn has(t: &str, group: FailureKind) -> bool {
    let mut i: usize = 0;
    while i < t.len() {
        if group == FailureKind::Old && at(t, i, "unknown flag", true) { return true; }
        if group == FailureKind::RateLimit && (at(t, i, "api rate limit", true) ||
            at(t, i, "secondary rate limit", true) || at(t, i, "abuse detection", true)) { return true; }
        if group == FailureKind::LoggedOut && (at(t, i, "http 401", true) || at(t, i, "bad credentials", true) ||
            at(t, i, "gh auth login", true) || at(t, i, "not logged in", true) ||
            at(t, i, "authentication required", true) || at(t, i, "requires authentication", true)) { return true; }
        if group == FailureKind::NoAccess && (at(t, i, "http 403", true) || at(t, i, "http 404", true) ||
            at(t, i, "could not resolve to a repository", true) || at(t, i, "not found", true) ||
            at(t, i, "resource not accessible", true)) { return true; }
        i += 1;
    }
    return false;
}

fn eq(t: &str, word: &str) -> bool {
    t.eq_ignore_ascii_case(word)
}

pub fn classify(t: &str) -> FailureKind {
    if has(t, FailureKind::Old) { return FailureKind::Old; }
    if has(t, FailureKind::RateLimit) { return FailureKind::RateLimit; }
    if has(t, FailureKind::LoggedOut) { return FailureKind::LoggedOut; }
    if has(t, FailureKind::NoAccess) { return FailureKind::NoAccess; }
    FailureKind::Other
}

fn digit(b: u8) -> bool { b.is_ascii_digit() }

fn digits(t: &str, p: usize) -> usize {
    let mut e: usize = p;
    while e < t.len() && digit(t.as_bytes()[e]) {
        e += 1;
    }
    return e;
}

pub fn rate_limit_at(t: &str) -> Option<Span> {
    let n: usize = t.len();
    let mut i: usize = 0;
    while n - i >= 12 {
        if digit(t.as_bytes()[i]) && digit(t.as_bytes()[i + 1]) && digit(t.as_bytes()[i + 2]) &&
            digit(t.as_bytes()[i + 3]) && t.as_bytes()[i + 4] == 45 &&
            digit(t.as_bytes()[i + 5]) && digit(t.as_bytes()[i + 6]) && t.as_bytes()[i + 7] == 45 &&
            digit(t.as_bytes()[i + 8]) && digit(t.as_bytes()[i + 9]) && t.as_bytes()[i + 10] == 84 {
            let mut e: usize = i + 11;
            while e < n && (digit(t.as_bytes()[e]) || t.as_bytes()[e] == 58 || t.as_bytes()[e] == 46) {
                e += 1;
            }
            if e > i + 11 {
                if e < n && t.as_bytes()[e] == 90 {
                    e += 1;
                } else if n - e >= 5 && (t.as_bytes()[e] == 43 || t.as_bytes()[e] == 45) &&
                    digit(t.as_bytes()[e + 1]) && digit(t.as_bytes()[e + 2]) {
                    let mut m = e + 3;
                    if t.as_bytes()[m] == 58 { m += 1; }
                    if n - m >= 2 && digit(t.as_bytes()[m]) && digit(t.as_bytes()[m + 1]) { e = m + 2; }
                }
                return Some(Span { start: i, end: e });
            }
        }
        i += 1;
    }
    None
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
        lo += width;
    }
    return lo;
}

fn trim_end(t: &str, lo: usize) -> usize {
    let mut hi: usize = t.len();
    while lo < hi {
        let mut p: usize = hi - 1;
        while p > lo && t.as_bytes()[p] >= 128 && t.as_bytes()[p] <= 191 {
            p -= 1;
        }
        if space(t, p) != hi - p { return hi; }
        hi = p;
    }
    return hi;
}

fn user_end(t: &str, lo: usize, hi: usize) -> usize {
    let mut i: usize = lo;
    while i < hi && t.as_bytes()[i] != 64 && t.as_bytes()[i] != 47 && space(t, i) == 0 {
        i += 1;
    }
    if i > lo && i < hi && t.as_bytes()[i] == 64 { return i + 1; }
    return lo;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RemoteMode { Scp, Http, Ssh }

struct RemotePath { host_end: usize, path_start: usize }

fn remote_path(t: &str, lo: usize, hi: usize, mode: RemoteMode) -> Option<RemotePath> {
    let mut h: usize = lo;
    while h < hi && t.as_bytes()[h] != 47 && t.as_bytes()[h] != 58 && space(t, h) == 0 {
        h += 1;
    }
    if h == lo || h == hi { return None; }
    let mut sep: usize = h;
    if mode == RemoteMode::Scp {
        if t.as_bytes()[sep] != 58 { return None; }
    } else {
        if t.as_bytes()[sep] == 58 {
            sep = digits(t, h + 1);
            if sep == h + 1 { return None; }
        }
        if sep >= hi || t.as_bytes()[sep] != 47 { return None; }
    }
    let path: usize = sep + 1;
    if path >= hi || (mode == RemoteMode::Scp && t.as_bytes()[path] == 47) { return None; }
    let mut i: usize = path;
    while i < hi {
        let c: u8 = t.as_bytes()[i];
        if (mode == RemoteMode::Scp && (c == 58 || space(t, i) != 0)) ||
            (mode != RemoteMode::Scp && (c == 10 || c == 13 ||
                (hi - i >= 3 && c == 226 && t.as_bytes()[i + 1] == 128 &&
                    (t.as_bytes()[i + 2] == 168 || t.as_bytes()[i + 2] == 169)))) {
            return None;
        }
        i += 1;
    }
    if mode == RemoteMode::Http { h = sep; }
    Some(RemotePath { host_end: h, path_start: path })
}

pub fn parse_remote_url(t: &str) -> Option<Remote> {
    let lo: usize = trim_start(t);
    let hi: usize = trim_end(t, lo);
    let mut mode = RemoteMode::Scp;
    let mut base: usize = lo;
    if at(t, lo, "https://", true) { mode = RemoteMode::Http; base = lo + 8; }
    else if at(t, lo, "http://", true) { mode = RemoteMode::Http; base = lo + 7; }
    else if at(t, lo, "ssh://", true) { mode = RemoteMode::Ssh; base = lo + 6; }
    if base > hi { return None; }
    let mut host: usize = user_end(t, base, hi);
    let mut path = remote_path(t, host, hi, mode);
    if path.is_none() && host != base {
        host = base;
        path = remote_path(t, host, hi, mode);
    }
    let path = path?;
    let p = path.path_start;
    if mode == RemoteMode::Scp && t.as_bytes()[host] < 240 {
        let mut next: usize = host + 1;
        while next < path.host_end && t.as_bytes()[next] >= 128 && t.as_bytes()[next] <= 191 {
            next += 1;
        }
        if next == path.host_end { return None; }
    }
    let mut e: usize = hi;
    while e > p && t.as_bytes()[e - 1] == 47 { e -= 1; }
    if e - p >= 4 && at(t, e - 4, ".git", true) { e -= 4; }
    let mut slash: usize = p;
    while slash < e && t.as_bytes()[slash] != 47 { slash += 1; }
    if slash == p || slash >= e || e - slash <= 1 { return None; }
    let mut i: usize = slash + 1;
    while i < e {
        if t.as_bytes()[i] == 47 { return None; }
        i += 1;
    }
    Some(Remote {
        host: Span { start: host, end: path.host_end },
        owner: Span { start: p, end: slash },
        repo: Span { start: slash + 1, end: e },
    })
}

pub fn host_login(present: bool, state: &str, source: &str) -> LoginState {
    if !present { return LoginState::NoEntry; }
    if state == "success" { return LoginState::Success; }
    if matches!(source, "GH_TOKEN" | "GITHUB_TOKEN" | "GH_ENTERPRISE_TOKEN" | "GITHUB_ENTERPRISE_TOKEN") {
        return LoginState::EnvToken;
    }
    if state.is_empty() { LoginState::UnspecifiedBadState } else { LoginState::BadState }
}

pub fn failure_status(kind: FailureKind) -> FailureStatus {
    match kind {
        FailureKind::NoAccess => FailureStatus::NoAccess,
        FailureKind::LoggedOut => FailureStatus::LoggedOut,
        FailureKind::Missing => FailureStatus::GhMissing,
        FailureKind::Old | FailureKind::RateLimit | FailureKind::Other => FailureStatus::Error,
    }
}

pub fn interpret_kind(object: bool, type_name: &str) -> Option<CheckKind> {
    if !object { return None; }
    match type_name {
        "CheckRun" => Some(CheckKind::CheckRun),
        "StatusContext" => Some(CheckKind::StatusContext),
        _ => None,
    }
}

pub fn action_ids(url: &str) -> Option<ActionIds> {
    let n: usize = url.len();
    if !at(url, 0, "https://", false) { return None; }
    let mut p: usize = 8;
    for _ in 0..3 {
        let start: usize = p;
        while p < n && url.as_bytes()[p] != 47 { p += 1; }
        if p == start || p == n { return None; }
        p += 1;
    }
    if !at(url, p, "actions/runs/", false) { return None; }
    let run: usize = p + 13;
    let end: usize = digits(url, run);
    if run == end { return None; }
    let job = if at(url, end, "/job/", false) {
        let start = end + 5;
        let end = digits(url, start);
        (start != end).then_some(Span { start, end })
    } else {
        None
    };
    Some(ActionIds { run: Span { start: run, end }, job })
}

pub fn check_bucket(kind: CheckKind, status: &str, conclusion: &str, state: &str) -> Bucket {
    if kind == CheckKind::CheckRun {
        if !eq(status, "completed") { return Bucket::Pending; }
        if eq(conclusion, "success") { return Bucket::Pass; }
        if eq(conclusion, "failure") || eq(conclusion, "timed_out") ||
            eq(conclusion, "startup_failure") || eq(conclusion, "action_required") { return Bucket::Fail; }
        if eq(conclusion, "cancelled") { return Bucket::Cancel; }
        if eq(conclusion, "skipped") || eq(conclusion, "neutral") { return Bucket::Skip; }
    } else {
        if eq(state, "success") { return Bucket::Pass; }
        if eq(state, "failure") || eq(state, "error") { return Bucket::Fail; }
        if eq(state, "pending") || eq(state, "expected") { return Bucket::Pending; }
    }
    Bucket::Unknown
}

pub fn summarize_checks(buckets: Option<&[Bucket]>) -> Summary {
    let mut summary = Summary {
        kind: SummaryKind::Unknown,
        pass: 0,
        fail: 0,
        pending: 0,
        cancel: 0,
        skip: 0,
        unknown: 0,
    };
    let Some(buckets) = buckets else {
        return summary;
    };
    for bucket in buckets {
        match bucket {
            Bucket::Pass => summary.pass += 1,
            Bucket::Fail => summary.fail += 1,
            Bucket::Pending => summary.pending += 1,
            Bucket::Cancel => summary.cancel += 1,
            Bucket::Skip => summary.skip += 1,
            Bucket::Unknown => summary.unknown += 1,
        }
    }
    summary.kind = if buckets.is_empty() {
        SummaryKind::NoChecks
    } else if summary.fail > 0 {
        SummaryKind::Fail
    } else if summary.pending > 0 {
        SummaryKind::Pending
    } else if summary.cancel > 0 {
        SummaryKind::Cancel
    } else if summary.unknown > 0 {
        SummaryKind::Unknown
    } else if summary.pass > 0 {
        SummaryKind::Pass
    } else {
        SummaryKind::SkipOnly
    };
    summary
}
