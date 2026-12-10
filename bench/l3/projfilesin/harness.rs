// Harness for projfilesin: `hand <wire>` / `pruv <wire>` print one result per case, `perf <rounds>` times both lanes,
// `mem <cell> <lane>` prints allocations and peak heap of one cell. Bit masks and -1 exist only here (the judge's protocol).
#[path = "hand/projfilesin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn size(&mut self) -> usize { self.int() as usize }
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    // [is a string, value]
    fn field(&mut self) -> Option<String> {
        let is_string = self.flag();
        let value = self.string();
        if is_string { Some(value) } else { None }
    }
    // [is an integer, value]
    fn budget(&mut self) -> Option<i64> {
        let is_integer = self.flag();
        let value = self.int();
        if is_integer { Some(value) } else { None }
    }
}

macro_rules! lane {
    ($lane:ident, $port:ident) => {
        pub mod $lane {
            use super::{Wire, $port as port};

            // [present, is a string, value]
            fn slot(w: &mut Wire) -> port::GlobField {
                let present = w.flag();
                let value = w.field();
                if !present { return port::GlobField::Absent; }
                match value {
                    None => port::GlobField::Wrong,
                    Some(text) => port::GlobField::Text(text),
                }
            }
            fn found(w: &mut Wire) -> port::ReplaceMatch {
                port::ReplaceMatch { line: w.int(), start: w.int(), end: w.int(), text: w.string() }
            }
            fn targets(w: &mut Wire) -> (usize, Vec<port::ReplaceTarget>) {
                let count = w.size();
                let built = w.size();
                let list = (0..built).map(|_| {
                    let path = w.string();
                    let version = w.string();
                    let size = w.size();
                    port::ReplaceTarget { path, version, matches: (0..size).map(|_| found(w)).collect() }
                }).collect();
                (count, list)
            }
            fn bits(include: bool, exclude: bool, budget: bool) -> i64 {
                i64::from(include) + 2 * i64::from(exclude) + 4 * i64::from(budget)
            }
            fn zero(ok: bool) -> Option<i64> { if ok { Some(0) } else { None } }

            fn verdict(kind: port::FileKind, w: &mut Wire) -> Option<i64> {
                match kind {
                    port::FileKind::ListDir | port::FileKind::Locate => zero(port::list_dir(&w.field(), &w.field())),
                    port::FileKind::ReadText => zero(port::read_text(&w.field(), &w.field())),
                    port::FileKind::WriteText => zero(port::write_text(&w.field(), &w.field(), &w.field(), &w.field())),
                    port::FileKind::Search => {
                        let keep = port::search(&w.field(), &w.field(), &slot(w), &slot(w), w.budget());
                        keep.map(|k| bits(k.include, k.exclude, k.budget))
                    }
                    port::FileKind::QuickOpen => {
                        let keep = port::quick_open(&w.field(), &w.field(), w.budget());
                        keep.map(|budget| bits(false, false, budget))
                    }
                    port::FileKind::Create => {
                        let folder = w.field();
                        let path = w.field();
                        let dir = if w.flag() { Some(false) } else { None };
                        zero(port::create(&folder, &path, dir))
                    }
                    port::FileKind::Rename => zero(port::rename(&w.field(), &w.field(), &w.field())),
                    port::FileKind::Trash => {
                        let keep = port::trash(&w.field(), &w.field(), &slot(w));
                        keep.map(|restore| if restore { 8 } else { 0 })
                    }
                    port::FileKind::Replace => {
                        let folder = w.field();
                        let mode = match w.int() {
                            0 => Some(port::ReplaceMode::Preview),
                            1 => Some(port::ReplaceMode::Apply),
                            _ => None,
                        };
                        let apply = matches!(mode, Some(port::ReplaceMode::Apply));
                        let head = port::replace_head(&folder, mode, &w.field(), &w.field(), &slot(w), &slot(w));
                        let list = if apply { Some(targets(w)) } else { None };
                        let keep = head?;
                        if let Some((count, list)) = list {
                            if !port::replace_targets(count, &list) { return None; }
                        }
                        Some(bits(keep.include, keep.exclude, false))
                    }
                    port::FileKind::Exists => {
                        let folder = w.field();
                        let listed = w.flag();
                        let count = w.size();
                        let items: Vec<String> = (0..w.size()).map(|_| w.string()).collect();
                        zero(port::exists_read(&folder, &listed.then(|| port::ExistsInput { count, paths: items })))
                    }
                    port::FileKind::Scripts => zero(port::scripts(&w.field())),
                }
            }

            pub fn eval(w: &mut Wire) -> i64 {
                match w.0.next().unwrap() {
                    "action-ok" => {
                        let kind = w.field().and_then(|name| port::kind_of(&name));
                        i64::from(port::action_ok(kind, w.flag()))
                    }
                    "glob" => match port::glob_keep(&slot(w)) {
                        None => -1,
                        Some(keep) => i64::from(keep),
                    },
                    "budget" => i64::from(w.budget().map_or(false, port::budget_ok)),
                    "match" => {
                        let m = found(w);
                        i64::from(port::match_ok(m.line, m.start, m.end, &m.text))
                    }
                    "short" => {
                        let (count, list) = targets(w);
                        if port::replace_targets(count, &list) { 0 } else { -1 }
                    }
                    "action" => {
                        let kind = w.field().and_then(|name| port::kind_of(&name));
                        // The rest of the line is read only for a known kind.
                        let mask = match kind { None => None, Some(kind) => verdict(kind, w) };
                        match mask {
                            Some(mask) if port::action_ok(kind, true) => mask,
                            _ => -1,
                        }
                    }
                    op => panic!("Unknown operation: {op}"),
                }
            }

            pub fn text(s: &str) -> usize { usize::from(port::text_ok(s, 2097152, true)) }
            pub struct Targets(Vec<port::ReplaceTarget>);
            pub fn medium_input() -> Targets {
                Targets((0..128).map(|_| port::ReplaceTarget {
                    path: "folder/file".to_owned(),
                    version: "a1".repeat(32),
                    matches: (0..16).map(|_| port::ReplaceMatch { line: 1, start: 0, end: 4, text: "test".to_owned() }).collect(),
                }).collect())
            }
            pub fn medium(input: &Targets) -> usize { usize::from(port::replace_targets(128, &input.0)) }
            pub fn scripts(folder: &Option<String>) -> usize { usize::from(port::scripts(folder)) }
            pub fn search(folder: &Option<String>, query: &Option<String>) -> usize {
                let include = std::hint::black_box(port::GlobField::Absent);
                let exclude = std::hint::black_box(port::GlobField::Absent);
                usize::from(port::search(folder, query, &include, &exclude, None).is_some())
            }
        }
    };
}

