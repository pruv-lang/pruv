#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Neutral case data (what the host read from the session store); each lane's `ty` module turns it into that lane's
// records before any timed run.
#[derive(Clone)]
pub struct LinkD { pub host: Option<String>, pub repo: Option<String>, pub number: Option<i64>, pub title: Option<String>, pub url: Option<String> }
#[derive(Clone)]
pub struct ExtD {
    pub source: Option<String>, pub key: Option<String>, pub title: Option<String>, pub url: Option<String>,
    pub origin: Option<String>, pub at: Option<String>,
}

// hand: slices of crate records; rs/rust: the crate records behind `&Vec`; rs/llvm: pruv_elements records in PruvOwned,
// Bases with owned ABI text. Draft / ExtDraft come back as plain Rust records on every lane.
#[cfg(not(lane_llvm))]
mod ty {
    use super::{sol, ExtD, LinkD};
    pub type Links = Vec<sol::Link>;
    pub type Exts = Vec<sol::ExtLink>;
    pub fn links(list: &[LinkD]) -> Links {
        list.iter().map(|l| sol::Link { host: l.host.clone(), repo: l.repo.clone(), number: l.number, title: l.title.clone(), url: l.url.clone() }).collect()
    }
    pub fn exts(list: &[ExtD]) -> Exts {
        list.iter().map(|l| sol::ExtLink { source: l.source.clone(), key: l.key.clone(), title: l.title.clone(), url: l.url.clone(),
            origin: l.origin.clone(), at: l.at.clone() }).collect()
    }
    pub fn needs(default_branch: &str, wanted: &str) -> bool { sol::needs_remote_check(default_branch, wanted) }
    pub fn bases(default_branch: &str, wanted: &str, on_remote: bool) -> (Vec<String>, String) {
        let b = sol::base_candidates(default_branch, wanted, on_remote);
        (b.base_branches, b.default_base)
    }
    pub fn bases_len(default_branch: &str, wanted: &str, on_remote: bool) -> usize {
        let b = sol::base_candidates(default_branch, wanted, on_remote);
        b.base_branches.len() + b.default_base.len()
    }
    pub fn draft(links: &Links, host: &str, base_repo: &str) -> Option<sol::Draft> { sol::draft_issue(links, host, base_repo) }
    pub fn ext(links: &Exts) -> Option<sol::ExtDraft> { sol::draft_ext_issue(links) }
    pub fn linear(s: &sol::Source) -> bool { matches!(s, sol::Source::Linear) }
}
#[cfg(lane_llvm)]
mod ty {
    use super::{sol, ExtD, LinkD};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    pub type Links = PruvOwned<e::Link>;
    pub type Exts = PruvOwned<e::ExtLink>;
    fn opt(s: &Option<String>) -> PruvOption<PruvText> { match s { Some(v) => PruvOption::Some(PruvOwned::from_str(v)), None => PruvOption::None } }
    pub fn links(list: &[LinkD]) -> Links {
        let mut out = PruvOwned::with_capacity(list.len());
        for l in list {
            out.push(e::Link { host: opt(&l.host), repo: opt(&l.repo),
                number: match l.number { Some(n) => PruvOption::Some(n), None => PruvOption::None }, title: opt(&l.title), url: opt(&l.url) });
        }
        out
    }
    pub fn exts(list: &[ExtD]) -> Exts {
        let mut out = PruvOwned::with_capacity(list.len());
        for l in list {
            out.push(e::ExtLink { source: opt(&l.source), key: opt(&l.key), title: opt(&l.title), url: opt(&l.url),
                origin: opt(&l.origin), at: opt(&l.at) });
        }
        out
    }
    pub fn needs(default_branch: &str, wanted: &str) -> bool { sol::needs_remote_check(default_branch, wanted) }
    pub fn bases(default_branch: &str, wanted: &str, on_remote: bool) -> (Vec<String>, String) {
        let b = sol::base_candidates(default_branch, wanted, on_remote);
        (b.base_branches.as_slice().iter().map(|t| t.as_str().to_string()).collect(), b.default_base.as_str().to_string())
    }
    pub fn bases_len(default_branch: &str, wanted: &str, on_remote: bool) -> usize {
        let b = sol::base_candidates(default_branch, wanted, on_remote);
        b.base_branches.len() + b.default_base.len()
    }
    pub fn draft(links: &Links, host: &str, base_repo: &str) -> Option<sol::Draft> { sol::draft_issue(links, host, base_repo) }
    pub fn ext(links: &Exts) -> Option<sol::ExtDraft> { sol::draft_ext_issue(links) }
    pub fn linear(s: &sol::Source) -> bool { matches!(s, sol::Source::Linear) }
}
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn hex(word: &str) -> String {
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn text(&mut self) -> String { Self::hex(self.token()) }
    fn opt(&mut self) -> Option<String> { let w = self.token(); if w == "~" { None } else { Some(Self::hex(w)) } }
    fn int(&mut self) -> Option<i64> { let w = self.token(); if w == "~" { None } else { Some(w.parse().unwrap()) } }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// Wire (texts are UTF-8 hex, `-` empty, `~` absent): `B default wanted onRemote` is the host flow (ask git only when
// needs_remote_check holds, then base_candidates); `D host baseRepo n (host repo number title url)*` draftIssue;
// `E n (source key title url origin at)*` draftExtIssue. Answers: `asked n branch* default`, `~` undefined, or the fields.
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "B" => {
            let default_branch = t.text();
            let wanted = t.text();
            let remote = t.number() == 1;
            let asked = needs(&default_branch, &wanted);
            let (branches, default_base) = bases(&default_branch, &wanted, asked && remote);
            let mut out = format!("{} {}", asked as u8, branches.len());
            for b in &branches { write!(out, " {}", hex(b)).unwrap(); }
            write!(out, " {}", hex(&default_base)).unwrap();
            out
        }
        "D" => {
            let host = t.text();
            let base_repo = t.text();
            let n = t.number();
            let list: Vec<LinkD> = (0..n).map(|_| LinkD { host: t.opt(), repo: t.opt(), number: t.int(), title: t.opt(), url: t.opt() }).collect();
            let lane = links(&list);
            match draft(&lane, &host, &base_repo) {
                None => "~".to_string(),
                Some(d) => format!("{} {} {} {} {} {}", hex(&d.host), hex(&d.repo), d.number, hex(&d.title), hex(&d.url), d.same_repo as u8),
            }
        }
        "E" => {
            let n = t.number();
            let list: Vec<ExtD> = (0..n).map(|_| ExtD { source: t.opt(), key: t.opt(), title: t.opt(), url: t.opt(), origin: t.opt(), at: t.opt() }).collect();
            let lane = exts(&list);
            match ext(&lane) {
                None => "~".to_string(),
                Some(d) => format!("{} {} {} {} {} {}", if linear(&d.source) { "linear" } else { "jira" }, hex(&d.key), hex(&d.title),
                    hex(&d.url), hex(&d.origin), hex(&d.at)),
            }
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

fn some(s: &str) -> Option<String> { Some(s.to_string()) }

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // draft_issue M: 1000000 calls over 4 lists of 64 links, the only usable one last (the others miss one condition each).
    let lists: Vec<Links> = (0..4usize).map(|s| {
        let mut list: Vec<LinkD> = (0..63usize).map(|i| {
            let number = match i % 5 { 0 => None, 1 => Some(0), 2 => Some(2_147_483_648), _ => Some((i + s) as i64 + 1) };
            LinkD { host: if i % 5 == 3 { None } else { some("github.com") }, repo: if i % 5 == 4 { None } else { some("owner/repo") },
                number, title: some("A title"), url: None }
        }).collect();
        list.push(LinkD { host: some(if s % 2 == 0 { "GitHub.com" } else { "ghe.example.com" }), repo: some("Owner/Repo-Name"),
            number: Some(1234 + s as i64), title: some("Fix the \u{d55c}\u{ae00} title of the issue"), url: some("https://github.com/owner/repo/issues/1234") });
        links(&list)
    }).collect();
    cell("draft_issue M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let d = black_box(draft(black_box(&lists[i % 4]), "github.com", "owner/repo-name"));
            sum += d.map_or(0, |d| d.number as usize + d.same_repo as usize + d.title.len());
        }
        sum
    });
    // draft_ext_issue M: 1000000 calls over 4 lists of 64 links, the only usable one last.
    let ext_lists: Vec<Exts> = (0..4usize).map(|s| {
        let mut list: Vec<ExtD> = (0..63usize).map(|i| match i % 4 {
            0 => ExtD { source: None, key: some("ABC-1"), title: some("t"), url: None, origin: None, at: None },
            1 => ExtD { source: some("github"), key: some("ABC-1"), title: some("t"), url: None, origin: None, at: None },
            2 => ExtD { source: some("linear"), key: some(""), title: some("t"), url: None, origin: None, at: None },
            _ => ExtD { source: some("jira"), key: None, title: some("t"), url: None, origin: None, at: None },
        }).collect();
        list.push(ExtD { source: some(if s % 2 == 0 { "linear" } else { "jira" }), key: Some(format!("ENG-{}", 100 + s)),
            title: some("Ship the \u{d55c}\u{ae00} draft"), url: some("https://linear.app/team/issue/ENG-100"),
            origin: some("https://linear.app"), at: some("2026-12-09T10:00:00.000Z") });
        exts(&list)
    }).collect();
    cell("draft_ext_issue M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let d = black_box(ext(black_box(&ext_lists[i % 4])));
            sum += d.map_or(0, |d| d.key.len() + d.title.len() + d.at.len() + linear(&d.source) as usize);
        }
        sum
    });
    // base_candidates S: 10000000 host flows (needs_remote_check, then base_candidates) over 4 branch pairs.
    let pairs: [(&str, &str, bool); 4] = [("main", "  feature/vq-draft \n", true), ("main", "main", true), ("develop", "", false),
        ("main", "\u{3000}release/2026-12\u{feff}", false)];
    cell("base_candidates S", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000_000usize {
            let (d, w, remote) = pairs[i % 4];
            let asked = needs(black_box(d), black_box(w));
            sum += black_box(bases_len(d, w, asked && remote));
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
