#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Host records: what the Lair caller has after Date.parse and its lstat / relative / join / delegation-store reads. Each lane
// turns them into its own records once, outside the timed runs.
#[derive(Clone)]
pub struct HEntry { id: String, key: String, session: String, turn: String, at: Option<i64> }
#[derive(Clone)]
pub struct HFact { key: String, outside: bool, gone: bool, rel: String, joined_same: bool, missing: bool, released: bool, retained: Vec<String> }
#[derive(Clone)]
pub struct HRecent { session: String, turns: Vec<String> }
pub struct World { mode: usize, cutoff: i64, entries: Vec<HEntry>, facts: Vec<HFact>, live: Vec<String>, protect: Vec<String>, recent: Vec<HRecent> }

#[cfg(not(lane_llvm))]
mod ty {
    use super::*;
    use super::sol::{Entry, Group, KeyFact, Mode, Recent};
    pub struct Input { mode: Mode, cutoff: i64, entries: Vec<Entry>, facts: Vec<KeyFact>, live: Vec<String>, protect: Vec<String>, recent: Vec<Recent> }
    pub type Ats = Vec<i64>;
    pub type Groups = Vec<Group>;
    pub fn input(w: &World) -> Input {
        Input {
            mode: [Mode::Age, Mode::Size, Mode::Unreachable][w.mode],
            cutoff: w.cutoff,
            entries: w.entries.iter().map(|e| Entry { id: e.id.clone(), key: e.key.clone(), session: e.session.clone(), turn: e.turn.clone(), at: e.at }).collect(),
            facts: w.facts.iter().map(|f| KeyFact { key: f.key.clone(), outside: f.outside, gone: f.gone, rel: f.rel.clone(), joined_same: f.joined_same,
                missing: f.missing, released: f.released, retained: f.retained.clone() }).collect(),
            live: w.live.clone(),
            protect: w.protect.clone(),
            recent: w.recent.iter().map(|r| Recent { session: r.session.clone(), turns: r.turns.clone() }).collect(),
        }
    }
    pub fn doomed(i: &Input) -> Vec<usize> { sol::doomed_entries(i.mode, &i.entries, &i.facts, &i.live, &i.protect, &i.recent, i.cutoff) }
    pub fn doomed_len(i: &Input) -> usize { sol::doomed_entries(i.mode, &i.entries, &i.facts, &i.live, &i.protect, &i.recent, i.cutoff).len() }
    pub fn ats(xs: &[i64]) -> Ats { xs.to_vec() }
    pub fn groups(gs: &[Vec<i64>]) -> Groups { gs.iter().map(|g| Group { ats: g.clone() }).collect() }
    pub fn oldest(a: &Ats) -> Vec<usize> { sol::oldest_first(a) }
    pub fn repos(g: &Groups) -> Vec<usize> { sol::repo_order(g) }
    pub fn repos_head(g: &Groups) -> usize { let o = sol::repo_order(g); o.len() + o[0] }
}

