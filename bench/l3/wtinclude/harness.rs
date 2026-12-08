#![allow(dead_code, unused_imports)]
// LMAP-UU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@/wtinclude.rs. A text is `x<hex of UTF-8>` (`x` alone is the empty
// text), a flag 0 / 1, an empty list `-` (or `_` in an answer). Case lines (the answer is on the right):
//   P haspat killed candlimit filelimit bytelimit approval cands   include_plan + include_flags + over_text
//        -> `files|skipped|bytes|over|approved changed`   (cands `path:ignored:link:file:readable:size` joined by `|`; approval - S O)
//   B names stats statsok limit                                    base_changes -> `dropped|entries` (`path,kind,added,removed,binary`)
//   F path code out bsrc asrc                                      baseFile's path / kind / sides / hidden picks -> E1 E2 V:kind:calls:why
//   U changed planned                                              undo_outside + undo_why -> - / `files:why`
// The host side of Lair (git, lstat, hasLinkPiece, blobText) arrives as facts in the case line, the same for every lane.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/wtinclude.rs"] mod wtinclude;
    pub use self::wtinclude::*;
}
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hex(s: &str) -> String { format!("x{}", s.bytes().map(|b| format!("{b:02x}")).collect::<String>()) }
fn list(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }

// the facts of one candidate, and the answers in lane-independent form
#[derive(Clone)]
struct CandIn { path: String, ignored: bool, link: bool, file: bool, readable: bool, size: u64 }
struct Inc { files: Vec<(String, u64)>, skipped: Vec<(String, u8)>, bytes: u64, over: u8, count: u64 } // skip 0 N 1 L 2 F 3 U; over 0 - 1 C 2 F 3 B
struct Ent { path: String, kind: u8, added: Option<u64>, removed: Option<u64>, binary: bool } // kind 1 A 2 D 3 M

trait Lane {
    type C;
    fn cands(c: &[CandIn]) -> Self::C;
    fn include(c: &Self::C, haspat: bool, killed: bool, climit: usize, flimit: usize, blimit: u64) -> Inc;
    fn flags(has: bool, same: bool) -> (bool, bool);
    fn digits(n: u64) -> String;
    fn otext(over: u8, count: u64, flimit: usize) -> String;
    fn bchanges(names: &str, stats: &str, limit: usize) -> (usize, Vec<Ent>);
    fn pathok(p: &str) -> bool;
    fn bkind(ok: bool, out: &str) -> u8;
    fn sides(kind: u8) -> (bool, bool);
    fn hidden(before: u8, after: u8) -> u8; // 0 none 1 TooLarge 2 NotText
    fn undo(changed: &[String], planned: &[String]) -> Option<String>;
    fn uwhy(files: &str) -> String;
}

fn skip_code(n: u8) -> u8 { n }

struct HandLane;
struct SolLane;

