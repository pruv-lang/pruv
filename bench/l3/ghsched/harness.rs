#![allow(dead_code, unused_imports)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Pieces: `root` (due, sleep_ms, kick, boot_at, busy_skip, after_result, log_text) and `tail` (log_tail, LMAPWB-G1).
// The hand lane builds the one hand file with every op; a generated piece answers its own ops and `?` for the rest.

// Neutral case data; each lane's `ty` module turns it into that lane's records before any timed run.
#[derive(Clone)]
pub struct CheckD { pub name: String, pub run: Option<String>, pub job: Option<String>, pub bucket: usize }
#[derive(Clone, Copy)]
pub struct EntryD { pub retry_at: Option<i64>, pub watch_until: Option<i64>, pub once: Option<i64>, pub failures: usize }
#[derive(Clone)]
pub struct PrD { pub key: String, pub state: usize, pub folder: Option<String>, pub last: i64, pub checks: Vec<CheckD>, pub entry: Option<EntryD> }

#[cfg(any(lane_hand, not(piece_tail)))]
mod entry {
    use super::{sol, EntryD};
    use sol::Entry;
    // entryOf (:643-647): a PR without an entry gets `{ failures: 0 }`.
    pub fn entry(e: Option<EntryD>) -> Entry {
        match e {
            Some(e) => Entry { retry_at: e.retry_at, watch_until: e.watch_until, once: e.once, failures: e.failures },
            None => Entry { retry_at: None, watch_until: None, once: None, failures: 0 },
        }
    }
    fn num(v: Option<i64>) -> String { match v { Some(n) => n.to_string(), None => "~".to_string() } }
    pub fn show(e: &Entry) -> String { format!("{},{},{},{}", num(e.retry_at), num(e.watch_until), num(e.once), e.failures) }
}
#[cfg(any(lane_hand, not(piece_tail)))]
use entry::*;