#[cfg(lane_llvm)]
mod ty {
    use super::*;
    use super::sol::pruv_elements::{Entry, Group, KeyFact, PruvOption, Recent};
    use super::sol::pruv_owned::{PruvElement, PruvOwned, PruvText};
    use super::sol::Mode;
    fn owned<T: PruvElement>(xs: impl ExactSizeIterator<Item = T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(xs.len());
        for x in xs { out.push(x); }
        out
    }
    fn text(s: &str) -> PruvText { PruvText::from(s) }
    fn texts(v: &[String]) -> PruvOwned<PruvText> { owned(v.iter().map(|s| text(s))) }
    fn list(o: PruvOwned<usize>) -> Vec<usize> { o.as_slice().to_vec() }
    pub struct Input { mode: Mode, cutoff: i64, entries: PruvOwned<Entry>, facts: PruvOwned<KeyFact>, live: Vec<String>, protect: Vec<String>, recent: PruvOwned<Recent> }
    pub type Ats = PruvOwned<i64>;
    pub type Groups = PruvOwned<Group>;
    pub fn input(w: &World) -> Input {
        Input {
            mode: [Mode::Age, Mode::Size, Mode::Unreachable][w.mode],
            cutoff: w.cutoff,
            entries: owned(w.entries.iter().map(|e| Entry { id: text(&e.id), key: text(&e.key), session: text(&e.session), turn: text(&e.turn),
                at: match e.at { Some(t) => PruvOption::Some(t), None => PruvOption::None } })),
            facts: owned(w.facts.iter().map(|f| KeyFact { key: text(&f.key), outside: f.outside, gone: f.gone, rel: text(&f.rel), joined_same: f.joined_same,
                missing: f.missing, released: f.released, retained: texts(&f.retained) })),
            live: w.live.clone(),
            protect: w.protect.clone(),
            recent: owned(w.recent.iter().map(|r| Recent { session: text(&r.session), turns: texts(&r.turns) })),
        }
    }
    pub fn doomed(i: &Input) -> Vec<usize> { list(sol::doomed_entries(i.mode, &i.entries, &i.facts, &i.live, &i.protect, &i.recent, i.cutoff)) }
    pub fn doomed_len(i: &Input) -> usize { sol::doomed_entries(i.mode, &i.entries, &i.facts, &i.live, &i.protect, &i.recent, i.cutoff).len() }
    pub fn ats(xs: &[i64]) -> Ats { owned(xs.iter().copied()) }
    pub fn groups(gs: &[Vec<i64>]) -> Groups { owned(gs.iter().map(|g| Group { ats: owned(g.iter().copied()) })) }
    pub fn oldest(a: &Ats) -> Vec<usize> { list(sol::oldest_first(a)) }
    pub fn repos(g: &Groups) -> Vec<usize> { list(sol::repo_order(g)) }
    pub fn repos_head(g: &Groups) -> usize { let o = sol::repo_order(g); o.len() + o.as_slice()[0] }
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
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
    fn opt_int(&mut self) -> Option<i64> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.integer()) }
    }
    fn strings(&mut self) -> Vec<String> { let n = self.number(); (0..n).map(|_| self.text()).collect() }
    fn ints(&mut self) -> Vec<i64> { let n = self.number(); (0..n).map(|_| self.integer()).collect() }
    fn world(&mut self) -> World {
        let mode = self.number();
        let cutoff = self.integer();
        let n = self.number();
        let entries = (0..n).map(|_| HEntry { id: self.text(), key: self.text(), session: self.text(), turn: self.text(), at: self.opt_int() }).collect();
        let n = self.number();
        let facts = (0..n).map(|_| HFact { key: self.text(), outside: self.flag(), gone: self.flag(), rel: self.text(), joined_same: self.flag(),
            missing: self.flag(), released: self.flag(), retained: self.strings() }).collect();
        let live = self.strings();
        let protect = self.strings();
        let n = self.number();
        let recent = (0..n).map(|_| HRecent { session: self.text(), turns: self.strings() }).collect();
        World { mode, cutoff, entries, facts, live, protect, recent }
    }
}

