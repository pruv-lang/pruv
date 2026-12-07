#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const SEP: char = '\u{1f}';

// Neutral (test-side) shapes of the entry inputs. Packets live here only: script lines, the u8 codes of the enums and the
// string conversion of the llvm owned buffers.
#[derive(Clone)]
struct Item {
    completed: bool,
    has_result: bool,
    set: bool,
    mode: u8,
    at: Option<i64>,
}

#[derive(Clone)]
struct Act {
    kind: u8,
    state: u8,
    target: String,
    out: bool,
    exit: bool,
}

type Runs = (Vec<(u32, u32)>, Vec<u32>, u32);

// One lane (hand Rust or the Pruv port) behind the same calls, so one script runner and one set of perf cells serve both.
trait Lane {
    type C;
    type Items;
    type Acts;
    fn cache_empty() -> Self::C;
    fn cache_put(c: Self::C, key: &str, chars: u32) -> (Self::C, Vec<String>);
    fn cache_get(c: Self::C, key: &str) -> (Self::C, bool);
    fn cache_rows(c: &Self::C) -> (Vec<(String, u32)>, u64);
    fn has_area(item: &Item) -> bool;
    fn items(items: &[Item]) -> Self::Items;
    fn auto_read(items: &Self::Items) -> Vec<usize>;
    fn is_long(text: &str) -> bool;
    fn display(text: &str) -> String;
    fn acts(acts: &[Act]) -> Self::Acts;
    fn group(acts: &Self::Acts) -> Runs;
    // perf: the result's row count plus the failed count, without converting the rows
    fn group_sum(acts: &Self::Acts) -> u64;
}

struct Hand;

fn hand_mode(m: u8) -> hand::DelegMode {
    match m {
        0 => hand::DelegMode::Research,
        1 => hand::DelegMode::Generate,
        2 => hand::DelegMode::Command,
        3 => hand::DelegMode::Write,
        _ => hand::DelegMode::Check,
    }
}

fn hand_facts(i: &Item) -> hand::DelegFacts {
    hand::DelegFacts { completed: i.completed, has_result: i.has_result, completed_at_set: i.set, mode: hand_mode(i.mode), at: i.at }
}

fn hand_kind(k: u8) -> hand::ActKind {
    match k {
        0 => hand::ActKind::Read,
        1 => hand::ActKind::Search,
        2 => hand::ActKind::List,
        3 => hand::ActKind::Command,
        4 => hand::ActKind::Web,
        5 => hand::ActKind::Edit,
        _ => hand::ActKind::Other,
    }
}

fn hand_state(s: u8) -> hand::ActState {
    match s {
        0 => hand::ActState::Started,
        1 => hand::ActState::Done,
        2 => hand::ActState::Failed,
        _ => hand::ActState::Unknown,
    }
}

impl Lane for Hand {
    type C = hand::Cache;
    type Items = Vec<hand::DelegFacts>;
    type Acts = Vec<hand::ActFacts>;
    fn cache_empty() -> Self::C {
        hand::Cache::default()
    }
    fn cache_put(c: Self::C, key: &str, chars: u32) -> (Self::C, Vec<String>) {
        let o = hand::cache_put(c, key, chars);
        (hand::Cache { rows: o.rows, chars: o.chars }, o.evicted)
    }
    fn cache_get(c: Self::C, key: &str) -> (Self::C, bool) {
        let o = hand::cache_get(c, key);
        (hand::Cache { rows: o.rows, chars: o.chars }, o.hit)
    }
    fn cache_rows(c: &Self::C) -> (Vec<(String, u32)>, u64) {
        (c.rows.iter().map(|r| (r.key.clone(), r.chars)).collect(), c.chars)
    }
    fn has_area(item: &Item) -> bool {
        hand::has_result_area(&hand_facts(item))
    }
    fn items(items: &[Item]) -> Self::Items {
        items.iter().map(hand_facts).collect()
    }
    fn auto_read(items: &Self::Items) -> Vec<usize> {
        hand::auto_read(items)
    }
    fn is_long(text: &str) -> bool {
        hand::is_long(text)
    }
    fn display(text: &str) -> String {
        hand::display_target(text)
    }
    fn acts(acts: &[Act]) -> Self::Acts {
        acts.iter()
            .map(|a| hand::ActFacts { kind: hand_kind(a.kind), state: hand_state(a.state), target: a.target.clone(), has_output: a.out, has_exit: a.exit })
            .collect()
    }
    fn group(acts: &Self::Acts) -> Runs {
        let o = hand::group_activity(acts);
        (o.rows.iter().map(|r| (r.at, r.n)).collect(), o.counts, o.failed)
    }
    fn group_sum(acts: &Self::Acts) -> u64 {
        let o = hand::group_activity(acts);
        o.rows.len() as u64 + u64::from(o.failed)
    }
}

