#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Bucket, CheckKind, GhCheck, Read, Required, StoredPr};

// hand and rs/rust: &[StoredPr] / &Vec<StoredPr> (rs/rust takes &Vec, LMAPUW-G1), &GhCheck, &str, usize, bool and
// Option<i64> in; Option<usize>, String, ThreadsRead and Option<Vec<Review>> out. rs/llvm: pruv_elements records in
// PruvOwned with owned ABI text (PruvText, PruvOption); `ty` converts at this boundary only (inputs outside the timed
// loop; results are read in place in smoke).
#[cfg(not(lane_llvm))]
mod ty {
    use super::sol::{self, GhCheck, StoredPr, ThreadsRead};
    pub type Prs = Vec<StoredPr>;
    pub type Check = GhCheck;
    pub fn prs(list: Vec<StoredPr>) -> Prs { list }
    pub fn check(c: GhCheck) -> Check { c }
    pub fn stored_pr(prs: &Prs, number: i64) -> Option<usize> { sol::stored_pr(prs, number) }
    pub fn page(check: &Check, masked: &str, redactions: usize, truncated: bool, offset: Option<i64>) -> usize {
        sol::check_log_page(check, masked, redactions, truncated, offset).len()
    }
    pub fn page_text(check: &Check, masked: &str, redactions: usize, truncated: bool, offset: Option<i64>) -> String {
        sol::check_log_page(check, masked, redactions, truncated, offset)
    }
    pub fn threads(stdout: &str) -> ThreadsRead { sol::read_threads(stdout) }
    pub fn threads_sum(stdout: &str) -> usize {
        let read = sol::read_threads(stdout);
        read.threads.iter().map(|t| t.comments.iter().map(|c| c.body.len() + usize::from(c.truncated)).sum::<usize>()).sum()
    }
}

