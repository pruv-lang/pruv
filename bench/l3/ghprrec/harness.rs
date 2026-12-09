#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Neutral case data; each lane's `ty` module turns it into that lane's records before any timed run.
#[derive(Clone)]
pub struct CheckD {
    pub object: bool, pub type_name: String, pub name: String, pub context: String, pub details_url: String,
    pub target_url: String, pub status: String, pub conclusion: String, pub state: String,
}
#[derive(Clone)]
pub struct PrD {
    pub number: Option<i64>, pub state: String, pub url: String, pub title: String, pub is_draft: bool, pub base_branch: String,
    pub head_oid: String, pub review_decision: String, pub mergeable: String, pub merge_state_status: String,
    pub merged_at: Option<String>, pub closed_at: Option<String>, pub updated_at: String, pub has_rollup: bool, pub checks: Vec<CheckD>,
}
#[derive(Clone)]
pub struct HeadD { pub owner: String, pub repo: String, pub head_ref: Option<String>, pub state: String, pub updated_at: String }

// What the port decided for one check / record, read back from any lane (outside timed runs).
pub struct CheckOut { pub item: usize, pub run: bool, pub name: String, pub run_id: Option<String>, pub job_id: Option<String>, pub required: &'static str, pub bucket: &'static str }
pub struct RecOut {
    pub number: i64, pub state: &'static str, pub url: String, pub title: String, pub is_draft: bool, pub base_branch: String,
    pub head_oid: String, pub review_decision: String, pub mergeable: String, pub merge_state_status: String,
    pub merged_at: Option<String>, pub closed_at: Option<String>, pub updated_at: String, pub checks: Vec<CheckOut>,
    pub summary: &'static str, pub counts: [i64; 6], pub folder: Option<String>, pub pending: bool, pub jobs: Vec<String>,
}

macro_rules! names_of {
    ($sol:ident) => {
        fn state_name(s: $sol::State) -> &'static str { match s { $sol::State::Open => "OPEN", $sol::State::Closed => "CLOSED", $sol::State::Merged => "MERGED" } }
        fn required_name(r: $sol::Required) -> &'static str { match r { $sol::Required::Yes => "true", $sol::Required::No => "false", $sol::Required::Unknown => "unknown" } }
        fn bucket_name(b: $sol::Bucket) -> &'static str {
            match b { $sol::Bucket::Pass => "pass", $sol::Bucket::Fail => "fail", $sol::Bucket::Pending => "pending",
                $sol::Bucket::Cancel => "cancel", $sol::Bucket::Skip => "skip", $sol::Bucket::Unknown => "unknown" }
        }
        fn summary_name(s: $sol::SummaryKind) -> &'static str {
            match s { $sol::SummaryKind::Unknown => "unknown", $sol::SummaryKind::NoChecks => "none", $sol::SummaryKind::Fail => "fail",
                $sol::SummaryKind::Pending => "pending", $sol::SummaryKind::Cancel => "cancel", $sol::SummaryKind::Pass => "pass",
                $sol::SummaryKind::SkipOnly => "skip-only" }
        }
    };
}

