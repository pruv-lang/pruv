#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

macro_rules! enum_of {
    ($module:ident :: $ty:ident, $name:expr, [$($text:literal => $variant:ident),*]) => {
        match $name {
            $($text => $module::$ty::$variant,)*
            other => panic!("invalid {} {other}", stringify!($ty)),
        }
    };
}
macro_rules! scan_state {
    ($m:ident, $v:expr) => { enum_of!($m::ScanState, $v, ["running" => Running, "paused" => Paused, "done" => Done,
        "cancelled" => Cancelled, "gone" => Gone]) };
}
macro_rules! phase {
    ($m:ident, $v:expr) => { enum_of!($m::Phase, $v, ["idle" => Idle, "starting" => Starting, "live" => Live, "error" => Error]) };
}
macro_rules! other_kind {
    ($m:ident, $v:expr) => { enum_of!($m::Other, $v, ["normal" => Normal, "temporary" => Temporary, "missing" => Missing,
        "automated" => Automated, "unknown" => Unknown]) };
}

fn unhex(text: &str) -> String {
    let text = text.strip_prefix('x').unwrap();
    let bytes: Vec<u8> = (0..text.len() / 2).map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

/// Columns of one scan, decoded from the packet: `ids repo_keys has_repo other ts has_ts`.
struct Columns {
    ids: Vec<String>,
    repo_keys: Vec<String>,
    has_repo: Vec<bool>,
    other: Vec<bool>,
    ts: Vec<i64>,
    has_ts: Vec<bool>,
}

fn columns(fields: &mut std::str::Split<'_, char>) -> Columns {
    let n: usize = fields.next().unwrap().parse().unwrap();
    let mut c = Columns { ids: vec![], repo_keys: vec![], has_repo: vec![], other: vec![], ts: vec![], has_ts: vec![] };
    for _ in 0..n {
        c.ids.push(unhex(fields.next().unwrap()));
        let key = fields.next().unwrap();
        c.has_repo.push(key != "-");
        c.repo_keys.push(if key == "-" { String::new() } else { unhex(key) });
        c.other.push(fields.next().unwrap() == "1");
        let ts = fields.next().unwrap();
        c.has_ts.push(ts != "-");
        c.ts.push(if ts == "-" { 0 } else { ts.parse().unwrap() });
    }
    c
}

fn tokens(heads: &[i64], others: &[i64], c: &Columns, children: impl Fn(&str) -> Vec<i64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    for &head in heads {
        let head = head as usize;
        let kids = if c.has_repo[head] { children(&c.repo_keys[head]) } else { Vec::new() };
        if kids.is_empty() {
            parts.push(format!("r{head}"));
        } else {
            let list: Vec<String> = kids.iter().map(|k| k.to_string()).collect();
            parts.push(format!("g{}[{}]", kids[0], list.join(" ")));
        }
    }
    parts.push("|".to_owned());
    parts.extend(others.iter().map(|o| format!("o{o}")));
    parts.join(",")
}

fn check_line(line: &str) -> (String, String) {
    let mut fields = line.split('\t');
    let result = match fields.next().unwrap() {
        "F" => {
            let state = fields.next().unwrap();
            let more = fields.next().unwrap() == "1";
            (format!("{:?}", hand::follow(scan_state!(hand, state), more)),
             format!("{:?}", sol::follow(scan_state!(sol, state), more)))
        }
        "K" => {
            let phase = fields.next().unwrap();
            let has_state = fields.next().unwrap() == "1";
            let state = fields.next().unwrap();
            let more = fields.next().unwrap() == "1";
            let rows: usize = fields.next().unwrap().parse().unwrap();
            (format!("{:?}", hand::status_kind(phase!(hand, phase), has_state, scan_state!(hand, state), more, rows)).to_lowercase(),
             format!("{:?}", sol::status_kind(phase!(sol, phase), has_state, scan_state!(sol, state), more, rows as i64)).to_lowercase())
        }
        "L" => {
            let other = fields.next().unwrap();
            let lair: usize = fields.next().unwrap().parse().unwrap();
            let total: usize = fields.next().unwrap().parse().unwrap();
            let engines: usize = fields.next().unwrap().parse().unwrap();
            let uninstalled: usize = fields.next().unwrap().parse().unwrap();
            (u8::from(hand::selectable(other_kind!(hand, other), lair, total, engines, uninstalled)).to_string(),
             u8::from(sol::selectable(other_kind!(sol, other), lair as i64, total as i64, engines as i64,
                                      uninstalled as i64)).to_string())
        }
        "T" => {
            let counts: Vec<u64> = fields.map(|f| f.parse().unwrap()).collect();
            let signed: Vec<i64> = counts.iter().map(|&c| c as i64).collect();
            return (hand::total_of(&counts).to_string(), sol::total_of(&signed).to_string());
        }
        "O" => {
            let c = columns(&mut fields);
            let h_heads = hand::top_order(&c.ids, &c.repo_keys, &c.has_repo, &c.other, &c.ts, &c.has_ts);
            let h_others = hand::others_order(&c.ids, &c.other, &c.ts, &c.has_ts);
            let s_heads = sol::top_order(&c.ids, &c.repo_keys, &c.has_repo, &c.other, &c.ts, &c.has_ts);
            let s_others = sol::others_order(&c.ids, &c.other, &c.ts, &c.has_ts);
            (tokens(&h_heads, &h_others, &c, |key| {
                hand::group_children(&c.ids, &c.repo_keys, &c.has_repo, &c.other, &c.ts, &c.has_ts, key)
             }),
             tokens(s_heads.as_slice(), s_others.as_slice(), &c, |key| {
                sol::group_children(&c.ids, &c.repo_keys, &c.has_repo, &c.other, &c.ts, &c.has_ts, key)
                    .as_slice().to_vec()
             }))
        }
        op => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn max_rss_kb() -> usize {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines().find_map(|l| l.strip_prefix("VmHWM:").map(|v| v.trim().trim_end_matches("kB").trim().parse().unwrap_or(0)))
    }).unwrap_or(0)
}

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0usize;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        samples.push((ns, ALLOCS.load(Relaxed)));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum} {}", max_rss_kb());
}