struct Sol;

#[cfg(not(pruv_llvm))]
mod lane {
    use super::*;
    pub type C = sol::Cache;
    pub type Items = Vec<sol::DelegFacts>;
    pub type Acts = Vec<sol::ActFacts>;
    pub fn empty() -> C {
        sol::Cache { rows: Vec::new(), chars: 0 }
    }
    pub fn put(c: C, key: &str, chars: u32) -> (C, Vec<String>) {
        let o = sol::cache_put(c, key, chars);
        (sol::Cache { rows: o.rows, chars: o.chars }, o.evicted)
    }
    pub fn get(c: C, key: &str) -> (C, bool) {
        let o = sol::cache_get(c, key);
        (sol::Cache { rows: o.rows, chars: o.chars }, o.hit)
    }
    pub fn rows(c: &C) -> (Vec<(String, u32)>, u64) {
        (c.rows.iter().map(|r| (r.key.clone(), r.chars)).collect(), c.chars)
    }
    fn facts(i: &Item) -> sol::DelegFacts {
        let mode = match i.mode {
            0 => sol::DelegMode::Research,
            1 => sol::DelegMode::Generate,
            2 => sol::DelegMode::Command,
            3 => sol::DelegMode::Write,
            _ => sol::DelegMode::Check,
        };
        sol::DelegFacts { completed: i.completed, has_result: i.has_result, completed_at_set: i.set, mode, at: i.at }
    }
    pub fn has_area(i: &Item) -> bool {
        sol::has_result_area(facts(i))
    }
    pub fn items(items: &[Item]) -> Items {
        items.iter().map(facts).collect()
    }
    pub fn auto_read(items: &Items) -> Vec<usize> {
        sol::auto_read(items).into_iter().map(|i| i as usize).collect()
    }
    pub fn display(text: &str) -> String {
        sol::display_target(text)
    }
    pub fn acts(acts: &[Act]) -> Acts {
        acts.iter()
            .map(|a| {
                let kind = match a.kind {
                    0 => sol::ActKind::Read,
                    1 => sol::ActKind::Search,
                    2 => sol::ActKind::List,
                    3 => sol::ActKind::Command,
                    4 => sol::ActKind::Web,
                    5 => sol::ActKind::Edit,
                    _ => sol::ActKind::Other,
                };
                let state = match a.state {
                    0 => sol::ActState::Started,
                    1 => sol::ActState::Done,
                    2 => sol::ActState::Failed,
                    _ => sol::ActState::Unknown,
                };
                sol::ActFacts { kind, state, target: a.target.clone(), has_output: a.out, has_exit: a.exit }
            })
            .collect()
    }
    pub fn group(acts: &Acts) -> Runs {
        let o = sol::group_activity(acts);
        (o.rows.iter().map(|r| (r.at, r.n)).collect(), o.counts.iter().map(|&c| c as u32).collect(), o.failed)
    }
    pub fn group_sum(acts: &Acts) -> u64 {
        let o = sol::group_activity(acts);
        o.rows.len() as u64 + u64::from(o.failed)
    }
}

