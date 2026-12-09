#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// One record as the cases and cells give it; `lane` turns it into each lane's Rec (hand / rs/rust: plain Rust
// structs, rs/llvm: PruvOwned elements with PruvText fields) outside the timed loop.
#[derive(Clone)]
struct HRec {
    id: String,
    folder: String,
    claude: Option<String>,
    enabled: bool,
    global: bool,
    codex: bool,
    project: Option<String>,
    in_run: bool,
    key: Option<String>,
    cpath: Option<String>,
    copies: Vec<(String, String)>,
}

#[cfg(not(lane_llvm))]
mod lane {
    use super::{sol, HRec};
    pub type Recs = Vec<sol::Rec>;
    pub type Copies = Vec<sol::Copy>;
    pub type Targets = Vec<sol::Target>;
    pub type Keys = sol::Keys;
    pub fn build(v: &[HRec]) -> (Recs, Copies) {
        let mut copies = Vec::new();
        let recs = v.iter().map(|r| {
            let lo = copies.len();
            for (a, d) in &r.copies { copies.push(sol::Copy { account: a.clone(), dest: d.clone() }); }
            sol::Rec { id: r.id.clone(), enabled: r.enabled, global: r.global, claude: r.claude.clone(), codex: r.codex,
                       project: r.project.clone(), in_run: r.in_run, folder: r.folder.clone(), claude_key: r.key.clone(),
                       codex_path: r.cpath.clone(), copy_lo: lo, copy_hi: copies.len() }
        }).collect();
        (recs, copies)
    }
    #[cfg(lane_hand)]
    fn acct(a: &Option<String>) -> Option<&str> { a.as_deref() }
    #[cfg(not(lane_hand))]
    fn acct(a: &Option<String>) -> &Option<String> { a }
    pub fn engine(e: u8) -> Option<sol::Engine> { match e { 1 => Some(sol::Engine::Claude), 2 => Some(sol::Engine::Codex), _ => None } }
    pub fn pending(r: &Recs, c: &Copies, a: &str, h: &Vec<String>) -> Vec<String> { sol::pending_copies(r, c, a, h) }
    pub fn targets(r: &Recs, c: &Copies, scoped: bool, a: &Option<String>) -> Targets { sol::name_targets(r, c, scoped, acct(a)) }
    pub fn targets_len(t: &Targets) -> usize { t.len() }
    pub fn targets_back(t: &Targets) -> Vec<(String, String, String)> {
        t.iter().map(|x| (x.dest.clone(), x.root.clone(), x.folder.clone())).collect()
    }
    pub fn keys(r: &Recs, c: &Copies, nd: &Vec<String>, nk: &Vec<String>, run: bool, e: u8, a: &Option<String>) -> Keys {
        sol::disable_keys(r, c, nd, nk, run, engine(e), acct(a))
    }
    pub fn keys_len(k: &Keys) -> usize { k.claude.len() * 65536 + k.codex.len() }
    pub fn keys_back(k: &Keys) -> (Vec<String>, Vec<String>) { (k.claude.clone(), k.codex.clone()) }
}

