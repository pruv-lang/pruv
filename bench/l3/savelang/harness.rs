#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    let bytes = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

struct Port {
    text: fn(bool) -> i64,
    engine: fn(bool) -> i64,
    lineage: fn(bool, bool, bool) -> i64,
    answer: fn(bool, bool, bool) -> i64,
    postpone: fn(bool, bool) -> i64,
    control: fn(&str) -> bool,
    check: fn(bool, bool) -> i64,
    real: fn(bool, bool, bool) -> i64,
}

fn text_language(port: &Port, session: bool) -> &'static str {
    match (port.text)(session) {
        0 => "screen-lang",
        1 => "session-lang",
        code => panic!("invalid text language source {code}"),
    }
}

fn engine_language(port: &Port, session: bool, follows: bool) -> &'static str {
    match (port.engine)(follows) {
        0 => "en",
        1 => text_language(port, session),
        code => panic!("invalid engine language source {code}"),
    }
}

fn follows(marker: i32) -> bool { matches!(marker, 1..=3) }

fn case(port: &Port, line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    if kind == "C" {
        let path = unhex(words.next().unwrap());
        let exists = words.next().unwrap() == "1";
        return ["ok", "control", "missing"][(port.check)((port.control)(&path), exists) as usize].into();
    }
    let args: Vec<i32> = words.map(|word| word.parse().unwrap()).collect();
    match args.as_slice() {
        [session] if kind == "T" => text_language(port, *session != 0).into(),
        [session, marker, next] if kind == "E" => {
            let language = engine_language(port, *session != 0, follows(*marker));
            if *next < 0 { language.into() } else {
                // Only the marker verdict is cached. The host still selects the text language.
                format!("{language}|{}", engine_language(port, *session != 0, follows(*marker)))
            }
        }
        [current, earlier, retry, first, retried, host, marker] if kind == "A" => {
            let picked = (port.lineage)(*current == 0 && *earlier == 3, *retry >= 2, *retry == 3);
            let asked = match picked {
                0 => None,
                1 => (*first == 2).then_some("first"),
                2 => (*retried == 2).then_some("retry"),
                code => panic!("invalid lineage {code}"),
            };
            let (applied, calls) = match (port.answer)(*current != 0, *current == 2, asked.is_some()) {
                0 => (None, 0),
                1 => (Some("current"), 0),
                2 => (asked, 0),
                3 => ((*host != 0).then_some("host"), 1),
                code => panic!("invalid answer source {code}"),
            };
            match applied {
                Some(lang) => format!(r#"line:{{"lang":"{lang}"}}:{}|{calls}"#, engine_language(port, true, follows(*marker))),
                None => format!("none|{calls}"),
            }
        }
        [id, pending, save_ok, delay] if kind == "P" => {
            let verdict = (port.postpone)(*id >= 0 && id == pending, *save_ok != 0);
            let due = format!("2027-01-15T08:{:02}:{:02}.{:03}Z", delay / 60000, delay / 1000 % 60, delay % 1000);
            let old = if *id < 0 { "-" } else { "old" };
            let (saved, copy, memory, changed, log) = match verdict {
                0 => (0, "-", old, 0, 0),
                1 => (1, due.as_str(), due.as_str(), 1, 0),
                2 => (0, "-", old, 0, 1),
                code => panic!("invalid postpone verdict {code}"),
            };
            format!("saved:{saved}|{copy}|{memory}|changed:{changed}|arm:{delay}x1|log:{log}")
        }
        [real, stat, is_dir, same] if kind == "R" => {
            // Wire errors from host operations retain their key. The fixture uses linked.
            if *real == 2 || (*real == 0 && *stat == 2) { return "linked".into(); }
            let code = (port.real)(*real == 0 && *stat == 0, *is_dir != 0, *same != 0);
            ["ok", "linked", "missing"][code as usize].into()
        }
        _ => panic!("bad case {line}"),
    }
}

macro_rules! lane {
    ($port:ident, $fold:ident, $module:ident) => {
        const $port: Port = Port {
            text: $module::text_language_source,
            engine: $module::engine_language_source,
            lineage: $module::lineage_pick,
            answer: $module::answer_lang_source,
            postpone: $module::postpone_verdict,
            control: $module::save_root_control,
            check: $module::save_root_check,
            real: $module::real_root_verdict,
        };

        fn $fold(cell: &str, clean: &str, tail: &str) -> u64 {
            let mut sum = 0u64;
            match cell {
                "S100" | "S4096" => {
                    for _ in 0..4096 {
                        sum += $module::save_root_control(black_box(clean)) as u64;
                        sum += $module::save_root_control(black_box(tail)) as u64;
                    }
                }
                "tiny" => {
                    for i in 0..100_000 {
                        let flags = black_box(i % 8);
                        sum += $module::answer_lang_source(flags & 1 != 0, flags & 2 != 0, flags & 4 != 0) as u64;
                    }
                }
                "M" => {
                    for i in 0..100_000 {
                        let flags = black_box(i % 8);
                        let (a, b, c) = (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
                        let control = $module::save_root_control(black_box(if c { tail } else { clean }));
                        let fold = $module::text_language_source(a)
                            + $module::engine_language_source(b)
                            + $module::lineage_pick(a, b, c)
                            + $module::answer_lang_source(a, b, c)
                            + $module::postpone_verdict(a, b)
                            + i64::from(control)
                            + $module::save_root_check(control, b)
                            + $module::real_root_verdict(a, b, c);
                        sum = sum.wrapping_mul(31).wrapping_add(fold as u64);
                    }
                }
                _ => panic!("unknown perf cell {cell}"),
            }
            sum
        }
    };
}
lane!(HAND, fold_hand, hand);
lane!(SOL, fold_sol, sol);

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0);
    let len = if cell == "S4096" { 4096 } else { 100 };
    let clean = "a".repeat(len);
    let tail = format!("{}\u{2029}", &clean[..len - 3]);
    let lanes = [fold_hand, fold_sol];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0u64; 2];
    let mut checks = [0; 2];
    for run in lanes { black_box(run(cell, &clean, &tail)); }
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            checks[lane] = black_box(lanes[lane](cell, &clean, &tail));
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - before;
            times[lane].push(elapsed);
        }
    }
    for (i, name) in ["savelang_hand", "savelang_pruv"].iter().enumerate() {
        times[i].sort_unstable();
        let median = times[i][rounds / 2];
        let allocations = allocs[i] / rounds as u64;
        let check = checks[i];
        println!(r#"{{"lane":"{name}","n":"{cell}","median_ns":{median},"allocs_per_round":{allocations},"check":{check}}}"#);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let lines = std::fs::read_to_string(&args[2]).unwrap();
            for line in lines.lines() {
                println!("{}\t{}", case(&HAND, line), case(&SOL, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <S100|S4096|tiny|M>"),
    }
}