#[cfg(pruv_llvm)]
mod lane {
    use super::*;
    use sol::pruv_elements as el;
    use sol::pruv_owned::PruvOwned;
    pub type C = el::Cache;
    pub type Items = PruvOwned<el::DelegFacts>;
    pub type Acts = PruvOwned<el::ActFacts>;
    pub fn empty() -> C {
        el::Cache { rows: PruvOwned::with_capacity(0), chars: 0 }
    }
    pub fn put(c: C, key: &str, chars: u32) -> (C, Vec<String>) {
        let o = sol::cache_put(c, key, chars);
        let evicted = o.evicted.as_slice().iter().map(|k| String::from_utf8(k.as_slice().to_vec()).unwrap()).collect();
        (el::Cache { rows: o.rows, chars: o.chars }, evicted)
    }
    pub fn get(c: C, key: &str) -> (C, bool) {
        let o = sol::cache_get(c, key);
        (el::Cache { rows: o.rows, chars: o.chars }, o.hit)
    }
    pub fn rows(c: &C) -> (Vec<(String, u32)>, u64) {
        (c.rows.as_slice().iter().map(|r| (String::from_utf8(r.key.as_slice().to_vec()).unwrap(), r.chars)).collect(), c.chars)
    }
    fn facts(i: &Item) -> el::DelegFacts {
        let mode = match i.mode {
            0 => el::DelegMode::Research,
            1 => el::DelegMode::Generate,
            2 => el::DelegMode::Command,
            3 => el::DelegMode::Write,
            _ => el::DelegMode::Check,
        };
        let at = match i.at {
            Some(ms) => el::PruvOption::Some(ms),
            None => el::PruvOption::None,
        };
        el::DelegFacts { completed: i.completed, has_result: i.has_result, completed_at_set: i.set, mode, at }
    }
    pub fn has_area(i: &Item) -> bool {
        sol::has_result_area(&facts(i))
    }
    pub fn items(items: &[Item]) -> Items {
        let mut list = PruvOwned::with_capacity(items.len());
        for i in items {
            list.push(facts(i));
        }
        list
    }
    pub fn auto_read(items: &Items) -> Vec<usize> {
        sol::auto_read(items).as_slice().iter().map(|&i| i as usize).collect()
    }
    pub fn display(text: &str) -> String {
        sol::display_target(text).into_string().unwrap()
    }
    pub fn acts(acts: &[Act]) -> Acts {
        let mut list = PruvOwned::with_capacity(acts.len());
        for a in acts {
            let kind = match a.kind {
                0 => el::ActKind::Read,
                1 => el::ActKind::Search,
                2 => el::ActKind::List,
                3 => el::ActKind::Command,
                4 => el::ActKind::Web,
                5 => el::ActKind::Edit,
                _ => el::ActKind::Other,
            };
            let state = match a.state {
                0 => el::ActState::Started,
                1 => el::ActState::Done,
                2 => el::ActState::Failed,
                _ => el::ActState::Unknown,
            };
            list.push(el::ActFacts { kind, state, target: PruvOwned::from_str(&a.target), has_output: a.out, has_exit: a.exit });
        }
        list
    }
    pub fn group(acts: &Acts) -> Runs {
        let o = sol::group_activity(acts);
        (o.rows.as_slice().iter().map(|r| (r.at, r.n)).collect(), o.counts.as_slice().iter().map(|&c| c as u32).collect(), o.failed)
    }
    pub fn group_sum(acts: &Acts) -> u64 {
        let o = sol::group_activity(acts);
        o.rows.len() as u64 + u64::from(o.failed)
    }
}

impl Lane for Sol {
    type C = lane::C;
    type Items = lane::Items;
    type Acts = lane::Acts;
    fn cache_empty() -> Self::C {
        lane::empty()
    }
    fn cache_put(c: Self::C, key: &str, chars: u32) -> (Self::C, Vec<String>) {
        lane::put(c, key, chars)
    }
    fn cache_get(c: Self::C, key: &str) -> (Self::C, bool) {
        lane::get(c, key)
    }
    fn cache_rows(c: &Self::C) -> (Vec<(String, u32)>, u64) {
        lane::rows(c)
    }
    fn has_area(item: &Item) -> bool {
        lane::has_area(item)
    }
    fn items(items: &[Item]) -> Self::Items {
        lane::items(items)
    }
    fn auto_read(items: &Self::Items) -> Vec<usize> {
        lane::auto_read(items)
    }
    fn is_long(text: &str) -> bool {
        sol::is_long(text)
    }
    fn display(text: &str) -> String {
        lane::display(text)
    }
    fn acts(acts: &[Act]) -> Self::Acts {
        lane::acts(acts)
    }
    fn group(acts: &Self::Acts) -> Runs {
        lane::group(acts)
    }
    fn group_sum(acts: &Self::Acts) -> u64 {
        lane::group_sum(acts)
    }
}

// One case. Text tokens are 's' + the UTF-8 bytes in hex so empty and odd texts survive the tab split.
enum Case {
    Cache(Vec<(bool, String, u32)>),
    Auto(Vec<Item>),
    Long(String),
    Display(String),
    Group(Vec<Act>),
}

