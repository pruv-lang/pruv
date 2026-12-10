#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) {
    let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
    PEAK.fetch_max(now, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grow(l.size());
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(n);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn flag(value: &str) -> bool { value == "1" }
fn number(value: &str) -> usize { value.parse().unwrap() }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
// `~` is None.
fn optional(value: &str) -> Option<String> { if value == "~" { None } else { Some(string(value)) } }
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn list(urls: &[String]) -> String {
    urls.iter().map(|u| hex(u.as_bytes())).collect::<Vec<_>>().join(",")
}
// `-` is the empty list, else `name:value,...`.
fn pairs(value: &str) -> Vec<(String, String)> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|pair| {
        let (name, value) = pair.split_once(':').unwrap();
        (string(name), string(value))
    }).collect()
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let w: Vec<&str> = line.split('\t').collect();
            let out = match w[0] {
                "P" => hex($lane::canonical_resource(&string(w[1]), &string(w[2]), &string(w[3]), &string(w[4])).as_str().as_bytes()),
                "L" => $lane::is_loopback_http(flag(w[1]), &string(w[2])).to_string(),
                "S" => format!("{:?}", $lane::secure_access(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]), flag(w[5]))),
                "E" => format!("{:?}", $lane::endpoint_access(flag(w[1]), flag(w[2]), flag(w[3]))),
                "H" => match $lane::challenge_param(&string(w[1]), &string(w[2])) {
                    Some(span) => format!("{},{}", span.start, span.end),
                    None => "none".into(),
                },
                "U" => list(&$lane::protected_urls(&string(w[1]), &string(w[2]), &optional(w[3]))),
                "V" => list(&$lane::auth_meta_urls(&string(w[1]), &string(w[2]))),
                "I" => $lane::issuer_same(&string(w[1]), &string(w[2])).to_string(),
                "M" => format!("{:?}", $lane::meta_verdict(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]), flag(w[5]), flag(w[6]), flag(w[7]), flag(w[8]), flag(w[9]), flag(w[10]))),
                "D" => format!("{:?}", $lane::discover_verdict(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]))),
                "W" => $lane::scope_words(&string(w[1])).to_string(),
                "O" => format!("{:?}", $lane::scope_source(number(w[1]), flag(w[2]))),
                "R" => $lane::authorize_reserved(&string(w[1])).to_string(),
                "T" => hex($lane::set_pair(&string(w[1]), &string(w[2]), &string(w[3])).as_str().as_bytes()),
                "Q" => {
                    let extras: Vec<$lane::Extra> = pairs(w[8]).into_iter().map(|(name, value)| $lane::Extra { name, value }).collect();
                    hex($lane::authorize_query(&string(w[1]), &string(w[2]), &string(w[3]), &string(w[4]), &string(w[5]), &optional(w[6]), &string(w[7]), &extras).as_str().as_bytes())
                }
                _ => panic!("unknown case {}", w[0]),
            };
            println!("{out}");
        }
    };
}

fn sample(calls: usize, mut call: impl FnMut()) -> f64 {
    let start = Instant::now();
    for _ in 0..calls { call(); }
    start.elapsed().as_nanos() as f64 / calls as f64
}

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_unstable_by(|a, b| a.total_cmp(b));
    samples[samples.len() / 2]
}

const CELLS: [(&str, usize); 5] = [("challenge_param_M", 20), ("authorize_query_M", 20), ("canonical_resource_M", 20),
    ("set_pair_M", 20), ("secure_access_tiny", 2_000_000)];

// M cells: a 3.6 MB header with the needle last, 500 extra records, a long slash tail, a 2000-pair query, one tiny verdict.
struct Inputs { header: String, scope: Option<String>, path: String, query: String }

fn make_inputs() -> Inputs {
    Inputs {
        header: format!("{}scope=\"read write\"", "Bearer x=y, ".repeat(300_000)),
        scope: Some("r w".to_string()),
        path: format!("/{}{}", "seg/".repeat(200_000), "////"),
        query: (0..2000).map(|i| format!("k{i}=v{i}")).collect::<Vec<_>>().join("&"),
    }
}

macro_rules! extras {
    ($lane:ident) => {
        (0..500).map(|i| $lane::Extra { name: format!("p{i}"), value: format!("v{i}") }).collect::<Vec<$lane::Extra>>()
    };
}

macro_rules! cell {
    ($lane:ident, $name:expr, $calls:expr, $input:expr, $extras:expr) => {
        match $name {
            "challenge_param_M" => sample($calls, || {
                black_box($lane::challenge_param(black_box(&$input.header), black_box("scope")));
            }),
            "authorize_query_M" => sample($calls, || {
                black_box($lane::authorize_query(black_box("a=b"), "cid", "http://127.0.0.1:1/cb", "chal", "st",
                    &$input.scope, "https://m.example/mcp", black_box(&$extras)));
            }),
            "canonical_resource_M" => sample($calls, || {
                black_box($lane::canonical_resource("https:", "m.example", black_box(&$input.path), ""));
            }),
            "set_pair_M" => sample($calls, || {
                black_box($lane::set_pair(black_box(&$input.query), "k1000", "x"));
            }),
            "secure_access_tiny" => sample($calls, || {
                black_box($lane::secure_access(black_box(true), black_box(false), black_box(true), black_box(true), black_box(true)));
            }),
            _ => panic!("unknown cell"),
        }
    };
}

// Hand and Pruv alternate inside every round; the order flips each round.
#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use sol as pruv;
    let input = make_inputs();
    let (hx, px) = (extras!(hand), extras!(pruv));
    for (name, calls) in CELLS {
        let mut h = Vec::with_capacity(rounds);
        let mut p = Vec::with_capacity(rounds);
        for round in 0..rounds {
            if round % 2 == 0 {
                h.push(cell!(hand, name, calls, input, hx));
                p.push(cell!(pruv, name, calls, input, px));
            } else {
                p.push(cell!(pruv, name, calls, input, px));
                h.push(cell!(hand, name, calls, input, hx));
            }
        }
        let (h, p) = (median(h), median(p));
        println!("{name} {h:.3} {p:.3}");
    }
}

// Allocations and peak heap growth of one cell on one lane, in a process of its own (run.py reads its max RSS).
#[cfg(not(hand_only))]
fn memory(name: &str, lane: &str) {
    use sol as pruv;
    let input = make_inputs();
    let (hx, px) = (extras!(hand), extras!(pruv));
    let calls = CELLS.iter().find(|c| c.0 == name).unwrap().1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let allocs = ALLOCS.load(Ordering::Relaxed);
    match lane {
        "hand" => { cell!(hand, name, calls, input, hx); }
        "pruv" => { cell!(pruv, name, calls, input, px); }
        _ => panic!("expected lane"),
    }
    println!("{} {}", ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        #[cfg(not(hand_only))]
        Some("perf") => {
            let rounds = args.next().unwrap().parse().unwrap();
            assert!(rounds > 0);
            perf(rounds);
        }
        #[cfg(not(hand_only))]
        Some("mem") => {
            let name = args.next().unwrap();
            memory(&name, &args.next().unwrap());
        }
        Some("cases") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            match args.next().as_deref() {
                Some("hand") => cases!(hand, input),
                #[cfg(not(hand_only))]
                Some("pruv") => cases!(sol, input),
                _ => panic!("expected lane"),
            }
        }
        _ => panic!("expected cases, perf or mem"),
    }
}