lane!(baseline, hand);
#[cfg(not(hand_only))]
lane!(compiled, pruv);

#[cfg(not(hand_only))]
const CELLS: [(&str, usize); 4] =
    [("text_ok L", 40), ("targets M", 400), ("scripts tiny", 1000000), ("search tiny", 500000)];

/// One cell as a closure over prebuilt inputs; the sum keeps both lanes' results comparable.
#[cfg(not(hand_only))]
fn cell(label: &str, lane: &str) -> Box<dyn FnMut(usize) -> usize> {
    use std::hint::black_box;
    let hand = lane == "hand";
    match label {
        "text_ok L" => {
            let text = "x".repeat(1024 * 1024);
            Box::new(move |_| if hand { baseline::text(black_box(&text)) } else { compiled::text(black_box(&text)) })
        }
        "targets M" => {
            if hand {
                let input = baseline::medium_input();
                Box::new(move |_| baseline::medium(black_box(&input)))
            } else {
                let input = compiled::medium_input();
                Box::new(move |_| compiled::medium(black_box(&input)))
            }
        }
        "scripts tiny" => {
            let folder = Some("p".to_string());
            Box::new(move |_| if hand { baseline::scripts(black_box(&folder)) } else { compiled::scripts(black_box(&folder)) })
        }
        _ => {
            let folder = Some("f".to_string());
            let query = Some("q".to_string());
            Box::new(move |_| {
                if hand { baseline::search(black_box(&folder), black_box(&query)) }
                else { compiled::search(black_box(&folder), black_box(&query)) }
            })
        }
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    for (label, repeats) in CELLS {
        let mut hand = cell(label, "hand");
        let mut pruv = cell(label, "pruv");
        let (mut best_hand, mut best_pruv) = (f64::INFINITY, f64::INFINITY);
        // hand and Pruv alternate, one round each.
        for _ in 0..rounds {
            let mut sums = [0usize; 2];
            for (k, run) in [&mut hand, &mut pruv].into_iter().enumerate() {
                let start = Instant::now();
                for i in 0..repeats { sums[k] = sums[k].wrapping_add(black_box(run(i))); }
                let took = start.elapsed().as_secs_f64() / repeats as f64 * 1e9;
                let best = if k == 0 { &mut best_hand } else { &mut best_pruv };
                *best = best.min(took);
            }
            assert_eq!(sums[0], sums[1], "{label}: lanes disagree");
        }
        println!("{label:16} hand {best_hand:12.1} ns  pruv {best_pruv:12.1} ns  {:.2}x Pruv/hand", best_pruv / best_hand);
    }
}

#[cfg(not(hand_only))]
fn mem(label: &str, lane: &str) {
    let mut run = cell(label, lane);
    let (allocs, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
    PEAK.store(live, Ordering::Relaxed);
    for i in 0..10 { std::hint::black_box(run(i)); }
    println!("{} {}", ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    #[cfg(not(hand_only))]
    if args[1] == "mem" {
        mem(&args[2], &args[3]);
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let mut wire = Wire(line.split_whitespace());
        let out = match args[1].as_str() {
            "hand" => baseline::eval(&mut wire),
            #[cfg(not(hand_only))]
            "pruv" => compiled::eval(&mut wire),
            _ => panic!("Unknown lane"),
        };
        assert!(wire.0.next().is_none(), "Unread fixture fields");
        println!("{out}");
    }
}