macro_rules! by_ref { ($e:expr) => { &$e }; }
macro_rules! by_val { ($e:expr) => { $e }; }
macro_rules! std_lane {
    ($lane:ty, $m:ident, $by:ident) => {
        impl Lane for $lane {
            type C = Vec<$m::Cand>;
            fn cands(c: &[CandIn]) -> Vec<$m::Cand> {
                c.iter().map(|x| $m::Cand { path: x.path.clone(), ignored: x.ignored, link: x.link, file: x.file, readable: x.readable, size: x.size }).collect()
            }
            fn include(c: &Vec<$m::Cand>, haspat: bool, killed: bool, climit: usize, flimit: usize, blimit: u64) -> Inc {
                let r = $m::include_plan(c, haspat, killed, climit, flimit, blimit);
                Inc {
                    files: r.files.iter().map(|f| (f.path.clone(), f.size)).collect(),
                    skipped: r.skipped.iter().map(|s| (s.path.clone(), match s.why { $m::SkipWhy::Nested => 0, $m::SkipWhy::Link => 1, $m::SkipWhy::NotFile => 2, $m::SkipWhy::Unreadable => 3 })).collect(),
                    bytes: r.bytes,
                    over: match r.over { None => 0, Some($m::OverKind::Candidates) => 1, Some($m::OverKind::Files) => 2, Some($m::OverKind::Bytes) => 3 },
                    count: r.over_count,
                }
            }
            fn flags(has: bool, same: bool) -> (bool, bool) { let f = $m::include_flags(has, same); (f.approved, f.changed) }
            fn digits(n: u64) -> String { $m::group_digits(n) }
            fn otext(over: u8, count: u64, flimit: usize) -> String {
                $m::over_text($by!(match over { 1 => $m::OverKind::Candidates, 2 => $m::OverKind::Files, _ => $m::OverKind::Bytes }), count, flimit)
            }
            fn bchanges(names: &str, stats: &str, limit: usize) -> (usize, Vec<Ent>) {
                let r = $m::base_changes(names, stats, limit);
                (r.dropped, r.entries.iter().map(|e| Ent { path: e.path.clone(), kind: match e.kind { $m::Kind::Added => 1, $m::Kind::Deleted => 2, $m::Kind::Modified => 3 },
                    added: e.added, removed: e.removed, binary: e.binary }).collect())
            }
            fn pathok(p: &str) -> bool { $m::base_path_ok(p) }
            fn bkind(ok: bool, out: &str) -> u8 { match $m::base_kind(ok, out) { None => 0, Some($m::Kind::Added) => 1, Some($m::Kind::Deleted) => 2, Some($m::Kind::Modified) => 3 } }
            fn sides(kind: u8) -> (bool, bool) {
                let k = || match kind { 1 => $m::Kind::Added, 2 => $m::Kind::Deleted, _ => $m::Kind::Modified };
                ($m::blob_before($by!(k())), $m::blob_after($by!(k())))
            }
            fn hidden(before: u8, after: u8) -> u8 {
                let w = |n: u8| match n { 0 => None, 1 => Some($m::Why::TooLarge), _ => Some($m::Why::NotText) };
                match $m::pick_hidden(w(before), w(after)) { None => 0, Some($m::Why::TooLarge) => 1, Some($m::Why::NotText) => 2 }
            }
            fn undo(changed: &[String], planned: &[String]) -> Option<String> { $m::undo_outside(&changed.to_vec(), &planned.to_vec()) }
            fn uwhy(files: &str) -> String { $m::undo_why(files) }
        }
    };
}
std_lane!(HandLane, hand, by_ref);
#[cfg(not(llvm))]
std_lane!(SolLane, sol, by_val);

