// LMAP-VB: PR record change test, watch cadence and note, rate-limit stamp, create-input checks, check-event text,
// branch title, regex escape, latest stamp, registered-secret line mask and review cut from Lair eaaf5fab3
// src/backend/github.ts. Hand Rust first, same shape as root.pruv (bytes as u8 / usize).
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Open, Closed, Merged }
// GITHUB_CHECKS_SUMMARIES; `none` is Empty (None is reserved in Pruv).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Summary { Unknown, Empty, Fail, Pending, Cancel, Pass, SkipOnly }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucket { Pass, Fail, Pending, Cancel, Skip, Unknown }

#[derive(Clone, Debug)]
pub struct Snap { pub state: State, pub summary: Summary, pub head_oid: String, pub is_draft: bool, pub review: String }
#[derive(Clone, Debug)]
pub struct Check { pub name: String, pub run_id: Option<String>, pub job_id: Option<String>, pub bucket: Bucket }
#[derive(Clone, Debug)]
pub struct Entry { pub retry_at: Option<i64>, pub watch_until: Option<i64>, pub once: Option<i64> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note { Drop, Arm { until: i64 }, Clear, Keep }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CreateBad { Title, Body, Request, Session }
pub struct Cut { pub body: String, pub truncated: bool }
#[derive(Clone, Debug)]
pub struct Line { pub masked: String, pub whole: bool }
pub struct Masked { pub text: String, pub count: usize }

const WATCH_PENDING_MS: i64 = 60_000;
const WATCH_VIEWED_MS: i64 = 180_000;
const WATCH_VIEWED_WINDOW_MS: i64 = 300_000;
const WATCH_NEW_WORK_MS: i64 = 300_000;
const WATCH_RATE_PAUSE_MS: i64 = 600_000;
const REVIEW_TEXT_CHARS: usize = 4000;

// ---- prDiffers (:564-567)
pub fn pr_differs(before: Option<&Snap>, after: &Snap) -> bool {
    match before {
        None => true,
        Some(b) => b.state != after.state || b.summary != after.summary || b.head_oid != after.head_oid
            || b.is_draft != after.is_draft || b.review != after.review,
    }
}

// ---- isPending / jobIds (:531-532)
pub fn is_pending(checks: &[Check]) -> bool {
    for c in checks {
        if c.bucket == Bucket::Pending { return true; }
    }
    false
}

// watchNote's "new head OID or a job id the stored record did not have" (:670).
pub fn new_work(before: &Snap, after: &Snap, before_checks: &[Check], after_checks: &[Check]) -> bool {
    if before.head_oid != after.head_oid { return true; }
    let mut seen: HashSet<&str> = HashSet::new();
    for c in before_checks {
        if let Some(job) = &c.job_id {
            if !job.is_empty() { seen.insert(job.as_str()); }
        }
    }
    for c in after_checks {
        if let Some(job) = &c.job_id {
            if !job.is_empty() && !seen.contains(job.as_str()) { return true; }
        }
    }
    false
}

// ---- nextCheck (:650-662). `last` is Date.parse(lastCheckedAt) || 0, `viewed_at` the viewedAt entry of a non-empty folder.
pub fn next_check(state: State, checks: &[Check], last: i64, entry: &Entry, viewed_at: Option<i64>, now: i64, paused: i64) -> Option<i64> {
    if state != State::Open { return None; }
    let at: Option<i64> = match entry.retry_at {
        Some(retry) => Some(retry),
        None => {
            let mut cadence: Option<i64> = None;
            let watching = match entry.watch_until { Some(until) => now < until, None => false };
            if is_pending(checks) || watching {
                cadence = Some(last + WATCH_PENDING_MS);
            } else if let Some(viewed) = viewed_at {
                if viewed > now - WATCH_VIEWED_WINDOW_MS { cadence = Some(last + WATCH_VIEWED_MS); }
            }
            match (cadence, entry.once) {
                (Some(c), Some(o)) => Some(if o < c { o } else { c }),
                (Some(c), None) => Some(c),
                (None, Some(o)) => Some(o),
                (None, None) => None,
            }
        }
    };
    match at {
        Some(a) => Some(if a > paused { a } else { paused }),
        None => None,
    }
}

// ---- watchNote decisions (:665-673). `new_work` is false when there is no stored record.
pub fn watch_note(state: State, checks: &[Check], new_work: bool, watch_until: Option<i64>, now: i64) -> Note {
    if state != State::Open { return Note::Drop; }
    if new_work { return Note::Arm { until: now + WATCH_NEW_WORK_MS }; }
    if watch_until.is_some() && !is_pending(checks) && !checks.is_empty() { return Note::Clear; }
    Note::Keep
}

// ---- rateLimitPause (:710-714): /\d{4}-\d\d-\d\dT[\d:.]+(?:Z|[+-]\d\d:?\d\d)?/ , first match.
fn digit(b: &[u8], i: usize) -> bool { i < b.len() && b[i].is_ascii_digit() }

fn stamp_at(b: &[u8], i: usize) -> Option<usize> {
    if b.len() - i < 12 { return None; }
    if !(digit(b, i) && digit(b, i + 1) && digit(b, i + 2) && digit(b, i + 3) && b[i + 4] == b'-' && digit(b, i + 5) && digit(b, i + 6)
        && b[i + 7] == b'-' && digit(b, i + 8) && digit(b, i + 9) && b[i + 10] == b'T') { return None; }
    let mut j: usize = i + 11;
    while j < b.len() && (b[j].is_ascii_digit() || b[j] == b':' || b[j] == b'.') { j += 1; }
    if j == i + 11 { return None; }
    if j < b.len() && b[j] == b'Z' { return Some(j + 1); }
    if j < b.len() && (b[j] == b'+' || b[j] == b'-') && digit(b, j + 1) && digit(b, j + 2) {
        if digit(b, j + 3) && digit(b, j + 4) { return Some(j + 5); }
        if j + 3 < b.len() && b[j + 3] == b':' && digit(b, j + 4) && digit(b, j + 5) { return Some(j + 6); }
    }
    Some(j)
}

pub fn pause_stamp(reason: &str) -> Option<String> {
    let b: &[u8] = reason.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        if let Some(end) = stamp_at(b, i) { return Some(reason[i..end].to_string()); }
        i += 1;
    }
    None
}

