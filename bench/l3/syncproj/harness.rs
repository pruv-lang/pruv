#![allow(dead_code, unused_imports)]
// syncproj harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <lane>` times one lane.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@; one file serves rs/rust and rs/llvm.
// Case lines are space-separated words: a text is hex UTF-8 (`-` = empty), a bool is 0/1, a list is its length followed by
// the items. Item shapes: vector entry `key n`; check `key_ok n` (`n` = `x` for None); turn `id prompt reply`.
// Enums print their variant name, bool records print one 0/1 per field in declaration order, a merge prints `A0,B1`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn count(&mut self) -> usize { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.word() != "0" }
    fn number(&mut self) -> Option<u64> {
        let w = self.word();
        if w == "x" { None } else { Some(w.parse().unwrap()) }
    }
    fn text(&mut self) -> String {
        let token = self.word();
        if token == "-" { return String::new(); }
        let bytes = (0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }
    fn texts(&mut self) -> Vec<String> {
        (0..self.count()).map(|_| self.text()).collect()
    }
}

fn text_result(bytes: &[u8]) -> String {
    let mut out = String::from("S");
    if bytes.is_empty() { out.push('-'); }
    for byte in bytes { out.push_str(&format!("{byte:02x}")); }
    out
}

fn bits(v: &[bool]) -> String { v.iter().map(|&b| if b { '1' } else { '0' }).collect() }