fn dataset(n: usize) -> Columns {
    let mut c = Columns { ids: vec![], repo_keys: vec![], has_repo: vec![], other: vec![], ts: vec![], has_ts: vec![] };
    for k in 0..n {
        c.ids.push(format!("s{:04}", k * 7919 % 10007));
        c.has_repo.push(k % 4 != 3);
        c.repo_keys.push(format!("/work/repo{}", k % 9));
        c.other.push(k % 11 == 10);
        c.has_ts.push(k % 13 != 12);
        c.ts.push(((k * 31) % 17) as i64 * 1000);
    }
    c
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    macro_rules! order {
        ($module:ident) => {{
            let sets: Vec<Columns> = (0..129).map(dataset).collect();
            measure(rounds, 100_000, |i| {
                let c = black_box(&sets[i % 129]);
                let heads = $module::top_order(&c.ids, &c.repo_keys, &c.has_repo, &c.other, &c.ts, &c.has_ts);
                let others = $module::others_order(&c.ids, &c.other, &c.ts, &c.has_ts);
                let (h, o) = (heads.as_slice(), others.as_slice());
                h.len() * 3 + o.len() + h.first().copied().unwrap_or(0) as usize
            })
        }};
    }
    macro_rules! follow {
        ($module:ident) => {
            measure(rounds, 1_000_000, |i| {
                let state = [$module::ScanState::Running, $module::ScanState::Paused, $module::ScanState::Done,
                             $module::ScanState::Cancelled, $module::ScanState::Gone][i % 5];
                $module::follow(state, i % 7 == 0) as usize
            })
        };
    }
    macro_rules! selectable {
        ($module:ident) => {
            measure(rounds, 1_000_000, |i| {
                let other = [$module::Other::Normal, $module::Other::Automated, $module::Other::Temporary][i % 3];
                usize::from($module::selectable(other, (i % 5) as _, ((i % 7) + 1) as _, (i % 4) as _, (i % 3) as _))
            })
        };
    }
    macro_rules! status {
        ($module:ident) => {
            measure(rounds, 1_000_000, |i| {
                let phase = [$module::Phase::Live, $module::Phase::Live, $module::Phase::Starting, $module::Phase::Error][i % 4];
                let state = [$module::ScanState::Running, $module::ScanState::Done, $module::ScanState::Paused,
                             $module::ScanState::Cancelled, $module::ScanState::Gone][i % 5];
                $module::status_kind(phase, i % 9 != 0, state, i % 6 == 0, (i % 3) as _) as usize
            })
        };
    }
    macro_rules! total {
        ($module:ident, $ty:ty) => {{
            let counts: Vec<$ty> = (0..24).map(|k| (k * 37 % 101) as $ty).collect();
            measure(rounds, 1_000_000, |i| $module::total_of(black_box(&counts[..i % 25])) as usize)
        }};
    }
    match (cell, lane) {
        ("rebuild_order", "hand") => order!(hand),
        ("rebuild_order", "pruv") => order!(sol),
        ("follow_delay", "hand") => follow!(hand),
        ("follow_delay", "pruv") => follow!(sol),
        ("selectable", "hand") => selectable!(hand),
        ("selectable", "pruv") => selectable!(sol),
        ("status_kind", "hand") => status!(hand),
        ("status_kind", "pruv") => status!(sol),
        ("total_of", "hand") => total!(hand, u64),
        ("total_of", "pruv") => total!(sol, i64),
        _ => panic!("unknown perf cell/lane {cell}/{lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