// `at` is Date.parse of the stamp when it is finite.
pub fn rate_limit_pause(at: Option<i64>, now: i64) -> i64 {
    match at {
        Some(a) if a > now => a,
        _ => now + WATCH_RATE_PAUSE_MS,
    }
}

// ---- JS whitespace (String.prototype.trim), copied from actionpick / schedtext (wide = false).
fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}
fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    0
}
fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}
fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end);
        if width == 0 { break; }
        end -= width;
    }
    end
}
// UTF-16 units of text[lo..hi] above cap (copied from actionpick).
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}
// Byte length of the longest whole-char prefix of at most cap UTF-16 units (copied from actionpick; KD at an astral pair).
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

// ---- checkCreateInput (:1097-1104). `title` / `body` are None when not strings, `session_exists` None when no sessionId.
pub fn check_create(title: Option<&str>, body: Option<&str>, draft_ok: bool, session_exists: Option<bool>) -> Result<String, CreateBad> {
    let t: &str = title.unwrap_or("");
    let lo: usize = trim_start(t, 0, t.len());
    let hi: usize = trim_end(t, lo, t.len());
    if lo == hi || units_over(t, lo, hi, 256) { return Err(CreateBad::Title); }
    for &c in &t.as_bytes()[lo..hi] {
        if c == b'\r' || c == b'\n' || c == 0 { return Err(CreateBad::Title); }
    }
    match body {
        None => return Err(CreateBad::Body),
        Some(text) => {
            if units_over(text, 0, text.len(), 65536) { return Err(CreateBad::Body); }
            for &c in text.as_bytes() {
                if c == 0 { return Err(CreateBad::Body); }
            }
        }
    }
    if !draft_ok { return Err(CreateBad::Request); }
    if session_exists == Some(false) { return Err(CreateBad::Session); }
    Ok(t[lo..hi].to_string())
}

// ---- checkEventKey parts (:536-537): "name|runId|jobId|bucket" rows, sorted (bytes; KD: UTF-16 order), joined by '\n'.
fn bucket_name(b: Bucket) -> &'static str {
    match b { Bucket::Pass => "pass", Bucket::Fail => "fail", Bucket::Pending => "pending", Bucket::Cancel => "cancel", Bucket::Skip => "skip", Bucket::Unknown => "unknown" }
}
fn event_row(c: &Check) -> String {
    let run: &str = c.run_id.as_deref().unwrap_or("");
    let job: &str = c.job_id.as_deref().unwrap_or("");
    let bucket: &str = bucket_name(c.bucket);
    let mut row = String::with_capacity(c.name.len() + run.len() + job.len() + bucket.len() + 3);
    row.push_str(&c.name);
    row.push('|');
    row.push_str(run);
    row.push('|');
    row.push_str(job);
    row.push('|');
    row.push_str(bucket);
    row
}
pub fn event_parts(checks: &[Check]) -> String {
    let mut rows: Vec<String> = Vec::with_capacity(checks.len());
    let mut total: usize = 0;
    for c in checks {
        let row = event_row(c);
        total += row.len() + 1;
        rows.push(row);
    }
    rows.sort_by(|a, b| a.cmp(b));
    let mut out = String::with_capacity(total);
    for (i, row) in rows.iter().enumerate() {
        if i > 0 { out.push('\n'); }
        out.push_str(row);
    }
    out
}

