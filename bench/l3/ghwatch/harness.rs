#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{CreateBad, Entry, Note, State};

// Neutral case data; each lane's `ty` module turns it into that lane's records before any timed run.
#[derive(Clone)]
pub struct CheckD { pub name: String, pub run: Option<String>, pub job: Option<String>, pub bucket: usize }
#[derive(Clone)]
pub struct SnapD { pub state: usize, pub summary: usize, pub head: String, pub draft: bool, pub review: String }

// hand: slices, Option<&T> and Option<&str> entries; rs/rust: the crate records behind `&Vec` / `&Option<T>`;
// rs/llvm: pruv_elements records in PruvOwned with owned ABI text (PruvText, PruvOption, PruvRecordOption).
#[cfg(lane_hand)]
mod ty {
    use super::{sol, CheckD, SnapD};
    use sol::{Bucket, Check, Line, Snap, State, Summary};
    pub type Checks = Vec<Check>;
    pub type SnapT = Snap;
    pub type OptSnap = Option<Snap>;
    pub type Lines = Vec<Line>;
    pub type Text = String;
    pub fn bucket(n: usize) -> Bucket { [Bucket::Pass, Bucket::Fail, Bucket::Pending, Bucket::Cancel, Bucket::Skip, Bucket::Unknown][n] }
    pub fn checks(list: &[CheckD]) -> Checks {
        list.iter().map(|c| Check { name: c.name.clone(), run_id: c.run.clone(), job_id: c.job.clone(), bucket: bucket(c.bucket) }).collect()
    }
    pub fn snap(s: &SnapD) -> SnapT {
        Snap { state: [State::Open, State::Closed, State::Merged][s.state], summary: [Summary::Unknown, Summary::Empty, Summary::Fail,
            Summary::Pending, Summary::Cancel, Summary::Pass, Summary::SkipOnly][s.summary], head_oid: s.head.clone(), is_draft: s.draft,
            review: s.review.clone() }
    }
    pub fn opt_snap(s: Option<&SnapD>) -> OptSnap { s.map(snap) }
    pub fn lines(list: &[(String, bool)]) -> Lines { list.iter().map(|(m, w)| Line { masked: m.clone(), whole: *w }).collect() }
    pub fn differs(before: &OptSnap, after: &SnapT) -> bool { sol::pr_differs(before.as_ref(), after) }
    pub fn create(title: &Option<String>, body: &Option<String>, draft_ok: bool, exists: Option<bool>) -> Result<String, sol::CreateBad> {
        sol::check_create(title.as_deref(), body.as_deref(), draft_ok, exists)
    }
    pub fn text_len(p: &Text) -> usize { p.len() }
    pub fn owned(p: Text) -> String { p }
}
#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::{sol, CheckD, SnapD};
    use sol::{Bucket, Check, Line, Snap, State, Summary};
    pub type Checks = Vec<Check>;
    pub type SnapT = Snap;
    pub type OptSnap = Option<Snap>;
    pub type Lines = Vec<Line>;
    pub type Text = String;
    pub fn bucket(n: usize) -> Bucket { [Bucket::Pass, Bucket::Fail, Bucket::Pending, Bucket::Cancel, Bucket::Skip, Bucket::Unknown][n] }
    pub fn checks(list: &[CheckD]) -> Checks {
        list.iter().map(|c| Check { name: c.name.clone(), run_id: c.run.clone(), job_id: c.job.clone(), bucket: bucket(c.bucket) }).collect()
    }
    pub fn snap(s: &SnapD) -> SnapT {
        Snap { state: [State::Open, State::Closed, State::Merged][s.state], summary: [Summary::Unknown, Summary::Empty, Summary::Fail,
            Summary::Pending, Summary::Cancel, Summary::Pass, Summary::SkipOnly][s.summary], head_oid: s.head.clone(), is_draft: s.draft,
            review: s.review.clone() }
    }
    pub fn opt_snap(s: Option<&SnapD>) -> OptSnap { s.map(snap) }
    pub fn lines(list: &[(String, bool)]) -> Lines { list.iter().map(|(m, w)| Line { masked: m.clone(), whole: *w }).collect() }
    pub fn differs(before: &OptSnap, after: &SnapT) -> bool { sol::pr_differs(before, after) }
    pub fn create(title: &Option<String>, body: &Option<String>, draft_ok: bool, exists: Option<bool>) -> Result<String, sol::CreateBad> {
        sol::check_create(title, body, draft_ok, exists)
    }
    pub fn text_len(p: &Text) -> usize { p.len() }
    pub fn owned(p: Text) -> String { p }
}
#[cfg(lane_llvm)]
mod ty {
    use super::{sol, CheckD, SnapD};
    use sol::pruv_elements::{self as e, PruvOption, PruvRecordOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    pub type Checks = PruvOwned<e::Check>;
    pub type SnapT = e::Snap;
    pub type OptSnap = PruvRecordOption<e::Snap>;
    pub type Lines = PruvOwned<e::Line>;
    pub type Text = PruvText;
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    fn opt(s: &Option<String>) -> PruvOption<PruvText> { match s { Some(v) => PruvOption::Some(text(v)), None => PruvOption::None } }
    pub fn bucket(n: usize) -> e::Bucket {
        match n { 0 => e::Bucket::Pass, 1 => e::Bucket::Fail, 2 => e::Bucket::Pending, 3 => e::Bucket::Cancel, 4 => e::Bucket::Skip, _ => e::Bucket::Unknown }
    }
    pub fn checks(list: &[CheckD]) -> Checks {
        let mut out = PruvOwned::with_capacity(list.len());
        for c in list { out.push(e::Check { name: text(&c.name), run_id: opt(&c.run), job_id: opt(&c.job), bucket: bucket(c.bucket) }); }
        out
    }
    pub fn snap(s: &SnapD) -> SnapT {
        let state = match s.state { 0 => e::State::Open, 1 => e::State::Closed, _ => e::State::Merged };
        let summary = match s.summary { 0 => e::Summary::Unknown, 1 => e::Summary::Empty, 2 => e::Summary::Fail, 3 => e::Summary::Pending,
            4 => e::Summary::Cancel, 5 => e::Summary::Pass, _ => e::Summary::SkipOnly };
        e::Snap { state, summary, head_oid: text(&s.head), is_draft: s.draft, review: text(&s.review) }
    }
    pub fn opt_snap(s: Option<&SnapD>) -> OptSnap { match s { Some(v) => PruvRecordOption::Some(snap(v)), None => PruvRecordOption::None } }
    pub fn lines(list: &[(String, bool)]) -> Lines {
        let mut out = PruvOwned::with_capacity(list.len());
        for (m, w) in list { out.push(e::Line { masked: text(m), whole: *w }); }
        out
    }
    pub fn differs(before: &OptSnap, after: &SnapT) -> bool { sol::pr_differs(before, after) }
    pub fn create(title: &Option<String>, body: &Option<String>, draft_ok: bool, exists: Option<bool>) -> Result<String, sol::CreateBad> {
        sol::check_create(title, body, draft_ok, exists)
    }
    pub fn text_len(p: &Text) -> usize { p.as_str().len() }
    pub fn owned(p: Text) -> String { p.as_str().to_string() }
}
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() { "0" => false, "1" => true, other => panic!("invalid flag {other}") }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn none(&mut self) -> bool {
        if self.0.clone().next() == Some("~") { self.token(); true } else { false }
    }
    fn opt(&mut self) -> Option<String> { if self.none() { None } else { Some(self.text()) } }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn opt_int(&mut self) -> Option<i64> { if self.none() { None } else { Some(self.integer()) } }
    fn opt_flag(&mut self) -> Option<bool> { if self.none() { None } else { Some(self.flag()) } }
    fn checks(&mut self) -> Vec<CheckD> {
        let n = self.number();
        (0..n).map(|_| CheckD { name: self.text(), run: self.opt(), job: self.opt(), bucket: self.number() }).collect()
    }
    fn snap(&mut self) -> SnapD {
        SnapD { state: self.number(), summary: self.number(), head: self.text(), draft: self.flag(), review: self.text() }
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }
fn state_of(n: usize) -> State { [State::Open, State::Closed, State::Merged][n] }
fn bad_key(b: CreateBad) -> &'static str {
    match b {
        CreateBad::Title => "wireGithub.pr.titleInvalid",
        CreateBad::Body => "wireGithub.pr.bodyInvalid",
        CreateBad::Request => "wireGithub.pr.requestInvalid",
        CreateBad::Session => "wireGithub.pr.sessionMissing",
    }
}
fn note_text(n: Note) -> String {
    match n {
        Note::Drop => "drop".to_string(),
        Note::Clear => "clear".to_string(),
        Note::Keep => "keep".to_string(),
        #[cfg(lane_hand)]
        Note::Arm { until } => format!("arm {until}"),
        #[cfg(not(lane_hand))]
        Note::Arm(until) => format!("arm {until}"),
    }
}
fn head_snap(head: String) -> SnapD { SnapD { state: 0, summary: 0, head, draft: false, review: String::new() } }

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "P" => {
            let before = if t_.none() { None } else { Some(t_.snap()) };
            let after = t_.snap();
            differs(&opt_snap(before.as_ref()), &snap(&after)).to_string()
        }
        "N" => {
            let state = state_of(t_.number());
            let list = checks(&t_.checks());
            let last = t_.integer();
            let entry = Entry { retry_at: t_.opt_int(), watch_until: t_.opt_int(), once: t_.opt_int() };
            let viewed = t_.opt_int();
            let now = t_.integer();
            let paused = t_.integer();
            match sol::next_check(state, &list, last, &entry, viewed, now, paused) { Some(at) => at.to_string(), None => "~".to_string() }
        }
        "W" => {
            let state = state_of(t_.number());
            let head = t_.text();
            let after = t_.checks();
            let before = if t_.none() { None } else { Some((t_.text(), t_.checks())) };
            let watch_until = t_.opt_int();
            let now = t_.integer();
            let fresh = match &before {
                Some((old_head, old_checks)) => sol::new_work(&snap(&head_snap(old_head.clone())), &snap(&head_snap(head.clone())),
                    &checks(old_checks), &checks(&after)),
                None => false,
            };
            note_text(sol::watch_note(state, &checks(&after), fresh, watch_until, now))
        }
        "R" => {
            let reason = t_.text();
            let host = t_.opt_int();
            let now = t_.integer();
            let stamp = sol::pause_stamp(&reason);
            let at = if stamp.is_some() { host } else { None };
            format!("{}|{}", opt_hex(stamp.as_deref()), sol::rate_limit_pause(at, now))
        }
        "E" => hex(&owned(sol::event_parts(&checks(&t_.checks())))),
        "L" => {
            let n = t_.number();
            let stamps: Vec<String> = (0..n).map(|_| t_.text()).collect();
            opt_hex(sol::latest(&stamps).as_deref())
        }
        "B" => hex(&owned(sol::branch_title(&t_.text()))),
        "X" => hex(&owned(sol::escape_re(&t_.text()))),
        "C" => {
            let title = t_.opt();
            let body = t_.opt();
            let draft_ok = t_.flag();
            let exists = t_.opt_flag();
            match create(&title, &body, draft_ok, exists) { Ok(s) => format!("ok {}", hex(&s)), Err(b) => format!("err {}", bad_key(b)) }
        }
        "M" => {
            let text = t_.text();
            let changed = t_.flag();
            let n = t_.number();
            let list: Vec<(String, bool)> = (0..n).map(|_| (t_.text(), t_.flag())).collect();
            let masked = sol::mask_lines(&text, changed, &lines(&list));
            format!("{}|{}", hex(&masked.text), masked.count)
        }
        "U" => {
            let cut = sol::cut_review(&t_.text());
            format!("{}|{}", hex(&cut.body), cut.truncated)
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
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

fn check_list(n: usize, salt: usize) -> Vec<CheckD> {
    (0..n).map(|i| {
        let k = (i * 7919 + salt * 104729) % 1_000_003;
        CheckD { name: format!("build ({}) / job-{k}", ["linux", "mac", "windows"][i % 3]), run: if i % 9 == 0 { None } else { Some(format!("{}", 900_000 + k)) },
            job: if i % 11 == 0 { None } else { Some(format!("{}", 5_000_000 + k)) }, bucket: (i + salt) % 6 }
    }).collect()
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // event_parts M: 20000 records of 50 checks; L: 100 records of 5000 checks.
    let medium: Vec<Checks> = (0..20_000usize).map(|s| checks(&check_list(50, s))).collect();
    cell("event_parts M", rounds, || {
        let mut sum = 0usize;
        for list in &medium { sum += text_len(&black_box(sol::event_parts(black_box(list)))); }
        sum
    });
    let large: Vec<Checks> = (0..100usize).map(|s| checks(&check_list(5000, s))).collect();
    cell("event_parts L", rounds, || {
        let mut sum = 0usize;
        for list in &large { sum += text_len(&black_box(sol::event_parts(black_box(list)))); }
        sum
    });
    // next_check / watch_note M: 1000000 calls over 64 check lists of 8.
    let lists: Vec<Checks> = (0..64usize).map(|s| checks(&check_list(8, s))).collect();
    let entries: Vec<Entry> = (0..64i64).map(|i| Entry { retry_at: if i % 5 == 0 { Some(1_000 + i) } else { None },
        watch_until: if i % 3 == 0 { Some(500_000 + i * 1000) } else { None }, once: if i % 4 == 0 { Some(200_000 + i) } else { None } }).collect();
    cell("next_check M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let at = sol::next_check(black_box(State::Open), black_box(&lists[i % 64]), (i as i64) * 7, &entries[i % 64],
                if i % 2 == 0 { Some(i as i64) } else { None }, 400_000 + (i as i64 % 300_000), (i % 13) as i64 * 50_000);
            sum = sum.wrapping_add(black_box(at).unwrap_or(0) as usize);
        }
        sum
    });
    cell("watch_note M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let note = sol::watch_note(black_box(state_of(i % 7 / 3)), black_box(&lists[i % 64]), i % 5 == 0,
                if i % 2 == 0 { Some(i as i64) } else { None }, i as i64);
            sum += match black_box(note) { Note::Drop => 1, Note::Clear => 2, Note::Keep => 3, _ => 4 };
        }
        sum
    });
    // new_work M: 200000 pairs of 20-check lists with the same head (the job-id set path).
    let pairs: Vec<(Checks, Checks)> = (0..256usize).map(|s| (checks(&check_list(20, s)), checks(&check_list(20, s + (s % 2))))).collect();
    let heads = (snap(&head_snap("abc123".to_string())), snap(&head_snap("abc123".to_string())));
    cell("new_work M", rounds, || {
        let mut sum = 0usize;
        for i in 0..200_000usize {
            let (a, b) = &pairs[i % 256];
            sum += black_box(sol::new_work(&heads.0, &heads.1, black_box(a), black_box(b))) as usize;
        }
        sum
    });
    // pr_differs M: 1000000 pairs.
    let snaps: Vec<(OptSnap, SnapT)> = (0..256usize).map(|i| {
        let a = SnapD { state: i % 3, summary: i % 7, head: format!("{:040x}", i / 2), draft: i % 5 == 0, review: ["", "APPROVED", "CHANGES_REQUESTED"][i % 3].to_string() };
        let mut b = a.clone();
        if i % 4 == 1 { b.review = "APPROVED".to_string(); }
        if i % 4 == 2 { b.head = format!("{:040x}", i); }
        (opt_snap(if i % 17 == 0 { None } else { Some(&a) }), snap(&b))
    }).collect();
    cell("pr_differs M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { let (a, b) = &snaps[i % 256]; sum += black_box(differs(black_box(a), black_box(b))) as usize; }
        sum
    });
    // escape_re / branch_title M: 200000 values of about 64 bytes.
    let values: Vec<String> = (0..200_000usize).map(|i| format!("feature/ticket-{i}_fix (v{}.{}) [x]*?^$|\\", i % 10, i % 7)).collect();
    cell("escape_re M", rounds, || {
        let mut sum = 0usize;
        for v in &values { sum += text_len(&black_box(sol::escape_re(black_box(v)))); }
        sum
    });
    let branches: Vec<String> = (0..200_000usize).map(|i| format!("user/feature-team_{i}/add--new__widget-panel_{}-", i % 13)).collect();
    cell("branch_title M", rounds, || {
        let mut sum = 0usize;
        for v in &branches { sum += text_len(&black_box(sol::branch_title(black_box(v)))); }
        sum
    });
    // mask_lines M: 10 logs of 100000 lines, one line in 50 masked.
    let log: String = (0..100_000usize).map(|i| if i % 50 == 0 { format!("step {i} token KEY-{i}\n") } else { format!("step {i} running build output line\n") }).collect();
    let log = log.trim_end_matches('\n').to_string();
    let masked: Lines = lines(&log.split('\n').map(|l| (l.replace("KEY", "[k]"), l.contains("SECRET") || l.contains('@'))).collect::<Vec<_>>());
    cell("mask_lines M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..10 { let m = black_box(sol::mask_lines(black_box(&log), true, black_box(&masked))); sum += m.text.len() + m.count; }
        sum
    });
    // latest M: 1000 calls over 10000 stamps.
    let stamps: Vec<String> = (0..10_000usize).map(|i| if i % 97 == 0 { String::new() } else {
        format!("2026-{:02}-{:02}T{:02}:{:02}:00Z", 1 + (i * 7) % 12, 1 + (i * 13) % 28, (i * 5) % 24, i % 60) }).collect();
    cell("latest M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..1000 { sum += black_box(sol::latest(black_box(&stamps))).map_or(0, |s| s.len()); }
        sum
    });
    // cut_review M: 20000 bodies of 3000-9000 bytes with Korean text.
    let bodies: Vec<String> = (0..20_000usize).map(|i| "review comment 리뷰 의견 line\n".repeat(80 + i % 200)).collect();
    cell("cut_review M", rounds, || {
        let mut sum = 0usize;
        for b in &bodies { let c = black_box(sol::cut_review(black_box(b))); sum += c.body.len() + c.truncated as usize; }
        sum
    });
    // tiny cells.
    cell("check_create tiny", rounds, || {
        let title = Some("  Add the watch cadence for pending checks  ".to_string());
        let body = Some("Body text ".repeat(40));
        let mut sum = 0usize;
        for i in 0..64 { sum += black_box(create(&title, &body, i % 7 != 0, if i % 3 == 0 { Some(i % 2 == 0) } else { None })).map_or(1, |s| s.len()); }
        sum
    });
    cell("pause_stamp tiny", rounds, || {
        let reasons = ["API rate limit exceeded; resets at 2026-12-09T10:11:12Z", "rate limit hit, try again later", "until 2026-01-02T03:04:05.123+09:00 ok"];
        let mut sum = 0usize;
        for i in 0..64 {
            let stamp = black_box(sol::pause_stamp(black_box(reasons[i % 3])));
            sum += stamp.as_ref().map_or(0, |s| s.len()) + sol::rate_limit_pause(if stamp.is_some() { Some(5_000_000) } else { None }, 1_000) as usize;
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
