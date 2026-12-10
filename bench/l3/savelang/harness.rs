#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let size = layout.size() as u64;
        PEAK.fetch_max(LIVE.fetch_add(size, Ordering::Relaxed) + size, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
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

// Harness-side view of one lane: each verdict enum is read by variant name.
struct Port {
    text: fn(bool) -> &'static str,
    engine: fn(bool) -> &'static str,
    lineage: fn(bool, bool, bool) -> &'static str,
    answer: fn(bool, bool, bool) -> &'static str,
    postpone: fn(bool, bool) -> &'static str,
    control: fn(&str) -> bool,
    check: fn(bool, bool) -> &'static str,
    real: fn(bool, bool, bool) -> &'static str,
}

fn text_language(port: &Port, session: bool) -> &'static str {
    match (port.text)(session) {
        "Screen" => "screen-lang",
        "Session" => "session-lang",
        other => panic!("invalid text language source {other}"),
    }
}

fn engine_language(port: &Port, session: bool, follows: bool) -> &'static str {
    match (port.engine)(follows) {
        "English" => "en",
        "Text" => text_language(port, session),
        other => panic!("invalid engine language source {other}"),
    }
}

fn follows(marker: i32) -> bool { matches!(marker, 1..=3) }

fn case(port: &Port, line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    if kind == "C" {
        let path = unhex(words.next().unwrap());
        let exists = words.next().unwrap() == "1";
        return (port.check)((port.control)(&path), exists).into();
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
                "Nothing" => None,
                "Earlier" => (*first == 2).then_some("first"),
                "RetryOf" => (*retried == 2).then_some("retry"),
                other => panic!("invalid lineage {other}"),
            };
            let (applied, calls) = match (port.answer)(*current != 0, *current == 2, asked.is_some()) {
                "Nothing" => (None, 0),
                "Current" => (Some("current"), 0),
                "Asked" => (asked, 0),
                "AskHost" => ((*host != 0).then_some("host"), 1),
                other => panic!("invalid answer source {other}"),
            };
            match applied {
                Some(lang) => format!(r#"line:{{"lang":"{lang}"}}:{}|{calls}"#, engine_language(port, true, follows(*marker))),
                None => format!("none|{calls}"),
            }
        }
        [id, pending, save_ok, delay] if kind == "P" || kind == "L" => {
            let verdict = (port.postpone)(*id >= 0 && id == pending, *save_ok != 0);
            let due = format!("2027-01-15T08:{:02}:{:02}.{:03}Z", delay / 60000, delay / 1000 % 60, delay % 1000);
            let old = if *id < 0 { "-" } else { "old" };
            let (saved, copy, memory, changed, log) = match verdict {
                "IdMismatch" => (0, "-", old, 0, 0),
                "Saved" => (1, due.as_str(), due.as_str(), 1, 0),
                "SaveThrew" => (0, "-", old, 0, 1),
                other => panic!("invalid postpone verdict {other}"),
            };
            format!("saved:{saved}|{copy}|{memory}|changed:{changed}|arm:{delay}x1|log:{log}")
        }
        [real, stat, is_dir, same] if kind == "R" => {
            // Wire errors from host operations retain their key. The fixture uses linked.
            if *real == 2 || (*real == 0 && *stat == 2) { return "linked".into(); }
            (port.real)(*real == 0 && *stat == 0, *is_dir != 0, *same != 0).into()
        }
        _ => panic!("bad case {line}"),
    }
}

macro_rules! lane {
    ($port:ident, $fold:ident, $module:ident) => {
        const $port: Port = Port {
            text: |a| match $module::text_language_source(a) { $module::TextSource::Screen => "Screen", $module::TextSource::Session => "Session", },
            engine: |a| match $module::engine_language_source(a) { $module::EngineSource::English => "English", $module::EngineSource::Text => "Text", },
            lineage: |a, b, c| match $module::lineage_pick(a, b, c) { $module::Lineage::Nothing => "Nothing", $module::Lineage::Earlier => "Earlier", $module::Lineage::RetryOf => "RetryOf", },
            answer: |a, b, c| match $module::answer_lang_source(a, b, c) { $module::AnswerSource::Nothing => "Nothing", $module::AnswerSource::Current => "Current", $module::AnswerSource::Asked => "Asked", $module::AnswerSource::AskHost => "AskHost", },
            postpone: |a, b| match $module::postpone_verdict(a, b) { $module::Postpone::IdMismatch => "IdMismatch", $module::Postpone::Saved => "Saved", $module::Postpone::SaveThrew => "SaveThrew", },
            control: $module::save_root_control,
            check: |a, b| match $module::save_root_check(a, b) { None => "ok", Some($module::RootError::Control) => "control", Some($module::RootError::Missing) => "missing", },
            real: |a, b, c| match $module::real_root_verdict(a, b, c) { $module::RealRoot::Ok => "ok", $module::RealRoot::Link => "linked", $module::RealRoot::Missing => "missing", },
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
                        let fold = $module::text_language_source(a) as u64
                            + $module::engine_language_source(b) as u64
                            + $module::lineage_pick(a, b, c) as u64
                            + $module::answer_lang_source(a, b, c) as u64
                            + $module::postpone_verdict(a, b) as u64
                            + control as u64
                            + $module::save_root_check(control, b).map_or(0, |e| e as u64 + 1)
                            + $module::real_root_verdict(a, b, c) as u64;
                        sum = sum.wrapping_mul(31).wrapping_add(fold);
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

fn perf(rounds: usize, cell: &str, only: Option<&str>) {
    assert!(rounds > 0);
    let len = if cell == "S4096" { 4096 } else { 100 };
    let clean = "a".repeat(len);
    let tail = format!("{}\u{2029}", &clean[..len - 3]);
    let lanes = [fold_hand, fold_sol];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0u64; 2];
    let mut checks = [0; 2];
    let mut peaks = [0u64; 2];
    // One lane in its own process, so the caller can read that lane's max RSS.
    if let Some(name) = only {
        black_box(lanes[usize::from(name == "pruv")](cell, &clean, &tail));
        return;
    }
    for run in lanes { black_box(run(cell, &clean, &tail)); }
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let start = Instant::now();
            checks[lane] = black_box(lanes[lane](cell, &clean, &tail));
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - before;
            peaks[lane] = peaks[lane].max(PEAK.load(Ordering::Relaxed) - live);
            times[lane].push(elapsed);
        }
    }
    for (i, name) in ["savelang_hand", "savelang_pruv"].iter().enumerate() {
        times[i].sort_unstable();
        let median = times[i][rounds / 2];
        let allocations = allocs[i] / rounds as u64;
        let check = checks[i];
        let peak = peaks[i];
        println!(r#"{{"lane":"{name}","n":"{cell}","median_ns":{median},"allocs_per_round":{allocations},"peak_heap_bytes":{peak},"check":{check}}}"#);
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], args.get(4).map(String::as_str)),
        _ => panic!("usage: cases <file> | perf <rounds> <S100|S4096|tiny|M>"),
    }
}