// hand: slices, Option<&[String]> names and Option<PrRecord>; rs/rust: the crate records behind `&Vec`, names as
// Vec + known flag, a `found` record; rs/llvm: pruv_elements records in PruvOwned with owned ABI text.
#[cfg(lane_hand)]
mod ty {
    use super::{sol, CheckD, CheckOut, HeadD, PrD, RecOut};
    use sol::{CheckKind, RawCheck, RawHead, RawPr};
    names_of!(sol);
    pub type Pr = RawPr;
    pub type Heads = Vec<RawHead>;
    pub type Names = Option<Vec<String>>;
    pub type Rec = Option<sol::PrRecord>;
    pub fn pr(p: &PrD) -> Pr {
        RawPr { number: p.number, state: p.state.clone(), url: p.url.clone(), title: p.title.clone(), is_draft: p.is_draft,
            base_branch: p.base_branch.clone(), head_oid: p.head_oid.clone(), review_decision: p.review_decision.clone(),
            mergeable: p.mergeable.clone(), merge_state_status: p.merge_state_status.clone(), merged_at: p.merged_at.clone(),
            closed_at: p.closed_at.clone(), updated_at: p.updated_at.clone(), has_rollup: p.has_rollup,
            checks: p.checks.iter().map(raw_check).collect() }
    }
    fn raw_check(c: &CheckD) -> RawCheck {
        RawCheck { object: c.object, type_name: c.type_name.clone(), name: c.name.clone(), context: c.context.clone(),
            details_url: c.details_url.clone(), target_url: c.target_url.clone(), status: c.status.clone(),
            conclusion: c.conclusion.clone(), state: c.state.clone() }
    }
    pub fn heads(list: &[HeadD]) -> Heads {
        list.iter().map(|h| RawHead { owner: h.owner.clone(), repo: h.repo.clone(), head_ref: h.head_ref.clone(),
            state: h.state.clone(), updated_at: h.updated_at.clone() }).collect()
    }
    pub fn names(list: Option<&[String]>) -> Names { list.map(|l| l.to_vec()) }
    pub fn record(p: &Pr, names: &Names, folder: &str) -> Rec { sol::pr_record(p, names.as_deref(), folder) }
    pub fn found(r: &Rec) -> bool { r.is_some() }
    pub fn record_checks(r: &Rec) -> usize { r.as_ref().map_or(0, |r| r.checks.len()) }
    pub fn mine(prs: &Heads, repo: &str, branch: &str) -> Vec<usize> { sol::mine_order(prs, repo, branch) }
    pub fn pending_of(r: &Rec) -> bool { r.as_ref().is_some_and(|r| sol::is_pending(&r.checks)) }
    pub fn jobs_of(r: &Rec) -> usize { r.as_ref().map_or(0, |r| sol::job_ids(&r.checks).len()) }
    pub fn out(r: Rec) -> Option<RecOut> {
        let r = r?;
        let pending = sol::is_pending(&r.checks);
        let jobs = sol::job_ids(&r.checks);
        let s = &r.summary;
        Some(RecOut { number: r.number, state: state_name(r.state), url: r.url, title: r.title, is_draft: r.is_draft,
            base_branch: r.base_branch, head_oid: r.head_oid, review_decision: r.review_decision, mergeable: r.mergeable,
            merge_state_status: r.merge_state_status, merged_at: r.merged_at, closed_at: r.closed_at, updated_at: r.updated_at,
            checks: r.checks.into_iter().map(|c| CheckOut { item: c.item, run: c.kind == CheckKind::CheckRun, name: c.name,
                run_id: c.run_id, job_id: c.job_id, required: required_name(c.required), bucket: bucket_name(c.bucket) }).collect(),
            summary: summary_name(s.kind), counts: [s.pass as i64, s.fail as i64, s.pending as i64, s.cancel as i64, s.skip as i64, s.unknown as i64],
            folder: r.folder, pending, jobs })
    }
}
#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::{sol, CheckD, CheckOut, HeadD, PrD, RecOut};
    use sol::{CheckKind, RawCheck, RawHead, RawPr};
    names_of!(sol);
    pub type Pr = RawPr;
    pub type Heads = Vec<RawHead>;
    pub type Names = Option<Vec<String>>;
    pub type Rec = sol::PrRecord;
    pub fn pr(p: &PrD) -> Pr {
        RawPr { number: p.number, state: p.state.clone(), url: p.url.clone(), title: p.title.clone(), is_draft: p.is_draft,
            base_branch: p.base_branch.clone(), head_oid: p.head_oid.clone(), review_decision: p.review_decision.clone(),
            mergeable: p.mergeable.clone(), merge_state_status: p.merge_state_status.clone(), merged_at: p.merged_at.clone(),
            closed_at: p.closed_at.clone(), updated_at: p.updated_at.clone(), has_rollup: p.has_rollup,
            checks: p.checks.iter().map(raw_check).collect() }
    }
    fn raw_check(c: &CheckD) -> RawCheck {
        RawCheck { object: c.object, type_name: c.type_name.clone(), name: c.name.clone(), context: c.context.clone(),
            details_url: c.details_url.clone(), target_url: c.target_url.clone(), status: c.status.clone(),
            conclusion: c.conclusion.clone(), state: c.state.clone() }
    }
    pub fn heads(list: &[HeadD]) -> Heads {
        list.iter().map(|h| RawHead { owner: h.owner.clone(), repo: h.repo.clone(), head_ref: h.head_ref.clone(),
            state: h.state.clone(), updated_at: h.updated_at.clone() }).collect()
    }
    pub fn names(list: Option<&[String]>) -> Names { list.map(|l| l.to_vec()) }
    // Boundary: Option<&[String]> -> Vec + known flag (LMAPVN-G2: Some binder elements cannot be borrowed set keys).
    pub fn record(p: &Pr, names: &Names, folder: &str) -> Rec {
        static EMPTY: Vec<String> = Vec::new();
        match names { Some(n) => sol::pr_record(p, n, true, folder), None => sol::pr_record(p, &EMPTY, false, folder) }
    }
    pub fn found(r: &Rec) -> bool { r.found }
    pub fn record_checks(r: &Rec) -> usize { r.checks.len() }
    pub fn mine(prs: &Heads, repo: &str, branch: &str) -> Vec<usize> { sol::mine_order(prs, repo, branch) }
    pub fn pending_of(r: &Rec) -> bool { r.found && sol::is_pending(&r.checks) }
    pub fn jobs_of(r: &Rec) -> usize { if r.found { sol::job_ids(&r.checks).len() } else { 0 } }
    pub fn out(r: Rec) -> Option<RecOut> {
        if !r.found { return None; }
        let pending = sol::is_pending(&r.checks);
        let jobs = sol::job_ids(&r.checks);
        Some(RecOut { number: r.number, state: state_name(r.state), url: r.url, title: r.title, is_draft: r.is_draft,
            base_branch: r.base_branch, head_oid: r.head_oid, review_decision: r.review_decision, mergeable: r.mergeable,
            merge_state_status: r.merge_state_status, merged_at: r.merged_at, closed_at: r.closed_at, updated_at: r.updated_at,
            checks: r.checks.into_iter().map(|c| CheckOut { item: c.item, run: c.kind == CheckKind::CheckRun, name: c.name,
                run_id: c.run_id, job_id: c.job_id, required: required_name(c.required), bucket: bucket_name(c.bucket) }).collect(),
            summary: summary_name(r.summary), counts: [r.pass, r.fail, r.pending, r.cancel, r.skip, r.unknown],
            folder: r.folder, pending, jobs })
    }
}
#[cfg(lane_llvm)]
mod ty {
    use super::{sol, CheckOut, HeadD, PrD, RecOut};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    mod n { pub use super::e::{Bucket, Required, State, SummaryKind}; }
    names_of!(n);
    pub type Pr = e::RawPr;
    pub type Heads = PruvOwned<e::RawHead>;
    pub type Names = Option<Vec<String>>;
    pub type Rec = e::PrRecord;
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    fn opt(s: &Option<String>) -> PruvOption<PruvText> { match s { Some(v) => PruvOption::Some(text(v)), None => PruvOption::None } }
    fn back(s: &PruvOption<PruvText>) -> Option<String> { match s { PruvOption::Some(v) => Some(v.as_str().to_string()), PruvOption::None => None } }
    pub fn pr(p: &PrD) -> Pr {
        let mut checks = PruvOwned::with_capacity(p.checks.len());
        for c in &p.checks {
            checks.push(e::RawCheck { object: c.object, type_name: text(&c.type_name), name: text(&c.name), context: text(&c.context),
                details_url: text(&c.details_url), target_url: text(&c.target_url), status: text(&c.status),
                conclusion: text(&c.conclusion), state: text(&c.state) });
        }
        e::RawPr { number: match p.number { Some(n) => PruvOption::Some(n), None => PruvOption::None }, state: text(&p.state),
            url: text(&p.url), title: text(&p.title), is_draft: p.is_draft, base_branch: text(&p.base_branch), head_oid: text(&p.head_oid),
            review_decision: text(&p.review_decision), mergeable: text(&p.mergeable), merge_state_status: text(&p.merge_state_status),
            merged_at: opt(&p.merged_at), closed_at: opt(&p.closed_at), updated_at: text(&p.updated_at), has_rollup: p.has_rollup, checks }
    }
    pub fn heads(list: &[HeadD]) -> Heads {
        let mut out = PruvOwned::with_capacity(list.len());
        for h in list {
            out.push(e::RawHead { owner: text(&h.owner), repo: text(&h.repo), head_ref: opt(&h.head_ref), state: text(&h.state),
                updated_at: text(&h.updated_at) });
        }
        out
    }
    pub fn names(list: Option<&[String]>) -> Names { list.map(|l| l.to_vec()) }
    pub fn record(p: &Pr, names: &Names, folder: &str) -> Rec {
        match names { Some(n) => sol::pr_record(p, n, true, folder), None => sol::pr_record(p, &[], false, folder) }
    }
    pub fn found(r: &Rec) -> bool { r.found }
    pub fn record_checks(r: &Rec) -> usize { r.checks.len() }
    pub fn mine(prs: &Heads, repo: &str, branch: &str) -> Vec<usize> { sol::mine_order(prs, repo, branch).as_slice().to_vec() }
    pub fn pending_of(r: &Rec) -> bool { r.found && sol::is_pending(&r.checks) }
    pub fn jobs_of(r: &Rec) -> usize { if r.found { sol::job_ids(&r.checks).len() } else { 0 } }
    pub fn out(r: Rec) -> Option<RecOut> {
        if !r.found { return None; }
        let pending = sol::is_pending(&r.checks);
        let jobs = sol::job_ids(&r.checks);
        let checks = r.checks.as_slice().iter().map(|c| CheckOut { item: c.item, run: matches!(c.kind, e::CheckKind::CheckRun),
            name: c.name.as_str().to_string(), run_id: back(&c.run_id), job_id: back(&c.job_id), required: required_name(c.required),
            bucket: bucket_name(c.bucket) }).collect();
        Some(RecOut { number: r.number, state: state_name(r.state), url: r.url.as_str().to_string(), title: r.title.as_str().to_string(),
            is_draft: r.is_draft, base_branch: r.base_branch.as_str().to_string(), head_oid: r.head_oid.as_str().to_string(),
            review_decision: r.review_decision.as_str().to_string(), mergeable: r.mergeable.as_str().to_string(),
            merge_state_status: r.merge_state_status.as_str().to_string(), merged_at: back(&r.merged_at), closed_at: back(&r.closed_at),
            updated_at: r.updated_at.as_str().to_string(), checks, summary: summary_name(r.summary),
            counts: [r.pass, r.fail, r.pending, r.cancel, r.skip, r.unknown], folder: back(&r.folder), pending, jobs })
    }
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
    fn opt_int(&mut self) -> Option<i64> { if self.none() { None } else { Some(self.token().parse().unwrap()) } }
    fn names(&mut self) -> Option<Vec<String>> {
        if self.none() { return None; }
        let n = self.number();
        Some((0..n).map(|_| self.text()).collect())
    }
    fn pr(&mut self) -> PrD {
        let number = self.opt_int();
        let (state, url, title) = (self.text(), self.text(), self.text());
        let is_draft = self.flag();
        let (base_branch, head_oid, review_decision, mergeable, merge_state_status) = (self.text(), self.text(), self.text(), self.text(), self.text());
        let (merged_at, closed_at, updated_at) = (self.opt(), self.opt(), self.text());
        let has_rollup = self.flag();
        let n = self.number();
        let checks = (0..n).map(|_| CheckD { object: self.flag(), type_name: self.text(), name: self.text(), context: self.text(),
            details_url: self.text(), target_url: self.text(), status: self.text(), conclusion: self.text(), state: self.text() }).collect();
        PrD { number, state, url, title, is_draft, base_branch, head_oid, review_decision, mergeable, merge_state_status, merged_at,
            closed_at, updated_at, has_rollup, checks }
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }
fn some_text(t: &str) -> Option<&str> { if t.is_empty() { None } else { Some(t) } }

// Host side of interpretCheck / prRecord: the pass-through fields come from the raw item the port names by `item`
// (url by kind, status / conclusion / state when non-empty), then the record line in the judge's format.
fn record_line(r: &RecOut, raw: &PrD) -> String {
    let checks: Vec<String> = r.checks.iter().map(|c| {
        let item = &raw.checks[c.item];
        let url = if c.run { &item.details_url } else { &item.target_url };
        [if c.run { "check-run" } else { "status-context" }.to_string(), hex(&c.name), opt_hex(some_text(url)),
            opt_hex(some_text(&item.status)), opt_hex(some_text(&item.conclusion)), opt_hex(some_text(&item.state)),
            opt_hex(c.run_id.as_deref()), opt_hex(c.job_id.as_deref()), c.required.to_string(), c.bucket.to_string()].join(",")
    }).collect();
    let jobs: Vec<String> = r.jobs.iter().map(|j| hex(j)).collect();
    let counts: Vec<String> = r.counts.iter().map(|n| n.to_string()).collect();
    [r.number.to_string(), r.state.to_string(), hex(&r.url), hex(&r.title), r.is_draft.to_string(), hex(&r.base_branch),
        hex(&r.head_oid), hex(&r.review_decision), hex(&r.mergeable), hex(&r.merge_state_status), opt_hex(r.merged_at.as_deref()),
        opt_hex(r.closed_at.as_deref()), hex(&r.updated_at), r.summary.to_string(), counts.join(","), opt_hex(r.folder.as_deref()),
        if checks.is_empty() { "-".to_string() } else { checks.join(";") }, r.pending.to_string(),
        if jobs.is_empty() { "-".to_string() } else { jobs.join(",") }].join("|")
}

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "P" => {
            let names_list = t_.names();
            let folder = t_.text();
            let raw = t_.pr();
            match out(record(&pr(&raw), &names(names_list.as_deref()), &folder)) { Some(r) => record_line(&r, &raw), None => "~".to_string() }
        }
        "R" => {
            let head_repo = t_.text();
            let head_branch = t_.text();
            let folder = t_.text();
            let n = t_.number();
            let mut list = Vec::with_capacity(n);
            for _ in 0..n {
                let head = HeadD { owner: t_.text(), repo: t_.text(), head_ref: t_.opt(), state: String::new(), updated_at: String::new() };
                let names_list = t_.names();
                let raw = t_.pr();
                list.push((HeadD { state: raw.state.clone(), updated_at: raw.updated_at.clone(), ..head }, names_list, raw));
            }
            let hs: Vec<HeadD> = list.iter().map(|(h, _, _)| h.clone()).collect();
            // Host loop of readPrs: visit `mine` in the port's order; the host asks requiredNames for OPEN PRs only
            // (names arrive already resolved per PR) and keeps the records the port found.
            let mut rows = Vec::new();
            for i in mine(&heads(&hs), &head_repo, &head_branch) {
                let (_, names_list, raw) = &list[i];
                if let Some(r) = out(record(&pr(raw), &names(names_list.as_deref()), &folder)) { rows.push(record_line(&r, raw)); }
            }
            if rows.is_empty() { "-".to_string() } else { rows.join(" ; ") }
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

fn smoke_pr(n: usize, salt: usize, done: bool) -> PrD {
    let checks = (0..n).map(|i| {
        let k = (i * 7919 + salt * 104729) % 1_000_003;
        let run = i % 4 != 3;
        CheckD { object: true, type_name: if run { "CheckRun" } else { "StatusContext" }.to_string(),
            name: format!("build ({}) / job-{}", ["linux", "mac", "windows"][i % 3], i % 17), context: format!("ci/ext-{}", i % 9),
            details_url: if i % 5 == 0 { String::new() } else { format!("https://github.com/owner/repo/actions/runs/{}/job/{}", 900_000 + k, 5_000_000 + i % 23) },
            target_url: format!("https://ci.example.com/build/{k}"),
            status: if done { "COMPLETED".to_string() } else { ["COMPLETED", "IN_PROGRESS", "completed"][i % 3].to_string() },
            conclusion: ["SUCCESS", "FAILURE", "SKIPPED", "CANCELLED", ""][i % 5].to_string(),
            state: if done { "SUCCESS".to_string() } else { ["SUCCESS", "PENDING", "ERROR"][i % 3].to_string() } }
    }).collect();
    PrD { number: Some(100 + salt as i64), state: ["OPEN", "CLOSED", "MERGED"][salt % 3].to_string(),
        url: format!("https://github.com/base/repo/pull/{}", 100 + salt), title: format!("Feature work number {salt}"), is_draft: salt % 5 == 0,
        base_branch: "main".to_string(), head_oid: format!("{:040x}", salt * 7919), review_decision: "APPROVED".to_string(),
        mergeable: "MERGEABLE".to_string(), merge_state_status: "CLEAN".to_string(),
        merged_at: if salt % 3 == 2 { Some("2026-12-01T10:00:00Z".to_string()) } else { None }, closed_at: None,
        updated_at: format!("2026-12-{:02}T{:02}:00:00Z", 1 + salt % 28, salt % 24), has_rollup: true, checks }
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // pr record M: 100000 calls over 64 PRs of 40 checks, 8 required names when known.
    let required: Vec<String> = (0..8).map(|i| format!("build ({}) / job-{}", ["linux", "mac", "windows"][i % 3], i)).collect();
    let prs: Vec<(Pr, Names)> = (0..64usize).map(|s| (pr(&smoke_pr(40, s, false)), names(if s % 3 == 0 { Some(&required[..]) } else { None }))).collect();
    cell("pr record M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize {
            let (p, n) = &prs[i % 64];
            let r = black_box(record(black_box(p), n, "/work/folder"));
            sum += found(&r) as usize + record_checks(&r);
        }
        sum
    });
    // mine order L: 10000 calls over 100 PR heads, half of them ours.
    let hs: Vec<HeadD> = (0..100usize).map(|i| HeadD {
        owner: if i % 2 == 0 { "Head".to_string() } else { format!("fork{i}") }, repo: "Repo".to_string(),
        head_ref: if i % 7 == 0 { None } else { Some("feature".to_string()) }, state: ["OPEN", "CLOSED", "MERGED"][i % 3].to_string(),
        updated_at: format!("2026-{:02}-{:02}T{:02}:{:02}:00Z", 1 + (i * 7) % 12, 1 + (i * 13) % 28, (i * 5) % 24, i % 60) }).collect();
    let hl = heads(&hs);
    cell("mine order L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..10_000usize { let m = black_box(mine(black_box(&hl), "head/repo", "feature")); sum += m.len() + m.first().copied().unwrap_or(0); }
        sum
    });
    // is pending M: 1000000 calls, job ids M: 100000 calls, over 64 records of 200 checks (3 in 4 with nothing pending).
    let recs: Vec<Rec> = (0..64usize).map(|s| record(&pr(&smoke_pr(200, s, s % 4 != 0)), &None, "")).collect();
    cell("is pending M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(pending_of(black_box(&recs[i % 64]))) as usize; }
        sum
    });
    cell("job ids M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { sum += black_box(jobs_of(black_box(&recs[i % 64]))); }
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