#[cfg(lane_llvm)]
mod ty {
    use super::sol::{self, Bucket, CheckKind, GhCheck, Read, Required, StoredPr, ThreadsRead};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    pub type Prs = PruvOwned<e::StoredPr>;
    pub type Check = e::GhCheck;
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    fn opt(s: &Option<String>) -> PruvOption<PruvText> { match s { Some(v) => PruvOption::Some(text(v)), None => PruvOption::None } }
    fn back(s: &PruvOption<PruvText>) -> Option<String> { match s { PruvOption::Some(v) => Some(v.as_str().to_string()), PruvOption::None => None } }
    fn int(s: &PruvOption<i64>) -> Option<i64> { match s { PruvOption::Some(v) => Some(*v), PruvOption::None => None } }
    pub fn prs(list: Vec<StoredPr>) -> Prs {
        let mut out = PruvOwned::with_capacity(list.len());
        for p in &list { out.push(e::StoredPr { number: p.number, last_checked_at: opt(&p.last_checked_at) }); }
        out
    }
    pub fn check(c: GhCheck) -> Check {
        e::GhCheck {
            kind: match c.kind { CheckKind::CheckRun => e::CheckKind::CheckRun, CheckKind::StatusContext => e::CheckKind::StatusContext },
            name: text(&c.name), workflow: opt(&c.workflow), status: opt(&c.status), conclusion: opt(&c.conclusion),
            state: opt(&c.state), url: opt(&c.url), started_at: opt(&c.started_at), completed_at: opt(&c.completed_at),
            run_id: opt(&c.run_id), job_id: opt(&c.job_id), head_oid: opt(&c.head_oid),
            required: match c.required { Required::Yes => e::Required::Yes, Required::No => e::Required::No, Required::Unknown => e::Required::Unknown },
            bucket: match c.bucket {
                Bucket::Pass => e::Bucket::Pass, Bucket::Fail => e::Bucket::Fail, Bucket::Pending => e::Bucket::Pending,
                Bucket::Cancel => e::Bucket::Cancel, Bucket::Skip => e::Bucket::Skip, Bucket::Unknown => e::Bucket::Unknown,
            },
        }
    }
    pub fn stored_pr(prs: &Prs, number: i64) -> Option<usize> {
        match sol::stored_pr(prs, number) { PruvOption::Some(i) => Some(i), PruvOption::None => None }
    }
    pub fn page(check: &Check, masked: &str, redactions: usize, truncated: bool, offset: Option<i64>) -> usize {
        sol::check_log_page(check, masked, redactions, truncated, offset).len()
    }
    pub fn page_text(check: &Check, masked: &str, redactions: usize, truncated: bool, offset: Option<i64>) -> String {
        sol::check_log_page(check, masked, redactions, truncated, offset).as_str().to_string()
    }
    pub fn threads(stdout: &str) -> ThreadsRead {
        let r = sol::read_threads(stdout);
        ThreadsRead {
            read: match r.read { e::Read::Unparsed => Read::Unparsed, e::Read::NoNodes => Read::NoNodes, e::Read::Nodes => Read::Nodes },
            first_error: back(&r.first_error),
            threads: r.threads.as_slice().iter().map(|t| sol::Thread {
                path: t.path.as_str().to_string(), line: int(&t.line), original_line: int(&t.original_line),
                resolved: t.resolved, outdated: t.outdated,
                comments: t.comments.as_slice().iter().map(|c| sol::Comment {
                    author: c.author.as_str().to_string(), body: c.body.as_str().to_string(), truncated: c.truncated,
                    url: c.url.as_str().to_string(), created_at: c.created_at.as_str().to_string(),
                }).collect(),
            }).collect(),
        }
    }
    pub fn threads_sum(stdout: &str) -> usize {
        let read = sol::read_threads(stdout);
        read.threads.as_slice().iter().map(|t| t.comments.as_slice().iter().map(|c| c.body.len() + usize::from(c.truncated)).sum::<usize>()).sum()
    }
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    // `s<hex>` (a text, `s` alone is empty).
    fn text(&mut self) -> String { let w = self.token(); assert!(w.starts_with('s')); unhex(&w[1..]) }
    // `~` (none) or a text.
    fn opt(&mut self) -> Option<String> {
        let w = self.token();
        if w == "~" { None } else { assert!(w.starts_with('s')); Some(unhex(&w[1..])) }
    }
    fn int(&mut self) -> i64 { self.token().parse().unwrap() }
}

