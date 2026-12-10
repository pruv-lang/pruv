#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-EO / LMAP-ZJ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <n> [hand|pruv]`
// times both lanes (or runs one lane alone, for its max RSS). The case lines carry codes and masks; they become enums
// and records here and nowhere else. The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A case line is `<kind>` + the tokens
// run.py's harness_line writes (README.md "Entries"); bools are 0/1, a list is `_` (empty) or comma-joined, texts are
// `x` + UTF-8 hex. The output of each kind is the one judge.mjs prints for it.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size(), Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

trait Out { fn bytes(self) -> Vec<u8>; fn size(&self) -> usize; }
impl Out for String { fn bytes(self) -> Vec<u8> { self.into_bytes() } fn size(&self) -> usize { self.len() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { let mut o = String::from("x"); for b in s { o.push_str(&format!("{b:02x}")); } o }
fn hs(s: &str) -> String { hx(s.as_bytes()) }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn lst(xs: Vec<String>) -> String { if xs.is_empty() { "_".into() } else { xs.join(",") } }
fn opt(v: Option<String>) -> String { v.map(|s| hs(&s)).unwrap_or_else(|| "~".into()) }
fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }

fn opt_text(has: &str, hex: &str) -> Option<String> { if has == "1" { Some(unhex(hex)) } else { None } }

// An item list from its two tokens: paths, and mode codes 0 other / 1 'copy' / 2 not a path.
macro_rules! item_vec {
    ($m:ident, $paths:expr, $modes:expr) => {{
        texts($paths).into_iter().zip(ints($modes)).map(|(path, mode)| $m::Item {
            path,
            mode: match mode { 0 => $m::ItemMode::Other, 1 => $m::ItemMode::Copy, _ => $m::ItemMode::NotPath },
        }).collect::<Vec<$m::Item>>()
    }};
}

macro_rules! case {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let t = |i: usize| unhex(w[i]);
        match w[0] {
            "T" => opt($m::map_text(&t(1), &t(2), &t(3))),
            "I" => {
                let keep = w[1] == "1";
                let (f, to, items) = (t(2), t(3), item_vec!($m, w[4], w[5]));
                format!("{}|{}", b($m::items_changed(&f, &to, &items, keep)),
                        lst($m::map_items(&f, &to, &items, keep).iter().map(|s| hs(s)).collect()))
            }
            "U" => {
                let c = $m::map_turn(&t(1), &t(2), &opt_text(w[3], w[4]), &opt_text(w[5], w[6]),
                                     &item_vec!($m, w[7], w[8]), &item_vec!($m, w[9], w[10]),
                                     &item_vec!($m, w[11], w[12]));
                (c.key as u32 + 2 * c.dir as u32 + 4 * c.attachments as u32 + 8 * c.result_files as u32
                    + 16 * c.documents as u32).to_string()
            }
            "D" => {
                let c = $m::map_delegation(&t(1), &t(2), &opt_text(w[3], w[4]), &item_vec!($m, w[5], w[6]));
                (c.root as u32 + 2 * c.dirs as u32).to_string()
            }
            "H" => {
                let (f, to) = (t(1), t(2));
                let heads = $m::map_session_head(&f, &to, &t(3), &opt_text(w[4], w[5]), &opt_text(w[6], w[7]));
                let pend = $m::map_items(&f, &to, &item_vec!($m, w[8], w[9]), true);
                format!("{}|{}", lst(heads.iter().map(|s| hs(s)).collect()), lst(pend.iter().map(|s| hs(s)).collect()))
            }
            "N" => {
                let ns = $m::needles(&t(1), &t(2), &t(3));
                let sql = Out::bytes($m::narrow_sql(ns.len()));
                format!("{}|{}", lst(ns.iter().map(|s| hs(s)).collect()), hx(&sql))
            }
            "K" => {
                let (f, to, key) = (t(1), t(2), t(3));
                let after = $m::move_key(&f, &to, &key).unwrap_or(key.clone());
                format!("{}|{}", b($m::inside_key(&f, &key)), hs(&after))
            }
            "S" => {
                let (f, to, ms, strs, ps) = (t(1), t(2), ints(w[3]), ints(w[4]), texts(w[5]));
                lst((0..ms.len()).map(|k| {
                    let mode = match ms[k] { 0 => $m::SourceMode::Reference, 1 => $m::SourceMode::Copy, _ => $m::SourceMode::Other };
                    let path = if strs[k] == 1 { Some(ps[k].clone()) } else { None };
                    opt($m::source_path(&f, &to, mode, &path))
                }).collect())
            }
            "P" => if $m::project_matches(&t(1), &t(2)) { "0".to_string() } else { "1".to_string() },
            "R" => {
                let table = match w[1] { "0" => $m::Table::WorktreeSettings, "1" => $m::Table::Checkpoints, _ => $m::Table::CheckpointGaps };
                let (f, to, keys, bad, asks) = (t(2), t(3), texts(w[4]), ints(w[5]), ints(w[6]));
                // the moving keys (move_key gives Some) in SELECT order, with their record states; next_exists as the
                // judge saw the loop ask (none after a throw)
                let mut rb = Vec::new();
                for k in 0..keys.len() {
                    if $m::move_key(&f, &to, &keys[k]).is_some() { rb.push(bad[k]); }
                }
                let facts: Vec<$m::KeyFacts> = (0..rb.len())
                    .map(|k| $m::KeyFacts { next_exists: asks.get(k).copied().unwrap_or(0) != 0, record_bad: rb[k] != 0 })
                    .collect();
                let code = match $m::table_verdict(table, &facts) {
                    None => 0,
                    Some($m::TableStop::SettingsConflict) => 1,
                    Some($m::TableStop::ArchiveConflict) => 2,
                    Some($m::TableStop::Unreadable) => 3,
                };
                format!("{}|{}", code, rb.len())
            }
            "G" => {
                let record = match w[3] { "0" => $m::RecordState::Object, "2" => $m::RecordState::ParseThrew, _ => $m::RecordState::NotObject };
                match $m::rule_target(w[1] == "1", w[2] == "1", record, w[4].parse().unwrap()) {
                    $m::RuleTarget::Untouched => "0",
                    $m::RuleTarget::Set => "1",
                    $m::RuleTarget::Delete => "2",
                    $m::RuleTarget::Rethrow => "3",
                    $m::RuleTarget::Unreadable => "4",
                }.to_string()
            }
            k => panic!("bad kind {k}"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", case!(hand, &w), case!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}
const FROM: &str = "/Users/me/Projects/3f2a9c1e-0b7d-4e55-9a61-c0ffee123456";
const TO: &str = "/Volumes/Lair SSD/Projects/moved-3f2a9c1e";

// A path as Lair stores them: inside FROM (3 in 4) or elsewhere, 1-5 segments of names / uuids, at most 200 bytes.
fn path(s: &mut u64) -> String {
    let mut p = if xs(s) % 4 != 0 { FROM.to_string() } else { "/Users/me/Documents".to_string() };
    for _ in 0..(1 + xs(s) % 5) {
        let seg = match xs(s) % 4 { 0 => uuid(xs(s)), 1 => "src".into(), 2 => "사진 2026".into(), _ => format!("f{}.ts", xs(s) % 1000) };
        if p.len() + 1 + seg.len() > 200 { break; }
        p.push('/'); p.push_str(&seg);
    }
    p
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn run_pair(rounds: usize, n: usize, lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)>) {
    // hand and Pruv alternate round by round, the first one flipping each round.
    let count = lanes.len();
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut peak = [0usize, 0usize];
    let mut check = [0u64, 0u64];
    for (k, (_, f)) in lanes.iter().enumerate() { check[k] = black_box(f()); }
    for r in 0..rounds {
        for s in 0..count {
            let k = (r + s) % count;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let t = Instant::now();
            check[k] = black_box((lanes[k].1)());
            times[k].push(t.elapsed().as_nanos());
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            peak[k] = peak[k].max(PEAK.load(Ordering::Relaxed) - live);
        }
    }
    for k in 0..count {
        let m = median(std::mem::take(&mut times[k]));
        println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
            lanes[k].0, m as f64 / n as f64, allocs[k] / rounds as u64, peak[k], check[k]);
    }
}

fn fold(a: u64, s: &str) -> u64 { a.wrapping_mul(31).wrapping_add(s.len() as u64).wrapping_add(s.as_bytes().last().copied().unwrap_or(0) as u64) }

macro_rules! items_lane {
    ($m:ident, $d:expr) => {{
        let d: Vec<Vec<$m::Item>> = $d.iter().map(|(ps, ms): &(Vec<String>, Vec<u8>)| {
            ps.iter().zip(ms).map(|(p, m)| $m::Item {
                path: p.clone(),
                mode: match m { 0 => $m::ItemMode::Other, 1 => $m::ItemMode::Copy, _ => $m::ItemMode::NotPath },
            }).collect()
        }).collect();
        Box::new(move || {
            let mut a = 0u64;
            for items in black_box(&d).iter() { for s in $m::map_items(FROM, TO, items, true).iter() { a = fold(a, s); } }
            a
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}
// table_verdict over one list of n keys, all clear but the last (a full walk), `VERDICT_CALLS` times a round.
macro_rules! verdict_lane {
    ($m:ident, $n:expr) => {{
        let keys: Vec<$m::KeyFacts> = (0..$n).map(|k| $m::KeyFacts { next_exists: false, record_bad: k + 1 == $n }).collect();
        Box::new(move || {
            let mut a = 0u64;
            for k in 0..VERDICT_CALLS {
                let table = if k % 2 == 0 { $m::Table::WorktreeSettings } else { $m::Table::Checkpoints };
                let code = match $m::table_verdict(table, black_box(&keys)) {
                    None => 0,
                    Some($m::TableStop::SettingsConflict) => 1,
                    Some($m::TableStop::ArchiveConflict) => 2,
                    Some($m::TableStop::Unreadable) => 3,
                };
                a = a.wrapping_mul(31).wrapping_add(code);
            }
            a
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}
const VERDICT_CALLS: usize = 100;
macro_rules! needles_lane {
    ($m:ident, $d:expr) => {{
        let d: &Vec<(String, String, String)> = $d;
        Box::new(move || {
            let mut a = 0u64;
            for (f, c, n) in black_box(d).iter() { for s in $m::needles(f, c, n).iter() { a = fold(a, s); } }
            a
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}
macro_rules! movekey_lane {
    ($m:ident, $d:expr) => {{
        let d: &Vec<String> = $d;
        Box::new(move || {
            let mut a = 0u64;
            for k in black_box(d).iter() { a = match $m::move_key(FROM, TO, k) { Some(s) => fold(a, &s), None => a.wrapping_add(1) }; }
            a
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}
macro_rules! narrow_lane {
    ($m:ident, $n:expr) => {{
        let n: usize = $n;
        Box::new(move || {
            let mut a = 0u64;
            for k in 0..n { let v = $m::narrow_sql(black_box(k % 9 + 1)); a = a.wrapping_mul(31).wrapping_add(Out::size(&v) as u64); }
            a
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}

// Both lanes, or only the one named (its data is the only data built, so the process max RSS is that lane's).
macro_rules! cell {
    ($rounds:expr, $n:expr, $only:expr, $name:literal, $hand:expr, $pruv:expr) => {{
        let mut lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = Vec::new();
        if $only != "pruv" { lanes.push((concat!($name, "_hand"), $hand)); }
        if $only != "hand" { lanes.push((concat!($name, "_pruv"), $pruv)); }
        run_pair($rounds, $n, lanes);
    }};
}

fn perf(rounds: usize, cell: &str, n: usize, only: &str) {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    match cell {
        "items" => {
            let d: Vec<(Vec<String>, Vec<u8>)> = (0..n).map(|_| {
                ((0..20).map(|_| path(&mut s)).collect(), (0..20).map(|_| match xs(&mut s) % 8 { 0 => 1, 1 => 2, _ => 0 }).collect())
            }).collect();
            cell!(rounds, n, only, "items", items_lane!(hand, d), items_lane!(sol, d));
        }
        "needles" => {
            let d: Vec<(String, String, String)> = (0..n).map(|i| {
                let f = if i % 4 == 0 { format!("/Users/me/Projects/사진 {}", uuid(i as u64)) } else { format!("/Users/me/Projects/{}", uuid(i as u64)) };
                let nfd = f.replace("사진", "\u{1109}\u{1161}\u{110c}\u{1175}\u{11ab}");
                (f.clone(), f, nfd)
            }).collect();
            cell!(rounds, n, only, "needles", needles_lane!(hand, &d), needles_lane!(sol, &d));
        }
        "movekey" => {
            let d: Vec<String> = (0..n).map(|_| path(&mut s)).collect();
            cell!(rounds, n, only, "movekey", movekey_lane!(hand, &d), movekey_lane!(sol, &d));
        }
        "narrow" => cell!(rounds, n, only, "narrow", narrow_lane!(hand, n), narrow_lane!(sol, n)),
        "verdict" => cell!(rounds, n, only, "verdict", verdict_lane!(hand, n), verdict_lane!(sol, n)),
        _ => panic!("cell items|needles|movekey|narrow|verdict"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap(),
                       args.get(5).map(|s| s.as_str()).unwrap_or("both")),
        _ => panic!("usage: cases <file> | perf <rounds> items|needles|movekey|narrow|verdict <n> [hand|pruv]"),
    }
}