// ---- branchTitle (:1028): last '/' part, [-_]+ runs to one space, JS trim.
fn dash(c: u8) -> bool { c == b'-' || c == b'_' }
pub fn branch_title(branch: &str) -> String {
    let b: &[u8] = branch.as_bytes();
    let n: usize = b.len();
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < n {
        if b[i] == b'/' { lo = i + 1; }
        i += 1;
    }
    // Trim the replaced text: a [-_] run becomes a space, so both ends skip spaces and dashes.
    loop {
        if lo < n && dash(b[lo]) { lo += 1; continue; }
        if lo < n {
            let w: usize = space_width(branch, lo);
            if w > 0 { lo += w; continue; }
        }
        break;
    }
    let mut hi: usize = n;
    while hi > lo {
        if dash(b[hi - 1]) { hi -= 1; continue; }
        let w: usize = space_before(branch, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    let mut out = String::with_capacity(hi - lo);
    let mut start: usize = lo;
    let mut j: usize = lo;
    while j < hi {
        if dash(b[j]) {
            out.push_str(&branch[start..j]);
            out.push(' ');
            j += 1;
            while j < hi && dash(b[j]) { j += 1; }
            start = j;
        } else {
            j += 1;
        }
    }
    out.push_str(&branch[start..hi]);
    out
}

// ---- escapeRe (:1106): a backslash before each of .*+?^${}()|[]\
fn special(c: u8) -> bool {
    matches!(c, b'.' | b'*' | b'+' | b'?' | b'^' | b'$' | b'{' | b'}' | b'(' | b')' | b'|' | b'[' | b']' | b'\\')
}
pub fn escape_re(value: &str) -> String {
    let b: &[u8] = value.as_bytes();
    let mut out = String::with_capacity(b.len() + 8);
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if special(b[i]) {
            out.push_str(&value[start..i]);
            out.push('\\');
            start = i;
        }
        i += 1;
    }
    out.push_str(&value[start..]);
    out
}

// ---- latest (:812): the greatest non-empty stamp (bytes; KD: UTF-16 order).
pub fn latest(stamps: &[String]) -> Option<String> {
    let mut best: Option<&str> = None;
    for s in stamps {
        if s.is_empty() { continue; }
        match best {
            Some(b) if s.as_str() <= b => {}
            _ => best = Some(s.as_str()),
        }
    }
    best.map(|s| s.to_string())
}

// ---- maskRegistered line pick (:1349-1360). `changed` is redactProviderKeys(text) !== text; lines[k] is the host's
// redactProviderKeys answer for line k and whether redact() found a secret or an email in it.
pub fn mask_lines(text: &str, changed: bool, lines: &[Line]) -> Masked {
    if !changed { return Masked { text: text.to_string(), count: 0 }; }
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut out = String::with_capacity(n);
    let mut count: usize = 0;
    let mut k: usize = 0;
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i <= n {
        if i == n || b[i] == b'\n' {
            let line: &str = &text[start..i];
            if k > 0 { out.push('\n'); }
            if k < lines.len() && lines[k].masked != line {
                count += 1;
                if lines[k].whole { out.push_str("<redacted>"); } else { out.push_str(&lines[k].masked); }
            } else {
                out.push_str(line);
            }
            k += 1;
            start = i + 1;
        }
        i += 1;
    }
    Masked { text: out, count }
}

// ---- cut (:1401-1404): the first REVIEW_TEXT_CHARS UTF-16 units and whether more were there.
pub fn cut_review(value: &str) -> Cut {
    let n: usize = value.len();
    if !units_over(value, 0, n, REVIEW_TEXT_CHARS) { return Cut { body: value.to_string(), truncated: false }; }
    let p: usize = units_prefix(value, REVIEW_TEXT_CHARS);
    Cut { body: value[..p].to_string(), truncated: true }
}