fn joined(v: &[usize]) -> String {
    if v.is_empty() { "-".to_string() } else { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }
}

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let out = match t.token() {
        "D" => joined(&ty::doomed(&ty::input(&t.world()))),
        "X" => (sol::is_default_excluded(&t.text()) as u8).to_string(),
        "O" => {
            let ats = t.ints();
            joined(&ty::oldest(&ty::ats(&ats)))
        }
        "R" => {
            let n = t.number();
            let groups: Vec<Vec<i64>> = (0..n).map(|_| t.ints()).collect();
            joined(&ty::repos(&ty::groups(&groups)))
        }
        "C" => {
            let old = t.number();
            let total = t.integer();
            let target = t.integer();
            sol::size_round_count(old, total, target).to_string()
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

fn hex32(x: u64) -> String { format!("{:08x}", x as u32) }
fn uuid(k: usize) -> String {
    let a = (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    format!("{}-{}-{}-{}-{}{}", hex32(a >> 32), &hex32(a)[..4], &hex32(a)[4..], &hex32(a >> 16)[..4], hex32(a ^ 0xdead_beef), &hex32(a >> 8)[..4])
}

// A checkpoint index for the doomed cells: 20000 entries over 400 keys (half place keys, half repo keys) and 300 sessions
// (200 live, 100 with a store recent list), 160 turns per session, ats spread over 30 days before the cutoff.
fn smoke_world(mode: usize) -> World {
    let cutoff = 1_765_000_000_000i64;
    let day = 86_400_000i64;
    let keys: Vec<String> = (0..400).map(|k| if k % 2 == 0 { format!("/data/places/{}/{}", uuid(k), uuid(k + 1000)) } else { format!("/repo/r{k}") }).collect();
    let entries: Vec<HEntry> = (0..20_000usize).map(|i| HEntry {
        id: format!("cp-{i:06}"), key: keys[(i * 7 + i / 50) % 400].clone(), session: format!("session-{:03}", (i * 13) % 300),
        turn: format!("turn-{:03}", (i / 3 + i % 7) % 160), at: if i % 997 == 0 { None } else { Some(cutoff - 30 * day + (i as i64) * 129_600 - 2 * day) },
    }).collect();
    let facts: Vec<HFact> = keys.iter().enumerate().map(|(k, key)| {
        let place = k % 2 == 0;
        HFact {
            key: key.clone(), outside: !place, gone: k % 5 == 1, rel: if place { key["/data/places/".len()..].to_string() } else { format!("../../repo/r{k}") },
            joined_same: place && k % 10 != 4, missing: place && k % 3 == 0, released: k % 4 == 0,
            retained: if place && k % 6 == 0 { vec![format!("cp-{:06}", k * 37), format!("cp-{:06}", k * 41)] } else { Vec::new() },
        }
    }).collect();
    World {
        mode, cutoff, entries, facts,
        live: (0..300).filter(|s| s % 3 != 2).map(|s| format!("session-{s:03}")).collect(),
        protect: (0..50).map(|k| format!("cp-{:06}", k * 397)).collect(),
        recent: (0..300).filter(|s| s % 3 == 0).map(|s| HRecent { session: format!("session-{s:03}"), turns: (0..20).map(|t| format!("turn-{:03}", (s + t * 7) % 160)).collect() }).collect(),
    }
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    for (mode, name) in [(0, "doomed age M"), (1, "doomed size M"), (2, "doomed unreachable M")] {
        let input = ty::input(&smoke_world(mode));
        // 1000 doomedEntries calls over the 20000-entry index
        cell(name, rounds, || {
            let mut sum = 0usize;
            for _ in 0..1000 { sum += black_box(ty::doomed_len(black_box(&input))); }
            sum
        });
    }
    // excluded M: 1e6 isDefaultExcluded calls over 64 paths
    let segs = ["src", "lib", "node_modules", "a", "dist", "components", ".git", "build", "index.ts", "x.venv", "deep"];
    let paths: Vec<String> = (0..64usize).map(|p| (0..(p % 6 + 1)).map(|d| segs[(p * 5 + d * 3 + d * p) % segs.len()]).collect::<Vec<_>>().join("/")).collect();
    cell("excluded M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(sol::is_default_excluded(black_box(&paths[i % 64]))) as usize; }
        sum
    });
    // order M: 4096 repo groups of 1-8 ats (repo order by latest), 100 calls
    let groups: Vec<Vec<i64>> = (0..4096usize).map(|g| (0..(g % 8 + 1)).map(|k| 1_765_000_000_000i64 - ((g * 7919 + k * 104_729) % 2_592_000) as i64 * 1000).collect()).collect();
    let groups = ty::groups(&groups);
    cell("order M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..100 { sum += black_box(ty::repos_head(black_box(&groups))); }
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