macro_rules! lane {
    ($name:ident, $m:ident, $need:expr) => {
        mod $name {
            use super::$m as m;
            use super::{bits, black_box, text_result, time, Input};

            fn entries(input: &mut Input) -> Vec<m::VvEntry> {
                (0..input.count()).map(|_| m::VvEntry { key: input.text(), n: input.number().unwrap() }).collect()
            }
            fn checks(input: &mut Input) -> Vec<m::VvCheck> {
                (0..input.count()).map(|_| m::VvCheck { key_ok: input.flag(), n: input.number() }).collect()
            }
            fn turns(input: &mut Input) -> Vec<m::TurnText> {
                (0..input.count())
                    .map(|_| m::TurnText { id: input.text(), prompt: input.text(), reply: input.text() })
                    .collect()
            }
            fn need(losers: &Vec<m::TurnText>, winner: &Vec<m::TurnText>, has_winner: bool, tomb: &Vec<String>) -> m::CopyNeed {
                let call: fn(&Vec<m::TurnText>, &Vec<m::TurnText>, bool, &Vec<String>) -> m::CopyNeed = $need;
                call(losers, winner, has_winner, tomb)
            }

            pub fn case(line: &str) -> String {
                let mut input = Input(line.split_whitespace());
                match input.word() {
                    "terminal" => bits(&[m::terminal_status(&input.text())]),
                    "safe_id" => bits(&[m::safe_id(&input.text())]),
                    "conflict" => text_result(m::conflict_copy_id(&input.text()).as_str().as_bytes()),
                    "file" => text_result(m::safe_file_name(&input.text()).as_str().as_bytes()),
                    "session" => format!("{:?}", m::session_field(&input.text())),
                    "turn" => format!("{:?}", m::turn_field(&input.text(), input.flag(), input.flag())),
                    "keep" => bits(&[m::compaction_keep(input.flag(), input.flag())]),
                    "compaction" => format!("{:?}", m::compaction_field(&input.text())),
                    "branch" => bits(&[m::branch_field(&input.text())]),
                    "ref" => {
                        let r = m::ref_fields(&input.text(), input.flag(), input.flag());
                        bits(&[r.sha, r.origin, r.path_fallback])
                    }
                    "stamp" => {
                        let s = m::sync_stamp(input.flag(), input.flag(), input.flag(), input.flag(), input.flag());
                        bits(&[s.fresh, s.set_owner_name, s.set_project_path, s.delete_project_path,
                               s.set_project_name, s.delete_project_name])
                    }
                    "valid" => {
                        let object = input.flag();
                        bits(&[m::vv_valid(object, &checks(&mut input))])
                    }
                    op @ ("leq" | "merge" | "equal") => {
                        let a = entries(&mut input);
                        let b = entries(&mut input);
                        match op {
                            "leq" => bits(&[m::vv_leq(&a, &b)]),
                            "equal" => bits(&[m::vv_equal(&a, &b)]),
                            _ => m::vv_merge(&a, &b).iter().map(|p| match p {
                                m::Pick::A(i) => format!("A{i}"),
                                m::Pick::B(j) => format!("B{j}"),
                            }).collect::<Vec<_>>().join(","),
                        }
                    }
                    "copy" => {
                        let losers = turns(&mut input);
                        let has_winner = input.flag();
                        let winner = turns(&mut input);
                        let tomb = input.texts();
                        format!("{:?}", need(&losers, &winner, has_winner, &tomb))
                    }
                    op => panic!("unknown operation {op}"),
                }
            }

            pub fn perf(cell: &str, rounds: usize) {
                match cell {
                    // 64 devices on both sides, every version equal (the whole of `a` is walked)
                    "vv_leq-M" => {
                        let make = || (0..64u64).map(|i| m::VvEntry { key: format!("device-{i}"), n: i }).collect::<Vec<_>>();
                        let (a, b) = (make(), make());
                        time(cell, 20_000, rounds, &|| u64::from(m::vv_leq(black_box(&a), black_box(&b))));
                    }
                    // 512 turns on both sides, no difference
                    "need_copy-L" => {
                        let make = || (0..512).map(|i| m::TurnText {
                            id: format!("turn-{i}"), prompt: "prompt".to_owned(), reply: "reply".to_owned(),
                        }).collect::<Vec<_>>();
                        let (losers, winner, tomb) = (make(), make(), Vec::new());
                        time(cell, 500, rounds, &|| {
                            need(black_box(&losers), black_box(&winner), black_box(true), black_box(&tomb)) as u64
                        });
                    }
                    "safe_file_name-M" => {
                        let name = format!("\u{feff}{}\u{3000}", "해/😀 normal ".repeat(18));
                        time(cell, 20_000, rounds, &|| m::safe_file_name(black_box(&name)).as_str().len() as u64);
                    }
                    "turn_field-tiny" => {
                        time(cell, 1_000_000, rounds, &|| {
                            m::turn_field(black_box("execution"), black_box(true), black_box(true)) as u64
                        });
                    }
                    _ => panic!("unknown cell {cell}"),
                }
            }
        }
    };
}

lane!(hand_lane, hand, |l, w, has, t| super::hand::need_copy(l, has.then_some(w.as_slice()), t));
lane!(pruv_lane, sol, |l, w, has, t| super::sol::need_copy(l, w, has, t));

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

/// One round = `calls` calls. Times the rounds, then reports allocations per round and the peak heap over the start.
fn time(cell: &str, calls: usize, rounds: usize, f: &dyn Fn() -> u64) {
    let round = || (0..calls).fold(0u64, |s, _| s.wrapping_mul(31).wrapping_add(f()));
    black_box(round());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(live0, Ordering::Relaxed);
    let mut check = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        check = black_box(round());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds;
    let peak = PEAK.load(Ordering::Relaxed) - live0;
    println!("{{\"cell\":\"{cell}\",\"calls\":{calls},\"median_ns\":{},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{check}}}",
        median(times));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", hand_lane::case(line), pruv_lane::case(line));
            }
        }
        "perf" => {
            let rounds = args[2].parse().unwrap();
            match args[4].as_str() {
                "hand" => hand_lane::perf(&args[3], rounds),
                "pruv" => pruv_lane::perf(&args[3], rounds),
                lane => panic!("unknown lane {lane}"),
            }
        }
        mode => panic!("unknown mode {mode}"),
    }
}