// hand: nested `Pr { checks: Vec<Check>, entry: Entry }` behind slices; rs/rust: flat `Pr` with a check range into one
// `Vec<Check>` (LMAPPLAN114-G1, LMAPVU-G2); rs/llvm: the same flat records as pruv_elements in PruvOwned.
#[cfg(lane_hand)]
mod ty {
    use super::{entry, sol, CheckD, PrD};
    use sol::{Bucket, Check, Outcome, Pr, State};
    use std::collections::HashMap;
    pub type Prs = Vec<Pr>;
    pub type Ix = Vec<usize>;
    fn bucket(n: usize) -> Bucket { [Bucket::Pass, Bucket::Fail, Bucket::Pending, Bucket::Cancel, Bucket::Skip, Bucket::Unknown][n] }
    pub fn prs(list: &[PrD]) -> Prs {
        list.iter().map(|p| Pr {
            key: p.key.clone(), state: [State::Open, State::Closed, State::Merged][p.state], folder: p.folder.clone(), last: p.last,
            checks: p.checks.iter().map(|c| Check { name: c.name.clone(), run_id: c.run.clone(), job_id: c.job.clone(), bucket: bucket(c.bucket) }).collect(),
            entry: entry(p.entry),
        }).collect()
    }
    pub fn due(p: &Prs, viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Ix { sol::due(p, viewed, now, paused) }
    pub fn sleep(p: &Prs, viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Option<i64> { sol::sleep_ms(p, viewed, now, paused) }
    pub fn kick(p: &Prs, folder: &str) -> Ix { sol::kick(p, folder) }
    pub fn ix(v: &Ix) -> &[usize] { v }
    pub fn outcome(kind: usize, at: Option<i64>) -> Outcome {
        match kind { 0 => Outcome::Done, 1 => Outcome::RateLimit { at }, _ => Outcome::Other }
    }
}
#[cfg(all(not(lane_hand), not(lane_llvm), not(piece_tail)))]
mod ty {
    use super::{entry, sol, CheckD, PrD};
    use sol::{Bucket, Check, Outcome, Pr, State};
    use std::collections::HashMap;
    pub type Prs = (Vec<Pr>, Vec<Check>);
    pub type Ix = Vec<usize>;
    fn bucket(n: usize) -> Bucket { [Bucket::Pass, Bucket::Fail, Bucket::Pending, Bucket::Cancel, Bucket::Skip, Bucket::Unknown][n] }
    pub fn prs(list: &[PrD]) -> Prs {
        let mut checks = Vec::new();
        let mut out = Vec::with_capacity(list.len());
        for p in list {
            let e = entry(p.entry);
            out.push(Pr { key: p.key.clone(), state: [State::Open, State::Closed, State::Merged][p.state], folder: p.folder.clone(), last: p.last,
                check_start: checks.len(), check_count: p.checks.len(), retry_at: e.retry_at, watch_until: e.watch_until, once: e.once,
                failures: e.failures });
            for c in &p.checks { checks.push(Check { name: c.name.clone(), run_id: c.run.clone(), job_id: c.job.clone(), bucket: bucket(c.bucket) }); }
        }
        (out, checks)
    }
    pub fn due(p: &Prs, viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Ix { sol::due(&p.0, &p.1, viewed, now, paused) }
    pub fn sleep(p: &Prs, viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Option<i64> { sol::sleep_ms(&p.0, &p.1, viewed, now, paused) }
    pub fn kick(p: &Prs, folder: &str) -> Ix { sol::kick(&p.0, folder) }
    pub fn ix(v: &Ix) -> &[usize] { v }
    pub fn outcome(kind: usize, at: Option<i64>) -> Outcome {
        match kind { 0 => Outcome::Done, 1 => Outcome::RateLimit(at), _ => Outcome::Other }
    }
}
#[cfg(all(lane_llvm, not(piece_tail)))]
mod ty {
    use super::{entry, sol, CheckD, PrD};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    use sol::Outcome;
    use std::collections::HashMap;
    pub type Prs = (PruvOwned<e::Pr>, PruvOwned<e::Check>);
    pub type Ix = PruvOwned<usize>;
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    fn opt(s: &Option<String>) -> PruvOption<PruvText> { match s { Some(v) => PruvOption::Some(text(v)), None => PruvOption::None } }
    fn oint(v: Option<i64>) -> PruvOption<i64> { match v { Some(n) => PruvOption::Some(n), None => PruvOption::None } }
    fn bucket(n: usize) -> e::Bucket {
        match n { 0 => e::Bucket::Pass, 1 => e::Bucket::Fail, 2 => e::Bucket::Pending, 3 => e::Bucket::Cancel, 4 => e::Bucket::Skip, _ => e::Bucket::Unknown }
    }
    pub fn prs(list: &[PrD]) -> Prs {
        let mut checks = PruvOwned::with_capacity(list.iter().map(|p| p.checks.len()).sum());
        let mut out = PruvOwned::with_capacity(list.len());
        for p in list {
            let en = entry(p.entry);
            let state = match p.state { 0 => e::State::Open, 1 => e::State::Closed, _ => e::State::Merged };
            out.push(e::Pr { key: text(&p.key), state, folder: opt(&p.folder), last: p.last, check_start: checks.len(), check_count: p.checks.len(),
                retry_at: oint(en.retry_at), watch_until: oint(en.watch_until), once: oint(en.once), failures: en.failures });
            for c in &p.checks { checks.push(e::Check { name: text(&c.name), run_id: opt(&c.run), job_id: opt(&c.job), bucket: bucket(c.bucket) }); }
        }
        (out, checks)
    }
    pub fn due(p: &Prs, viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Ix { sol::due(&p.0, &p.1, viewed, now, paused) }
    pub fn sleep(p: &Prs, viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Option<i64> { sol::sleep_ms(&p.0, &p.1, viewed, now, paused) }
    pub fn kick(p: &Prs, folder: &str) -> Ix { sol::kick(&p.0, folder) }
    pub fn ix(v: &Ix) -> &[usize] { v.as_slice() }
    pub fn outcome(kind: usize, at: Option<i64>) -> Outcome {
        match kind { 0 => Outcome::Done, 1 => Outcome::RateLimit(at), _ => Outcome::Other }
    }
}
#[cfg(any(lane_hand, not(piece_tail)))]
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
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
    fn entry(&mut self) -> Option<EntryD> {
        if self.none() { return None; }
        assert_eq!(self.token(), "E");
        Some(EntryD { retry_at: self.opt_int(), watch_until: self.opt_int(), once: self.opt_int(), failures: self.number() })
    }
    fn checks(&mut self) -> Vec<CheckD> {
        let n = self.number();
        (0..n).map(|_| CheckD { name: self.text(), run: self.opt(), job: self.opt(), bucket: self.number() }).collect()
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn list(ix: &[usize]) -> String {
    if ix.is_empty() { return "-".to_string(); }
    ix.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
}

#[cfg(any(lane_hand, not(piece_tail)))]
fn root_case(op: &str, t_: &mut Tokens) -> String {
    match op {
        "D" => {
            let now = t_.integer();
            let paused = t_.integer();
            let nv = t_.number();
            let viewed: HashMap<String, i64> = (0..nv).map(|_| (t_.text(), t_.integer())).collect();
            let n = t_.number();
            let list_: Vec<PrD> = (0..n).map(|_| PrD { key: t_.text(), state: t_.number(), folder: t_.opt(), last: t_.integer(), entry: t_.entry(), checks: t_.checks() }).collect();
            let p = prs(&list_);
            let ds = due(&p, &viewed, now, paused);
            let sl = match sleep(&p, &viewed, now, paused) { Some(ms) => ms.to_string(), None => "~".to_string() };
            format!("{}|{}", list(ix(&ds)), sl)
        }
        "K" => {
            let now = t_.integer();
            let folder = t_.text();
            let n = t_.number();
            let list_: Vec<PrD> = (0..n).map(|i| PrD { key: format!("k{i}"), state: 0, folder: t_.opt(), last: 0, checks: Vec::new(), entry: None }).collect();
            let kicked = kick(&prs(&list_), &folder);
            let at = if ix(&kicked).is_empty() { "~".to_string() } else { sol::kick_at(now).to_string() };
            format!("{}|{}", list(ix(&kicked)), at)
        }
        "B" => {
            let now = t_.integer();
            let boot = t_.opt_int();
            sol::boot_at(now, boot).to_string()
        }
        "Y" => {
            let busy = t_.number() == 1;
            let now = t_.integer();
            let e = entry(t_.entry());
            if busy { format!("busy {}", show(&sol::busy_skip(e, now))) } else { "free".to_string() }
        }
        "A" => {
            let kind = t_.number();
            let at = t_.opt_int();
            let now = t_.integer();
            let paused = t_.integer();
            match t_.entry() {
                None => format!("gone|{paused}"),
                Some(e) => {
                    let step = sol::after_result(entry(Some(e)), outcome(kind, at), now, paused);
                    format!("{}|{}", show(&step.entry), step.paused)
                }
            }
        }
        "T" => match sol::log_text(&t_.text()) { Some(s) => hex(&s), None => "~".to_string() },
        other => panic!("unknown operation {other}"),
    }
}

#[cfg(any(lane_hand, piece_tail))]
fn tail_case(t_: &mut Tokens) -> String {
    let tail = sol::log_tail(&t_.text());
    format!("{}|{}", hex(&tail.text), tail.dropped)
}

#[cfg(any(lane_hand, piece_tail))]
fn tail_op(t_: &mut Tokens) -> Option<String> { Some(tail_case(t_)) }
#[cfg(not(any(lane_hand, piece_tail)))]
fn tail_op(_t: &mut Tokens) -> Option<String> { None }
#[cfg(any(lane_hand, not(piece_tail)))]
fn root_op(op: &str, t_: &mut Tokens) -> Option<String> { Some(root_case(op, t_)) }
#[cfg(not(any(lane_hand, not(piece_tail))))]
fn root_op(_op: &str, _t: &mut Tokens) -> Option<String> { None }

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = if op == "L" { tail_op(&mut t_) } else { root_op(&op, &mut t_) };
    match out {
        Some(answer) => { assert!(t_.0.next().is_none()); answer }
        None => "?".to_string(),
    }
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

const NOW: i64 = 1_765_000_000_000;
const SMOKE_FOLDERS: [&str; 6] = ["/home/u/proj-a", "/home/u/proj-b", "/home/u/proj-c", "/home/u/프로젝트", "/srv/work/x", "/srv/work/y"];

// PR i of a store: mostly open, a mix of pending / passed checks, entries with and without retry / once / watch.
fn smoke_prs(n: usize, checks_each: usize) -> Vec<PrD> {
    (0..n).map(|i| {
        let checks = (0..checks_each).map(|j| CheckD { name: format!("build ({}) / job-{j}", ["linux", "mac", "windows"][j % 3]),
            run: Some(format!("{}", 900_000 + i * 10 + j)), job: if j % 5 == 0 { None } else { Some(format!("{}", 5_000_000 + i * 10 + j)) },
            bucket: if (i + j) % 7 == 0 { 2 } else { (i + j) % 6 } }).collect();
        let entry = match i % 5 {
            0 => None,
            1 => Some(EntryD { retry_at: Some(NOW + (i as i64 % 90) * 1000 - 30_000), watch_until: None, once: None, failures: i % 4 }),
            2 => Some(EntryD { retry_at: None, watch_until: Some(NOW + 100_000), once: None, failures: 0 }),
            3 => Some(EntryD { retry_at: None, watch_until: None, once: Some(NOW + (i as i64 % 40) * 1000), failures: 0 }),
            _ => Some(EntryD { retry_at: None, watch_until: Some(NOW - 5), once: None, failures: 1 }),
        };
        PrD { key: format!("github.com/org/repo-{}#{}", i % 37, 1000 + i), state: if i % 11 == 10 { 1 } else { 0 },
            folder: if i % 9 == 8 { None } else { Some(SMOKE_FOLDERS[i % 6].to_string()) }, last: NOW - (i as i64 % 120) * 1000, checks, entry }
    }).collect()
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    #[cfg(any(lane_hand, not(piece_tail)))]
    {
        let viewed: HashMap<String, i64> = SMOKE_FOLDERS[..4].iter().enumerate().map(|(k, f)| (f.to_string(), NOW - (k as i64) * 120_000)).collect();
        // due S: 8 PRs of 3 checks, 1000000 calls.
        let small = prs(&smoke_prs(8, 3));
        cell("due S", rounds, || {
            let mut sum = 0usize;
            for i in 0..1_000_000usize {
                let d = black_box(due(black_box(&small), &viewed, NOW + (i as i64 % 120) * 1000, (i % 13) as i64 * 10_000));
                sum += ix(&d).len();
            }
            sum
        });
        // due M / sleep_ms M: 500 PRs of 8 checks (4000 checks), 10000 calls.
        let medium = prs(&smoke_prs(500, 8));
        cell("due M", rounds, || {
            let mut sum = 0usize;
            for i in 0..10_000usize {
                let d = black_box(due(black_box(&medium), &viewed, NOW + (i as i64 % 120) * 1000, 0));
                sum += ix(&d).len();
            }
            sum
        });
        cell("sleep_ms M", rounds, || {
            let mut sum = 0usize;
            for i in 0..10_000usize {
                sum += black_box(sleep(black_box(&medium), &viewed, NOW + (i as i64 % 120) * 1000, 0)).unwrap_or(0) as usize;
            }
            sum
        });
        // after_result S: 10000000 calls over the three outcomes.
        cell("after_result S", rounds, || {
            let mut sum = 0usize;
            for i in 0..10_000_000usize {
                let e = entry(Some(EntryD { retry_at: if i % 3 == 0 { Some(NOW) } else { None }, watch_until: None, once: if i % 2 == 0 { Some(NOW + 5) } else { None }, failures: i % 8 }));
                let at = if i % 4 == 0 { Some(NOW + 900_000) } else { None };
                let step = black_box(sol::after_result(black_box(e), outcome(i % 3, at), NOW + (i as i64 & 1023), NOW + 300_000));
                sum = sum.wrapping_add(step.paused as usize).wrapping_add(step.entry.failures).wrapping_add(step.entry.retry_at.unwrap_or(0) as usize);
            }
            sum
        });
    }
    #[cfg(any(lane_hand, piece_tail))]
    {
        // log_tail M: a 256 KiB log, 1000 calls; L: a 4 MiB log, 50 calls. ASCII lines, some Korean, an emoji now and then.
        let log = |bytes: usize| {
            let mut s = String::with_capacity(bytes + 64);
            let mut i = 0usize;
            while s.len() < bytes {
                if i % 10 == 0 { let _ = writeln!(s, "##[error] step {i} 실패했어 😀 at src/lib.rs:{}", i % 977); }
                else { let _ = writeln!(s, "2026-12-09T10:11:12.{:03}Z build output line {i} running cargo test --release", i % 1000); }
                i += 1;
            }
            s
        };
        let medium = log(256 * 1024);
        cell("log_tail M", rounds, || {
            let mut sum = 0usize;
            for _ in 0..1000 { let t = black_box(sol::log_tail(black_box(&medium))); sum += t.text.len() + t.dropped; }
            sum
        });
        let large = log(4 * 1024 * 1024);
        cell("log_tail L", rounds, || {
            let mut sum = 0usize;
            for _ in 0..50 { let t = black_box(sol::log_tail(black_box(&large))); sum += t.text.len() + t.dropped; }
            sum
        });
    }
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