fn unhex(token: &str) -> String {
    let digits = &token[1..];
    let bytes: Vec<u8> = (0..digits.len() / 2).map(|i| u8::from_str_radix(&digits[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn parse(line: &str) -> Case {
    let mut f = line.split('\t');
    let case = match f.next().unwrap() {
        "C" => {
            let n: usize = f.next().unwrap().parse().unwrap();
            let mut ops = Vec::with_capacity(n);
            for _ in 0..n {
                match f.next().unwrap() {
                    "P" => {
                        let key = unhex(f.next().unwrap());
                        ops.push((true, key, f.next().unwrap().parse().unwrap()));
                    }
                    "G" => ops.push((false, unhex(f.next().unwrap()), 0)),
                    op => panic!("unknown cache op {op}"),
                }
            }
            Case::Cache(ops)
        }
        "A" => {
            let n: usize = f.next().unwrap().parse().unwrap();
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                let flag = |t: &str| t == "1";
                let completed = flag(f.next().unwrap());
                let has_result = flag(f.next().unwrap());
                let set = flag(f.next().unwrap());
                let mode: u8 = f.next().unwrap().parse().unwrap();
                let at = match f.next().unwrap() {
                    "N" => None,
                    v => Some(v.parse().unwrap()),
                };
                items.push(Item { completed, has_result, set, mode, at });
            }
            Case::Auto(items)
        }
        "L" => Case::Long(unhex(f.next().unwrap())),
        "D" => Case::Display(unhex(f.next().unwrap())),
        "G" => {
            let n: usize = f.next().unwrap().parse().unwrap();
            let mut acts = Vec::with_capacity(n);
            for _ in 0..n {
                let kind: u8 = f.next().unwrap().parse().unwrap();
                let state: u8 = f.next().unwrap().parse().unwrap();
                let target = unhex(f.next().unwrap());
                let out = f.next().unwrap() == "1";
                let exit = f.next().unwrap() == "1";
                acts.push(Act { kind, state, target, out, exit });
            }
            Case::Group(acts)
        }
        code => panic!("unknown case {code}"),
    };
    assert!(f.next().is_none());
    case
}

fn hex(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

fn run_case<L: Lane>(case: &Case) -> String {
    match case {
        Case::Cache(ops) => {
            let mut c = L::cache_empty();
            let mut out: Vec<String> = Vec::new();
            for (put, key, chars) in ops {
                if *put {
                    let (next, evicted) = L::cache_put(c, key, *chars);
                    c = next;
                    out.push(format!("P{}", evicted.join(",")));
                } else {
                    let (next, hit) = L::cache_get(c, key);
                    c = next;
                    out.push(format!("G{}", u8::from(hit)));
                }
                let (rows, chars) = L::cache_rows(&c);
                let rows: Vec<String> = rows.iter().map(|(k, n)| format!("{k}:{n}")).collect();
                out.push(format!("R{};{chars}", rows.join(",")));
            }
            out.join(&SEP.to_string())
        }
        Case::Auto(items) => {
            let area: String = items.iter().map(|i| if L::has_area(i) { '1' } else { '0' }).collect();
            let ids: Vec<String> = L::auto_read(&L::items(items)).iter().map(|i| i.to_string()).collect();
            format!("H{area}{SEP}A{}", ids.join(","))
        }
        Case::Long(text) => format!("L{}", u8::from(L::is_long(text))),
        Case::Display(text) => format!("D{}", hex(&L::display(text))),
        Case::Group(acts) => {
            let (rows, counts, failed) = L::group(&L::acts(acts));
            let rows: Vec<String> = rows.iter().map(|(at, n)| format!("{at}:{n}")).collect();
            let counts: Vec<String> = counts.iter().map(|c| c.to_string()).collect();
            format!("G{}|{}|{failed}", rows.join(","), counts.join(","))
        }
    }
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

// `setup` builds the state outside the timed region (and outside the allocation count); `operation` is the timed step.
fn measure<T>(rounds: usize, repetitions: usize, mut setup: impl FnMut() -> T, mut operation: impl FnMut(&mut T, usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        let mut state = setup();
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(&mut state, black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
        black_box(&state);
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

fn make_items(n: usize) -> Vec<Item> {
    (0..n)
        .map(|i| Item {
            completed: i % 5 != 0,
            has_result: i % 7 != 0,
            set: i % 11 != 0,
            mode: (i % 5) as u8,
            at: if i % 13 == 0 { None } else { Some(1_700_000_000_000 + ((i * 7919) % 100_003) as i64 * 1000) },
        })
        .collect()
}

fn make_acts(n: usize) -> Vec<Act> {
    (0..n)
        .map(|i| Act {
            kind: ((i / 4) % 7) as u8,
            state: if i % 41 == 0 { 2 } else if i % 17 == 0 { 3 } else if i % 5 == 0 { 0 } else { 1 },
            target: format!("src/renderer/file-{}.ts", (i / 4) % 50),
            out: i % 29 == 0,
            exit: i % 53 == 0,
        })
        .collect()
}

fn targets() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for i in 0..12 {
        v.push(format!("/bin/zsh -lc \"cd /Users/x/project-{i} && cargo test --lib -- --nocapture\""));
        v.push(format!("bash -c 'echo {i} && ls -la'"));
        v.push(format!("  sh \u{a0}-c\u{3000}\"git status --short {i}\"  \n"));
        v.push(format!("/usr/bin/env python3 scripts/run-{i}.py --flag value"));
        v.push(format!("src/renderer/delegation-result-{i}.ts"));
    }
    v.push(format!("zsh -lc '{}'", "x".repeat(300)));
    v.push("zsh -lc 'a' && echo 'b'".to_owned());
    v.push("\u{65e5}\u{672c}\u{8a9e} \u{30c6}\u{30b9}\u{30c8}".to_owned());
    v
}

fn long_texts() -> Vec<String> {
    vec![
        "short".to_owned(),
        "a".repeat(1000),
        "a".repeat(1199),
        format!("{}{}", "line\n".repeat(11), "last"),
        "x".repeat(65536),
        "ab\n".repeat(22000),
        "\u{65e5}".repeat(1000),
        "\u{1f600}".repeat(600),
    ]
}

// Cells (inputs are built before the timed region):
//   cache_put     PRUV_N puts (keys cycle over 90 names, sizes 1..200,000 chars): replace, count and char evictions
//   auto_read     PRUV_N items (about 60% in the result area), repeated reads of the whole list
//   display_target 62 command texts (shell wrapped, quoted, unicode spaces, plain), cycled
//   group_activity PRUV_N rows (runs of 4 with the same kind and target, some failed / with output), repeated
//   is_long       8 texts (short, 1000 / 1199 ASCII, 11 lines, 64 KiB, 66,000 lines, 1000 CJK, 600 emoji), cycled
fn perf_lane<L: Lane>(cell: &str, rounds: usize) {
    // PRUV_N = list size (default 5000); rs/llvm may need a smaller list for the owned Vec<record> inputs (GAPS LMAPRV-P1).
    let n: usize = std::env::var("PRUV_N").ok().map_or(5000, |v| v.parse().unwrap());
    match cell {
        "cache_put" => {
            let keys: Vec<String> = (0..90).map(|i| format!("session-{i}:delegation-{i}:2026-12-0{}T10:00:00Z", i % 9)).collect();
            measure(
                rounds,
                n,
                || Some(L::cache_empty()),
                |s, i| {
                    let c = s.take().unwrap();
                    let (next, evicted) = L::cache_put(c, &keys[(i * 7) % 90], 1 + ((i * 7919) % 200_000) as u32);
                    *s = Some(next);
                    evicted.len() as u64
                },
            )
        }
        "auto_read" => measure(
            rounds,
            100,
            || L::items(&make_items(n)),
            |items, i| L::auto_read(items).iter().sum::<usize>() as u64 + i as u64,
        ),
        "display_target" => {
            let texts = targets();
            measure(rounds, 20_000, || (), |_, i| L::display(&texts[i % texts.len()]).len() as u64)
        }
        "group_activity" => measure(rounds, 100, || L::acts(&make_acts(n)), |acts, _| L::group_sum(acts)),
        "is_long" => {
            let texts = long_texts();
            measure(rounds, 200_000, || (), |_, i| u64::from(L::is_long(&texts[i % texts.len()])))
        }
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let case = parse(&line.unwrap());
                println!("{}\t{}", run_case::<Hand>(&case), run_case::<Sol>(&case));
            }
        }
        "perf" => {
            let rounds = args[4].parse().unwrap();
            if args[3] == "hand" { perf_lane::<Hand>(&args[2], rounds) } else { perf_lane::<Sol>(&args[2], rounds) }
        }
        _ => panic!("expected cases or perf"),
    }
}