fn unhex(word: &str) -> String {
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2 + 1);
    out.push('s');
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// JSON.stringify of a string.
fn quoted(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn line(out: &mut String, v: Option<i64>) {
    match v { Some(n) => write!(out, "{n}").unwrap(), None => out.push_str("null") }
}

// JSON.stringify(threads) in readThreads' key order.
fn threads_json(read: &sol::ThreadsRead) -> String {
    let mut out = String::from("[");
    for (i, t) in read.threads.iter().enumerate() {
        if i > 0 { out.push(','); }
        out.push_str("{\"path\":");
        quoted(&mut out, &t.path);
        out.push_str(",\"line\":");
        line(&mut out, t.line);
        out.push_str(",\"originalLine\":");
        line(&mut out, t.original_line);
        write!(out, ",\"resolved\":{},\"outdated\":{},\"comments\":[", t.resolved, t.outdated).unwrap();
        for (k, c) in t.comments.iter().enumerate() {
            if k > 0 { out.push(','); }
            out.push_str("{\"author\":");
            quoted(&mut out, &c.author);
            out.push_str(",\"body\":");
            quoted(&mut out, &c.body);
            write!(out, ",\"truncated\":{},\"url\":", c.truncated).unwrap();
            quoted(&mut out, &c.url);
            out.push_str(",\"createdAt\":");
            quoted(&mut out, &c.created_at);
            out.push('}');
        }
        out.push_str("]}");
    }
    out.push(']');
    out
}

// JSON.stringify(reviews) in readPrReviews' key order (url only when present).
fn reviews_json(reviews: &[sol::Review]) -> String {
    let mut out = String::from("[");
    for (i, r) in reviews.iter().enumerate() {
        if i > 0 { out.push(','); }
        out.push_str("{\"author\":");
        quoted(&mut out, &r.author);
        out.push_str(",\"state\":");
        quoted(&mut out, &r.state);
        out.push_str(",\"body\":");
        quoted(&mut out, &r.body);
        write!(out, ",\"truncated\":{},\"submittedAt\":", r.truncated).unwrap();
        quoted(&mut out, &r.submitted_at);
        if let Some(u) = &r.url { out.push_str(",\"url\":"); quoted(&mut out, u); }
        out.push('}');
    }
    out.push(']');
    out
}

fn check_of(t: &mut Tokens) -> GhCheck {
    let kind = match t.token() { "r" => CheckKind::CheckRun, "s" => CheckKind::StatusContext, k => panic!("kind {k}") };
    let name = t.text();
    let (workflow, status, conclusion, state, url) = (t.opt(), t.opt(), t.opt(), t.opt(), t.opt());
    let (started_at, completed_at, run_id, job_id, head_oid) = (t.opt(), t.opt(), t.opt(), t.opt(), t.opt());
    let required = match t.token() { "t" => Required::Yes, "f" => Required::No, "u" => Required::Unknown, r => panic!("required {r}") };
    let bucket = match t.token() {
        "pass" => Bucket::Pass, "fail" => Bucket::Fail, "pending" => Bucket::Pending, "cancel" => Bucket::Cancel,
        "skip" => Bucket::Skip, "unknown" => Bucket::Unknown, b => panic!("bucket {b}"),
    };
    GhCheck { kind, name, workflow, status, conclusion, state, url, started_at, completed_at, run_id, job_id, head_oid, required, bucket }
}

// Wire (texts as Tokens::text, optional texts as Tokens::opt):
//   `P number count (opt)*count` storedPr pick           -> index or `~`
//   `C check redactions truncated(0|1) offset(n|int) masked` checkLogPage -> the page text
//   `T stdout` readThreads                                -> `U` | `N~` | `N` + first error | `T` + threads JSON
//   `R stdout` readPrReviews                              -> `~` | reviews JSON
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "P" => {
            let number = t.int();
            let count = t.int() as usize;
            let prs: Vec<StoredPr> = (0..count).map(|_| StoredPr { number: t.int(), last_checked_at: t.opt() }).collect();
            ty::stored_pr(&ty::prs(prs), number).map_or("~".to_string(), |i| i.to_string())
        }
        "C" => {
            let check = check_of(&mut t);
            let redactions: usize = t.token().parse().unwrap();
            let truncated = t.token() == "1";
            let offset = match t.token() { "n" => None, w => Some(w.parse().unwrap()) };
            let masked = t.text();
            hex(&ty::page_text(&ty::check(check), &masked, redactions, truncated, offset))
        }
        "T" => {
            let stdout = t.text();
            let read = ty::threads(&stdout);
            match read.read {
                Read::Unparsed => "U".to_string(),
                Read::NoNodes => format!("N{}", read.first_error.as_deref().map_or("~".to_string(), hex)),
                Read::Nodes => format!("T{}", hex(&threads_json(&read))),
            }
        }
        "R" => {
            let stdout = t.text();
            sol::read_reviews(&stdout).map_or("~".to_string(), |r| hex(&reviews_json(&r)))
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

fn stamp(i: usize) -> Option<String> {
    if i % 9 == 4 { return None; }
    Some(format!("2026-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", 1 + i % 12, 1 + i % 28, i % 24, (i * 7) % 60, (i * 13) % 60, i % 1000))
}

fn sample_check(i: usize) -> GhCheck {
    GhCheck {
        kind: if i % 2 == 0 { CheckKind::CheckRun } else { CheckKind::StatusContext },
        name: format!("build / test (ubuntu-latest, node {})", 18 + i), workflow: Some("CI".to_string()),
        status: Some("COMPLETED".to_string()), conclusion: Some("FAILURE".to_string()), state: None,
        url: Some(format!("https://github.com/o/r/actions/runs/{}/job/{}", 9000 + i, 7000 + i)),
        started_at: stamp(i), completed_at: stamp(i + 1), run_id: Some(format!("{}", 9000 + i)),
        job_id: Some(format!("{}", 7000 + i)), head_oid: Some("0123456789abcdef0123456789abcdef01234567".to_string()),
        required: Required::Yes, bucket: Bucket::Fail,
    }
}

// A CI log of about `bytes` bytes: timestamps, ANSI-free text, quotes, tabs, multi-byte and astral chars.
fn log_text(bytes: usize, salt: usize) -> String {
    let mut out = String::with_capacity(bytes + 128);
    let mut i = salt;
    while out.len() < bytes {
        match i % 6 {
            0 => write!(out, "2026-12-09T10:{:02}:{:02}.1234567Z ##[group]Run npm test -- --shard={}\n", i % 60, (i * 7) % 60, i % 8).unwrap(),
            1 => out.push_str("  \u{2713} renders \"chat\" pane\t(12 ms)\n"),
            2 => out.push_str("  \u{d14c}\u{c2a4}\u{d2b8} \u{c2e4}\u{d328}: expected 3, got 4 \u{1f6a8}\n"),
            3 => out.push_str("    at Object.<anonymous> (src/backend/github.test.ts:1418:22)\n"),
            4 => out.push_str("npm ERR! code ELIFECYCLE \u{1f600}\u{1f680}\n"),
            _ => write!(out, "[{}] FAIL suite-{} \\path\\to\\file\n", i, i % 97).unwrap(),
        }
        i += 1;
    }
    out
}

fn body_text(chars: usize, salt: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut i = salt;
    while n < chars {
        let piece = match i % 5 {
            0 => "This change breaks the \"retry\" path; see line 12.\n",
            1 => "\u{c774} \u{bd80}\u{bd84}\u{c740} \u{d14c}\u{c2a4}\u{d2b8}\u{ac00} \u{d544}\u{c694}\u{d574}. ",
            2 => "```ts\nconst x = a\t?? b;\n```\n",
            3 => "\u{1f44d} nice ",
            _ => "Consider using `Option` here instead of a sentinel. ",
        };
        out.push_str(piece);
        n += piece.encode_utf16().count();
        i += 1;
    }
    out
}

fn json_string(text: &str) -> String { let mut s = String::new(); quoted(&mut s, text); s }

// The gh api graphql reply: `threads` threads of `comments` comments of `chars` units each.
fn threads_reply(threads: usize, comments: usize, chars: usize, salt: usize) -> String {
    let mut out = String::from("{\"data\":{\"repository\":{\"pullRequest\":{\"reviewThreads\":{\"nodes\":[");
    for t in 0..threads {
        if t > 0 { out.push(','); }
        write!(out, "{{\"isResolved\":{},\"isOutdated\":{},\"path\":\"src/backend/file{}.ts\",\"line\":{},\"originalLine\":{},\"comments\":{{\"nodes\":[",
               t % 3 == 0, t % 5 == 0, t, if t % 4 == 0 { "null".to_string() } else { (10 + t).to_string() }, 7 + t).unwrap();
        for c in 0..comments {
            if c > 0 { out.push(','); }
            write!(out, "{{\"author\":{{\"login\":\"reviewer-{}\"}},\"body\":{},\"url\":\"https://github.com/o/r/pull/7#discussion_r{}\",\"createdAt\":\"2026-12-0{}T10:00:00Z\"}}",
                   c % 4, json_string(&body_text(chars + (c % 3) * 7, salt + t + c)), 1000 + t * 10 + c, 1 + c % 9).unwrap();
        }
        out.push_str("]}}");
    }
    out.push_str("]}}}}}");
    out
}

// The gh pr view --json reviews reply: `n` reviews, every fourth one with an empty or blank body.
fn reviews_reply(n: usize, salt: usize) -> String {
    let mut out = String::from("{\"reviews\":[");
    for i in 0..n {
        if i > 0 { out.push(','); }
        let body = match i % 4 { 0 => if i % 8 == 0 { String::new() } else { " \n\t ".to_string() }, k => body_text(200 * k, salt + i) };
        write!(out, "{{\"id\":\"PRR_{}\",\"author\":{{\"login\":\"user{}\"}},\"authorAssociation\":\"MEMBER\",\"body\":{},\"submittedAt\":\"2026-12-0{}T09:00:00Z\",\"includesCreatedEdit\":false,\"reactionGroups\":[],\"state\":\"{}\",\"commit\":{{\"oid\":\"0123456789abcdef\"}}{}}}",
               i, i % 7, json_string(&body), 1 + i % 9, ["COMMENTED", "APPROVED", "CHANGES_REQUESTED"][i % 3],
               if i % 5 == 0 { String::new() } else { format!(",\"url\":\"https://github.com/o/r/pull/7#pullrequestreview-{}\"", i) }).unwrap();
    }
    out.push_str("]}");
    out
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // stored_pr S: 1e6 picks over 4 stores of 8 records (numbers 1..4, half without a stamp).
    let small: Vec<ty::Prs> = (0..4).map(|s| ty::prs((0..8).map(|i| StoredPr { number: 1 + ((i + s) % 4) as i64, last_checked_at: stamp(i * 31 + s) }).collect())).collect();
    cell("stored_pr S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += black_box(ty::stored_pr(black_box(&small[i % 4]), 1 + (i % 5) as i64)).map_or(7, |k| k);
        }
        sum
    });
    // stored_pr M: 1e4 picks over 2 stores of 2000 records (40 numbers).
    let medium: Vec<ty::Prs> = (0..2).map(|s| ty::prs((0..2000).map(|i| StoredPr { number: 1 + ((i * 7 + s) % 40) as i64, last_checked_at: stamp(i * 17 + s) }).collect())).collect();
    cell("stored_pr M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            sum += black_box(ty::stored_pr(black_box(&medium[i % 2]), 1 + (i % 41) as i64)).map_or(7, |k| k);
        }
        sum
    });
    // check_log_page M: 1e3 pages of 4 logs of 256 KiB, half from the end (offset None), half at a moving offset.
    let checks: Vec<ty::Check> = (0..4).map(|i| ty::check(sample_check(i))).collect();
    let logs: Vec<String> = (0..4).map(|s| log_text(256 * 1024, s)).collect();
    cell("check_log_page M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000usize {
            let offset = if i % 2 == 0 { None } else { Some(((i * 7919) % 200_000) as i64) };
            sum += black_box(ty::page(&checks[i % 4], black_box(&logs[i % 4]), i % 3, i % 5 == 0, offset));
        }
        sum
    });
    // check_log_page L: 50 pages of 2 logs of 4 MiB (LOG_OUTPUT_LIMIT), same offsets.
    let big: Vec<String> = (0..2).map(|s| log_text(4 * 1024 * 1024, s)).collect();
    cell("check_log_page L", rounds, || {
        let mut sum = 0usize;
        for i in 0..50usize {
            let offset = if i % 2 == 0 { None } else { Some(((i * 104_729) % 3_000_000) as i64) };
            sum += black_box(ty::page(&checks[i % 4], black_box(&big[i % 2]), 2, false, offset));
        }
        sum
    });
    // read_threads M: 200 reads of 2 replies of 50 threads x 10 comments x ~4000 units (every third over the cut).
    let replies: Vec<String> = (0..2).map(|s| threads_reply(50, 10, 3995, s)).collect();
    cell("read_threads M", rounds, || {
        let mut sum = 0usize;
        for i in 0..200usize {
            sum += black_box(ty::threads_sum(black_box(&replies[i % 2])));
        }
        sum
    });
    // read_reviews M: 1e3 reads of 2 replies of 100 reviews (gh's full review records).
    let views: Vec<String> = (0..2).map(|s| reviews_reply(100, s)).collect();
    cell("read_reviews M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000usize {
            sum += black_box(sol::read_reviews(black_box(&views[i % 2]))).map_or(0, |r| r.iter().map(|x| x.body.len() + x.url.as_ref().map_or(0, |u| u.len())).sum());
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
