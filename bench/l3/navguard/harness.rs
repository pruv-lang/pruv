#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-AEA: decode fixture packets into each lane's Rust types and compare the two lanes.
// O carries origins and a parsed origin. G carries tab flags, URL, callback answers, origin lists,
// parsed origin, the two auto settings, live-session answers, previous block, time and move kind.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(size: usize) {
    let live = LIVE.fetch_add(size as u64, Relaxed) + size as u64;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(layout.size());
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        grow(size);
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static A: Counting = Counting;

fn unhex(word: &str) -> String {
    let h = &word[1..];
    let bytes = (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn texts(word: &str) -> Vec<String> {
    if word == "_" { Vec::new() } else { word.split(',').map(unhex).collect() }
}

fn optional_text(word: &str) -> Option<String> {
    (word != "_").then(|| unhex(word))
}

struct G {
    tab: u8,
    url: String,
    web: bool,
    local: bool,
    inside: bool,
    tab_origins: Vec<String>,
    project: Vec<String>,
    attempt: Vec<String>,
    origin: Option<String>,
    tab_auto: bool,
    call_auto: bool,
    owner_live: bool,
    shared_live: bool,
    last: Option<hand::LastBlock>,
    now: i64,
    kind: u8,
}

fn parse_g(w: &[&str]) -> G {
    let flag = |k: usize| w[k] == "1";
    G {
        tab: w[1].parse().unwrap(),
        url: unhex(w[2]),
        web: flag(3),
        local: flag(4),
        inside: flag(5),
        tab_origins: texts(w[6]),
        project: texts(w[7]),
        attempt: texts(w[8]),
        origin: optional_text(w[9]),
        tab_auto: flag(10),
        call_auto: flag(11),
        owner_live: flag(12),
        shared_live: flag(13),
        last: optional_text(w[14]).map(|url| hand::LastBlock { url, at: w[15].parse().unwrap() }),
        now: w[16].parse().unwrap(),
        kind: w[17].parse().unwrap(),
    }
}

macro_rules! guard {
    ($m:ident, $x:expr) => {{
        let x: &G = &$x;
        let tab = $m::GuardTab {
            takeover: x.tab & 1 != 0, human: x.tab & 2 != 0, owner: x.tab & 4 != 0,
            shared: x.tab & 8 != 0, run: x.tab & 16 != 0, user_turn: x.tab & 32 != 0,
        };
        let kind = match x.kind {
            0 => $m::MoveKind::Navigate, 1 => $m::MoveKind::Redirect, 2 => $m::MoveKind::Popup,
            _ => panic!("invalid move kind"),
        };
        let last = x.last.as_ref().map(|block| $m::LastBlock { url: block.url.clone(), at: block.at });
        let bit = |value: bool| if value { "1".to_owned() } else { "0".to_owned() };
        let mark = $m::mark_of(tab);
        let who = matches!(mark.who, $m::Who::Agent) as u8;
        let (sid, sid_live) = match mark.sid {
            None => (0, false),
            Some($m::SidSource::Owner) => (1, x.owner_live),
            Some($m::SidSource::Shared) => (2, x.shared_live),
        };
        let verdict = match $m::navigation_allowed(tab, &x.url, x.web, x.local, x.inside,
                                                   &x.tab_origins, x.tab_auto, &x.origin, &last, x.now) {
            $m::Verdict::Refused => "0".to_owned(),
            $m::Verdict::Pass => "1".to_owned(),
            $m::Verdict::Blocked => "2".to_owned(),
            $m::Verdict::Counted if tab.run => format!("3:{}", hex(&x.url[..$m::keep_end(&x.url)])),
            $m::Verdict::Counted => "3".to_owned(),
        };
        let is_file = $m::is_file_url(&x.url);
        let view = match $m::blocked_view(is_file, kind, x.inside, sid_live) {
            $m::BlockedView::Web => "0",
            $m::BlockedView::WebCanAllow => "1",
            $m::BlockedView::FileOutside => "2",
            $m::BlockedView::FilePopup => "3",
        };
        [
            bit($m::human_control(tab)), bit($m::restricted(tab)), bit($m::agent_uses(tab)),
            bit($m::agent_busy(tab)), bit($m::find_blocked(tab, sid_live)),
            bit($m::human_downloads(tab, x.shared_live)), (who + 2 * sid).to_string(),
            bit($m::navigation_passes(tab, &x.url, x.web, x.local, x.inside, &x.tab_origins, x.tab_auto, &x.origin)),
            bit($m::frame_passes(tab, &x.url, x.web, x.local, x.inside, &x.tab_origins, x.tab_auto, &x.origin)),
            bit($m::origin_allowed(&x.tab_origins, x.tab_auto, x.local, x.web, &x.origin)),
            bit($m::call_allows(&x.project, &x.attempt, x.call_auto, x.local, x.web, &x.origin)),
            bit(is_file), verdict, view.to_owned(),
        ].join(",")
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "O" => {
            let (origins, origin) = (texts(w[1]), optional_text(w[2]));
            format!("{}\t{}", hand::origin_allowed_in(&origins, &origin) as u8,
                    sol::origin_allowed_in(&origins, &origin) as u8)
        }
        "G" => {
            let x = parse_g(&w);
            format!("{}\t{}", guard!(hand, x), guard!(sol, x))
        }
        _ => panic!("bad case {line}"),
    }
}

fn xs(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

struct NavCall<T> {
    url: String,
    origin: Option<String>,
    local: bool,
    inside: bool,
    last: Option<T>,
}

struct Nav<T> {
    calls: Vec<NavCall<T>>,
    allow: Vec<String>,
}

fn host(i: u64) -> String {
    format!("https://h{:x}.example-{}.com", i.wrapping_mul(0x9E3779B97F4A7C15) >> 40, i % 97)
}

fn nav_input<T>(n: usize, previous: impl Fn(String, i64) -> T) -> Nav<T> {
    let mut state = 0x2545F4914F6CDD1D;
    let allow: Vec<String> = (0..64).map(host).collect();
    let mut calls: Vec<NavCall<T>> = Vec::with_capacity(n);
    for _ in 0..n {
        let r = xs(&mut state);
        let (origin, local, inside) = match r % 8 {
            0..=3 => (allow[((r >> 8) % 64) as usize].clone(), false, false),
            4 | 5 => (host(1000 + (r >> 8) % 4096), false, false),
            6 => ("http://localhost:5173".to_owned(), true, false),
            _ => ("null".to_owned(), false, true),
        };
        let url = if inside { format!("file:///work/site/page{}.html", r >> 50) }
                  else { format!("{origin}/path/{}?q={}", r >> 52, r >> 40) };
        let old_url = if (r >> 20) % 2 == 1 {
            calls.last().map_or(&url, |call| &call.url)
        } else { &url };
        let last = Some(previous(old_url.clone(), 1_780_000_000_000));
        calls.push(NavCall { url, origin: Some(origin), local, inside, last });
    }
    Nav { calls, allow }
}

macro_rules! nav {
    ($m:ident, $input:expr) => {{
        let input = $input;
        let tab = $m::GuardTab { takeover: false, human: false, owner: true, shared: false, run: true, user_turn: false };
        let mut sum = 0u64;
        for (i, call) in input.calls.iter().enumerate() {
            let verdict = $m::navigation_allowed(tab, &call.url, !call.inside, call.local, call.inside,
                                                 &input.allow, false, &call.origin, &call.last,
                                                 1_780_000_000_300 + i as i64);
            let measure = match verdict {
                $m::Verdict::Refused => 0,
                $m::Verdict::Pass => 1,
                $m::Verdict::Blocked => 2,
                $m::Verdict::Counted => 3 + 4 * $m::keep_end(&call.url) as u64,
            };
            sum = sum.wrapping_add(measure);
        }
        sum
    }};
}

struct Oai {
    list: Vec<String>,
    queries: Vec<Option<String>>,
}

fn oai_input(n: usize) -> Oai {
    let mut state = 0x9E3779B97F4A7C15;
    let list: Vec<String> = (0..n as u64).map(host).collect();
    let queries = (0..64).map(|q| {
        let r = xs(&mut state);
        Some(if q % 2 == 0 { list[(r % n as u64) as usize].clone() } else { host(n as u64 + r % 1_000_000) })
    }).collect();
    Oai { list, queries }
}

macro_rules! oai {
    ($m:ident, $input:expr) => {{
        let input: &Oai = $input;
        input.queries.iter().filter(|origin| $m::origin_allowed_in(&input.list, origin)).count() as u64
    }};
}

#[derive(Default)]
struct Samples {
    time: Vec<u128>,
    allocs: Vec<u64>,
    peak: Vec<u64>,
    check: u64,
}

fn median<T: Ord + Copy>(mut values: Vec<T>) -> T {
    values.sort_unstable();
    values[values.len() / 2]
}

fn samples(rounds: usize, n: usize, cell: &str, hand: impl Fn() -> u64, pruv: impl Fn() -> u64) {
    let lanes: [(&str, &dyn Fn() -> u64); 2] = [("hand", &hand), ("pruv", &pruv)];
    let mut samples = lanes.map(|(_, run)| {
        black_box(run());
        Samples {
            time: Vec::with_capacity(rounds),
            allocs: Vec::with_capacity(rounds),
            peak: Vec::with_capacity(rounds),
            check: 0,
        }
    });
    for round in 0..rounds {
        for lane in if round % 2 == 0 { [0, 1] } else { [1, 0] } {
            let before = ALLOCS.load(Relaxed);
            let baseline = LIVE.load(Relaxed);
            PEAK.store(baseline, Relaxed);
            let start = Instant::now();
            let check = black_box(lanes[lane].1());
            let elapsed = start.elapsed().as_nanos();
            let allocs = ALLOCS.load(Relaxed) - before;
            let peak = PEAK.load(Relaxed) - baseline;
            let sample = &mut samples[lane];
            sample.time.push(elapsed);
            sample.allocs.push(allocs);
            sample.peak.push(peak);
            sample.check = check;
        }
    }
    for ((lane, _), sample) in lanes.into_iter().zip(samples) {
        println!("{{\"lane\":\"{cell}_{lane}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
                 median(sample.time), median(sample.allocs), median(sample.peak), sample.check);
    }
}

fn perf(rounds: usize, n: usize, cell: &str) {
    assert!(n > 0 && rounds > 0);
    match cell {
        "nav" => {
            let hand = nav_input(n, |url, at| hand::LastBlock { url, at });
            let pruv = nav_input(n, |url, at| sol::LastBlock { url, at });
            samples(rounds, n, cell, || nav!(hand, black_box(&hand)), || nav!(sol, black_box(&pruv)));
        }
        "oai" => {
            let input = oai_input(n);
            samples(rounds, n, cell, || oai!(hand, black_box(&input)), || oai!(sol, black_box(&input)));
        }
        _ => panic!("invalid perf cell"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}", case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> nav|oai"),
    }
}