#[cfg(llvm)]
mod sol_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::{PruvOwned, PruvText}};
    fn own(t: &PruvText) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn ostr(s: &str) -> PruvText { PruvOwned::from_str(&s) }
    impl Lane for SolLane {
        type C = PruvOwned<pe::Cand>;
        fn cands(c: &[CandIn]) -> PruvOwned<pe::Cand> {
            let mut o = PruvOwned::with_capacity(c.len());
            for x in c { o.push(pe::Cand { path: ostr(&x.path), ignored: x.ignored, link: x.link, file: x.file, readable: x.readable, size: x.size }); }
            o
        }
        fn include(c: &PruvOwned<pe::Cand>, haspat: bool, killed: bool, climit: usize, flimit: usize, blimit: u64) -> Inc {
            let r = sol::include_plan(c, haspat, killed, climit, flimit, blimit);
            Inc {
                files: r.files.as_slice().iter().map(|f| (own(&f.path), f.size)).collect(),
                skipped: r.skipped.as_slice().iter().map(|s| (own(&s.path), match s.why { pe::SkipWhy::Nested => 0, pe::SkipWhy::Link => 1, pe::SkipWhy::NotFile => 2, pe::SkipWhy::Unreadable => 3 })).collect(),
                bytes: r.bytes,
                over: match r.over { pe::PruvOption::None => 0, pe::PruvOption::Some(pe::OverKind::Candidates) => 1, pe::PruvOption::Some(pe::OverKind::Files) => 2, pe::PruvOption::Some(pe::OverKind::Bytes) => 3 },
                count: r.over_count,
            }
        }
        fn flags(has: bool, same: bool) -> (bool, bool) { let f = sol::include_flags(has, same); (f.approved, f.changed) }
        fn digits(n: u64) -> String { own(&sol::group_digits(n)) }
        fn otext(over: u8, count: u64, flimit: usize) -> String {
            own(&sol::over_text(match over { 1 => sol::OverKind::Candidates, 2 => sol::OverKind::Files, _ => sol::OverKind::Bytes }, count, flimit))
        }
        fn bchanges(names: &str, stats: &str, limit: usize) -> (usize, Vec<Ent>) {
            let r = sol::base_changes(names, stats, limit);
            let opt = |o: &pe::PruvOption<u64>| match o { pe::PruvOption::None => None, pe::PruvOption::Some(n) => Some(*n) };
            (r.dropped, r.entries.as_slice().iter().map(|e| Ent { path: own(&e.path), kind: match e.kind { pe::Kind::Added => 1, pe::Kind::Deleted => 2, pe::Kind::Modified => 3 },
                added: opt(&e.added), removed: opt(&e.removed), binary: e.binary }).collect())
        }
        fn pathok(p: &str) -> bool { sol::base_path_ok(p) }
        fn bkind(ok: bool, out: &str) -> u8 { match sol::base_kind(ok, out) { None => 0, Some(sol::Kind::Added) => 1, Some(sol::Kind::Deleted) => 2, Some(sol::Kind::Modified) => 3 } }
        fn sides(kind: u8) -> (bool, bool) {
            let k = || match kind { 1 => sol::Kind::Added, 2 => sol::Kind::Deleted, _ => sol::Kind::Modified };
            (sol::blob_before(k()), sol::blob_after(k()))
        }
        fn hidden(before: u8, after: u8) -> u8 {
            let w = |n: u8| match n { 0 => None, 1 => Some(sol::Why::TooLarge), _ => Some(sol::Why::NotText) };
            match sol::pick_hidden(w(before), w(after)) { None => 0, Some(sol::Why::TooLarge) => 1, Some(sol::Why::NotText) => 2 }
        }
        fn undo(changed: &[String], planned: &[String]) -> Option<String> { sol::undo_outside(changed, planned) }
        fn uwhy(files: &str) -> String { own(&sol::undo_why(files)) }
    }
}