#[cfg(lane_llvm)]
mod lane {
    use super::{sol, HRec};
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    pub type Recs = PruvOwned<e::Rec>;
    pub type Copies = PruvOwned<e::Copy>;
    pub type Targets = PruvOwned<e::Target>;
    pub type Keys = e::Keys;
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn os(x: &Option<String>) -> O<PruvText> { match x { Some(v) => O::Some(s(v)), None => O::None } }
    pub fn build(v: &[HRec]) -> (Recs, Copies) {
        let total: usize = v.iter().map(|r| r.copies.len()).sum();
        let mut copies = PruvOwned::with_capacity(total.max(1));
        let mut recs = PruvOwned::with_capacity(v.len().max(1));
        for r in v {
            let lo = copies.len();
            for (a, d) in &r.copies { copies.push(e::Copy { account: s(a), dest: s(d) }); }
            recs.push(e::Rec { id: s(&r.id), enabled: r.enabled, global: r.global, claude: os(&r.claude), codex: r.codex,
                               project: os(&r.project), in_run: r.in_run, folder: s(&r.folder), claude_key: os(&r.key),
                               codex_path: os(&r.cpath), copy_lo: lo, copy_hi: copies.len() });
        }
        (recs, copies)
    }
    pub fn engine(x: u8) -> Option<sol::Engine> { match x { 1 => Some(sol::Engine::Claude), 2 => Some(sol::Engine::Codex), _ => None } }
    pub fn pending(r: &Recs, c: &Copies, a: &str, h: &Vec<String>) -> Vec<String> { sol::pending_copies(r, c, a, h) }
    pub fn targets(r: &Recs, c: &Copies, scoped: bool, a: &Option<String>) -> Targets { sol::name_targets(r, c, scoped, a) }
    pub fn targets_len(t: &Targets) -> usize { t.len() }
    pub fn targets_back(t: &Targets) -> Vec<(String, String, String)> {
        t.as_slice().iter().map(|x| (x.dest.as_str().to_string(), x.root.as_str().to_string(), x.folder.as_str().to_string())).collect()
    }
    pub fn keys(r: &Recs, c: &Copies, nd: &Vec<String>, nk: &Vec<String>, run: bool, x: u8, a: &Option<String>) -> Keys {
        sol::disable_keys(r, c, nd, nk, run, engine(x), a)
    }
    pub fn keys_len(k: &Keys) -> usize { k.claude.len() * 65536 + k.codex.len() }
    pub fn keys_back(k: &Keys) -> (Vec<String>, Vec<String>) {
        (k.claude.as_slice().iter().map(|x| x.as_str().to_string()).collect(),
         k.codex.as_slice().iter().map(|x| x.as_str().to_string()).collect())
    }
}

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
        let bytes: Vec<u8> = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn opt(&mut self) -> Option<String> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.text()) }
    }
    fn texts(&mut self) -> Vec<String> { let n = self.number(); (0..n).map(|_| self.text()).collect() }
    fn recs(&mut self) -> Vec<HRec> {
        let n = self.number();
        (0..n).map(|_| {
            let id = self.text();
            let folder = self.text();
            let claude = self.opt();
            let (enabled, global, codex) = (self.flag(), self.flag(), self.flag());
            let project = self.opt();
            let in_run = self.flag();
            let key = self.opt();
            let cpath = self.opt();
            let m = self.number();
            let copies = (0..m).map(|_| { let a = self.text(); (a, self.text()) }).collect();
            HRec { id, folder, claude, enabled, global, codex, project, in_run, key, cpath, copies }
        }).collect()
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn list(items: &[String]) -> String {
    if items.is_empty() { ".".to_string() } else { items.iter().map(|x| hex(x)).collect::<Vec<_>>().join(",") }
}

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let recs = t.recs();
    let (r, c) = lane::build(&recs);
    match op.as_str() {
        "P" => {
            let account = t.text();
            let handled = t.texts();
            list(&lane::pending(&r, &c, &account, &handled))
        }
        "T" => {
            let scoped = t.flag();
            let account = t.opt();
            let out = lane::targets_back(&lane::targets(&r, &c, scoped, &account));
            if out.is_empty() { return ".".to_string(); }
            out.iter().map(|(d, root, f)| format!("{}:{}:{}", hex(d), hex(root), hex(f))).collect::<Vec<_>>().join(",")
        }
        "K" => {
            let run = t.flag();
            let engine = match t.token() { "-" => 0, "claude" => 1, "codex" => 2, other => panic!("engine {other}") };
            let account = t.opt();
            let n = t.number();
            let mut nd = Vec::with_capacity(n);
            let mut nk = Vec::with_capacity(n);
            for _ in 0..n { nd.push(t.text()); nk.push(t.text()); }
            let (claude, codex) = lane::keys_back(&lane::keys(&r, &c, &nd, &nk, run, engine, &account));
            format!("{}|{}", list(&claude), list(&codex))
        }
        other => panic!("op {other}"),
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


fn account(k: usize) -> String { format!("acc_{k:016x}") }

// Records of the cells: 30% disabled, 1/3 global with `copies` account copies each, the rest project records
// (3/4 in the run folder), stored keys and codex paths on every record.
fn cell_recs(n: usize, copies: usize) -> Vec<HRec> {
    (0..n).map(|i| HRec {
        id: format!("skill-{i:08x}-0000-4000-8000-000000000000"),
        folder: format!("skill{i}"),
        claude: Some(format!("/Users/me/.claude/skills/skill{i}")),
        enabled: i % 10 >= 3,
        global: i % 3 == 0,
        codex: i % 2 == 0,
        project: if i % 3 == 0 { None } else { Some(format!("/Users/me/Projects/p{}", i % 16)) },
        in_run: i % 4 != 0,
        key: Some(format!("skill{i}")),
        cpath: Some(format!("/Users/me/.agents/skills/skill{i}/SKILL.md")),
        copies: if i % 3 == 0 {
            (0..copies).map(|k| (account(k), format!("/Users/me/Library/lair/engine-homes/claude/{}/skills/skill{i}", account(k)))).collect()
        } else { Vec::new() },
    }).collect()
}

// Current names read for each copy of a disabled record: unchanged (= the stored key) for 2 of 3, renamed otherwise.
fn cell_names(recs: &[HRec]) -> (Vec<String>, Vec<String>) {
    let mut nd = Vec::new();
    let mut nk = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        if r.enabled { continue; }
        let mut dests = vec![r.claude.clone().unwrap()];
        dests.extend(r.copies.iter().take(2).map(|(_, d)| d.clone()));
        for (j, d) in dests.into_iter().enumerate() {
            nd.push(d);
            nk.push(if (i + j) % 3 == 2 { format!("renamed{i}-{j}") } else { format!("skill{i}") });
        }
    }
    (nd, nk)
}

fn smoke(rounds: usize) {
    let recs = cell_recs(2048, 2);
    let (r, c) = lane::build(&recs);
    let (nd, nk) = cell_names(&recs);
    let acct = Some(account(1));
    cell("disable_keys M", rounds, || {
        let mut sum = 0usize;
        for i in 0..RUNS_KEYS_M { sum += lane::keys_len(&black_box(lane::keys(black_box(&r), &c, &nd, &nk, true, (i % 3) as u8, &acct))); }
        sum
    });
    let big = cell_recs(2048, 64);
    let (rb, cb) = lane::build(&big);
    let (ndb, nkb) = cell_names(&big);
    let acct_l = Some(account(63));
    cell("disable_keys L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..RUNS_KEYS_L { sum += lane::keys_len(&black_box(lane::keys(black_box(&rb), &cb, &ndb, &nkb, true, 1, &acct_l))); }
        sum
    });
    cell("name_targets M", rounds, || {
        let mut sum = 0usize;
        for i in 0..RUNS_TARGETS_M {
            let scoped = i % 2 == 0;
            sum += lane::targets_len(&black_box(lane::targets(black_box(&r), &c, scoped, &acct)));
        }
        sum
    });
    // 4096 handled keys: half hit the global records (id|account), half are other accounts.
    let handled: Vec<String> = (0..4096usize).map(|k| {
        let i = (k / 2) * 3 % 2048;
        format!("{}|{}", recs[i].id, if k % 2 == 0 { account(5) } else { account(6 + k % 7) })
    }).collect();
    let pend = account(5);
    cell("pending_copies M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..RUNS_PENDING_M { sum += black_box(lane::pending(black_box(&r), &c, &pend, &handled)).len(); }
        sum
    });
}

const RUNS_KEYS_M: usize = 400;
const RUNS_KEYS_L: usize = 400;
const RUNS_TARGETS_M: usize = 1600;
const RUNS_PENDING_M: usize = 1000;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