// ---- parsing
struct Tok<'a> { w: Vec<&'a str>, i: usize }
impl<'a> Tok<'a> {
    fn new(line: &'a str) -> Tok<'a> { Tok { w: line.split(' ').collect(), i: 1 } }
    fn next(&mut self) -> &'a str { let t = self.w[self.i]; self.i += 1; t }
    fn flag(&mut self) -> bool { self.next() == "1" }
    fn num<T: std::str::FromStr>(&mut self) -> T where T::Err: std::fmt::Debug { self.next().parse().unwrap() }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn texts(&mut self) -> Vec<String> { let w = self.next(); if w == "_" { Vec::new() } else { w.split(',').map(unhex).collect() } }
}

fn parse_cands(w: &str) -> Vec<CandIn> {
    if w == "-" { return Vec::new(); }
    w.split('|').map(|c| {
        let f: Vec<&str> = c.split(':').collect();
        CandIn { path: unhex(f[0]), ignored: f[1] == "1", link: f[2] == "1", file: f[3] == "1", readable: f[4] == "1", size: f[5].parse().unwrap() }
    }).collect()
}

// the i18n args of an over reason, as Lair builds them (`k=v;k=v`)
fn over_args<L: Lane>(over: u8, count: u64, flimit: usize) -> String {
    let limit = L::digits(flimit as u64);
    match over { 1 => format!("limit={limit}"), 2 => format!("count={};limit={limit}", L::digits(count)), _ => format!("mb={}", L::digits(count)) }
}

fn case<L: Lane>(line: &str) -> String {
    let mut t = Tok::new(line);
    match t.w[0] {
        "P" => {
            let (haspat, killed) = (t.flag(), t.flag());
            let (climit, flimit, blimit): (usize, usize, u64) = (t.num(), t.num(), t.num());
            let approval = t.next();
            let cands = parse_cands(t.next());
            let r = L::include(&L::cands(&cands), haspat, killed, climit, flimit, blimit);
            let (approved, changed) = L::flags(approval != "-", approval == "S");
            let files = list(r.files.iter().map(|(p, s)| format!("{}:{s}", hex(p))).collect());
            let skipped = list(r.skipped.iter().map(|(p, w)| format!("{}:{}", hex(p), ['N', 'L', 'F', 'U'][skip_code(*w) as usize])).collect());
            let over = if r.over == 0 { "-".to_string() } else {
                format!("{}:{}:{}", ['-', 'C', 'F', 'B'][r.over as usize], hex(&L::otext(r.over, r.count, flimit)), hex(&over_args::<L>(r.over, r.count, flimit)))
            };
            format!("{files}|{skipped}|{}|{over}|{}{}", r.bytes, approved as u8, changed as u8)
        }
        "B" => {
            let (names, stats) = (t.text(), t.text());
            let statsok = t.flag();
            let limit: usize = t.num();
            let (dropped, ents) = L::bchanges(&names, if statsok { &stats } else { "" }, limit);
            let num = |o: Option<u64>| o.map_or("-".to_string(), |n| n.to_string());
            let ents = list(ents.iter().map(|e| format!("{},{},{},{},{}", hex(&e.path), ['-', 'A', 'D', 'M'][e.kind as usize].to_ascii_lowercase(), num(e.added), num(e.removed), e.binary as u8)).collect());
            format!("{dropped}|{ents}")
        }
        "F" => {
            let path = t.text();
            let code: i32 = t.num();
            let out = t.text();
            let (bsrc, asrc) = (t.next(), t.next());
            if !L::pathok(&path) { return "E1".into(); }
            let kind = L::bkind(code == 0, &out);
            if kind == 0 { return "E2".into(); }
            let (sb, sa) = L::sides(kind);
            let why = |s: &str| match s { "-" => 0u8, "T" => 1, _ => 2 };
            let h = L::hidden(if sb { why(bsrc) } else { 0 }, if sa { why(asrc) } else { 0 });
            let calls = format!("{}{}", if sb { "B" } else { "" }, if sa { "A" } else { "" });
            format!("V:{}:{}:{}", ['-', 'a', 'd', 'm'][kind as usize], if calls.is_empty() { "-" } else { &calls }, ["-", "T", "N"][h as usize])
        }
        "U" => {
            let (changed, planned) = (t.texts(), t.texts());
            match L::undo(&changed, &planned) { None => "-".into(), Some(files) => format!("{}:{}", hex(&files), hex(&L::uwhy(&files))) }
        }
        c => panic!("bad case {c}"),
    }
}

// ---- perf (smoke)
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn round(calls: usize, f: &dyn Fn(usize) -> usize) -> (u128, usize, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let t0 = Instant::now();
    let mut sum = 0usize;
    for k in 0..calls { sum = sum.wrapping_add(black_box(f(k))); }
    (t0.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline, sum)
}

fn cell(name: &str, calls: usize, rounds: usize, hand: &dyn Fn(usize) -> usize, sol: &dyn Fn(usize) -> usize) {
    black_box(round(calls, hand)); black_box(round(calls, sol));
    let (mut th, mut ts) = (Vec::new(), Vec::new());
    let (mut ah, mut as_, mut ph, mut ps, mut ch, mut cs) = (0, 0, 0, 0, 0, 0);
    for _ in 0..rounds {
        let (t, a, p, c) = round(calls, hand); th.push(t); ah = a; ph = p; ch = c;
        let (t, a, p, c) = round(calls, sol); ts.push(t); as_ = a; ps = p; cs = c;
    }
    println!("{{\"cell\":\"{name}\",\"n\":{calls},\"hand_ns\":{},\"pruv_ns\":{},\"hand_allocs\":{ah},\"pruv_allocs\":{as_},\"hand_peak\":{ph},\"pruv_peak\":{ps},\"check\":\"{}\"}}",
        median(th), median(ts), if ch == cs { "same" } else { "DIFFERS" });
}

// a scrambled path: the order of the candidates is not the sorted order
fn path_of(k: usize, n: usize) -> String { format!("dir{:03}/sub{:02}/file-{:06}.txt", (k * 7919) % 317, (k * 31) % 53, (k * 104729) % (n * 7 + 1)) }

fn mkcands(n: usize) -> Vec<CandIn> {
    (0..n).map(|k| CandIn { path: path_of(k, n), ignored: k % 10 != 3, link: k % 20 == 7, file: k % 25 != 11, readable: k % 50 != 13, size: 100 + (k as u64 * 37) % 5000 }).collect()
}

fn perf_include<L: Lane>(n: usize) -> impl Fn(usize) -> usize {
    let c = L::cands(&mkcands(n));
    move |_| { let r = L::include(&c, true, false, 1000000, 1000000, 1 << 40); r.files.len() + r.skipped.len() + r.bytes as usize + r.files.first().map_or(0, |f| f.0.len()) }
}

fn mkdiff(n: usize) -> (String, String) {
    let (mut names, mut stats) = (String::new(), String::new());
    for k in 0..n {
        let p = path_of(k, n);
        names.push_str(["M", "A", "D", "M", "T"][k % 5]); names.push('\0'); names.push_str(&p); names.push('\0');
        if k % 17 == 5 { stats.push_str("-\t-\t"); } else { stats.push_str(&format!("{}\t{}\t", 1 + k % 90, k % 31)); }
        stats.push_str(&p); stats.push('\0');
    }
    (names, stats)
}

fn perf_changes<L: Lane>(n: usize) -> impl Fn(usize) -> usize {
    let (names, stats) = mkdiff(n);
    move |_| { let (d, e) = L::bchanges(&names, &stats, 500); d + e.len() + e.last().map_or(0, |x| x.path.len()) + e.iter().filter(|x| x.binary).count() }
}

fn perf_pathok<L: Lane>() -> impl Fn(usize) -> usize {
    let paths: Vec<String> = ["src/backend/worktrees.ts", "a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/p/very-long-file-name-with-many-characters-0123456789.tsx", ".Git/config", "dir//file", "x/../y", "한글/경로/파일.txt", "ok/.gitignore", "a\\b"]
        .iter().map(|s| s.to_string()).collect();
    move |k| L::pathok(&paths[k % paths.len()]) as usize
}

fn perf_undo<L: Lane>() -> impl Fn(usize) -> usize {
    let planned: Vec<String> = (0..2000).map(|k| format!("src/module{:04}/file{}.ts", k, k % 7)).collect();
    let changed: Vec<String> = (0..200).map(|k| if k % 2 == 0 { planned[k * 9].clone() } else { format!("outside/dir{k}/x.ts") }).collect();
    move |_| L::undo(&changed, &planned).map_or(0, |s| s.len())
}

fn perf(rounds: usize) {
    for (name, n, calls) in [("include_M", 2000usize, 200usize), ("include_L", 20000, 10)] {
        let (h, s) = (perf_include::<HandLane>(n), perf_include::<SolLane>(n));
        cell(name, calls, rounds, &h, &s);
    }
    for (name, n, calls) in [("changes_M", 2000usize, 200usize), ("changes_L", 40000, 10)] {
        let (h, s) = (perf_changes::<HandLane>(n), perf_changes::<SolLane>(n));
        cell(name, calls, rounds, &h, &s);
    }
    let (h, s) = (perf_pathok::<HandLane>(), perf_pathok::<SolLane>());
    cell("pathok_M", 200000, rounds, &h, &s);
    let (h, s) = (perf_undo::<HandLane>(), perf_undo::<SolLane>());
    cell("undo_M", 2000, rounds, &h, &s);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let t = std::fs::read_to_string(&args[2]).unwrap();
            for line in t.lines() { println!("{}\t{}", case::<HandLane>(line), case::<SolLane>(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
