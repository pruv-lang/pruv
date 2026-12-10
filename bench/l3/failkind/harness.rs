#![allow(dead_code, unused_imports)]
// LMAP-BK / LMAP-AAW harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <class bytes>
// <models bytes> <models lines>` times both lanes; `mem <class bytes> <models bytes> <models lines> <lane>` counts one
// run's allocations and peak heap. The compiled Pruv module is @SOL@, the hand Rust is @HAND@.
// Texts are `<hex>*<count>` runs joined by `+` (`-` for empty); outputs as judge.mjs prints them. The number codes of
// the enums exist only here and in judge.mjs. Inputs are built before the timed loop.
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn text_of(w: &str) -> String {
    if w == "-" { return String::new(); }
    let mut s = String::new();
    for c in w.split('+') {
        let (h, k) = c.split_once('*').unwrap();
        s.push_str(&unhex(h).repeat(k.parse().unwrap()));
    }
    s
}
/// hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig)
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return b.iter().map(|x| format!("{x:02x}")).collect(); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}
fn ints(w: &str) -> Vec<u64> { if w == "-" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }
fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }

type Lane = Box<dyn Fn() -> u64>;

macro_rules! host {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::{b, dig, ints, text_of, Lane, $m};
            use std::hint::black_box;

            fn failure(k: $m::FailureKind) -> i64 {
                use $m::FailureKind as K;
                match k {
                    K::UsageLimit => 0, K::ContextWindow => 1, K::RetryLater => 2, K::Auth => 3, K::Policy => 4,
                    K::Sandbox => 5, K::Other => 6,
                }
            }
            fn cause(c: Option<$m::FailureCause>) -> i64 {
                match c { None => -1, Some($m::FailureCause::Overloaded) => 0, Some($m::FailureCause::LocalInput) => 1 }
            }
            fn activity(a: $m::Activity) -> String {
                use $m::ActivityKind as K;
                let kind = match a.kind {
                    K::Note => 0, K::Reasoning => 1, K::Plan => 2, K::Command => 3, K::FileChange => 4, K::Tool => 5,
                    K::WebSearch => 6, K::Image => 7, K::Agent => 8, K::Notice => 9,
                };
                let action = match a.action {
                    None => -1, Some($m::ToolAction::Read) => 0, Some($m::ToolAction::Search) => 1,
                    Some($m::ToolAction::List) => 2,
                };
                format!("{kind}|{action}")
            }
            fn state(v: &$m::ModelsVerdict) -> i64 {
                match v {
                    $m::ModelsVerdict::LoginRequired => 0,
                    $m::ModelsVerdict::Unknown => 1,
                    $m::ModelsVerdict::Ready(..) => 2,
                }
            }
            fn models(v: &[$m::EngineModel]) -> String {
                let ids: Vec<String> = v.iter().map(|m| dig(m.id.as_bytes())).collect();
                let labels: Vec<String> = v.iter().map(|m| dig(m.label.as_bytes())).collect();
                format!("{}|{}", ids.join(","), labels.join(","))
            }
            fn given(has: &str, text: &str) -> Option<String> { if has == "1" { Some(text_of(text)) } else { None } }

            pub fn case(w: &[&str]) -> String {
                let t = |i: usize| text_of(w[i]);
                match w[0] {
                    "CL" => {
                        let r = $m::clip(&t(1), w[2].parse().unwrap());
                        format!("{}|{}", b(r.truncated), dig(r.value.as_bytes()))
                    }
                    "LN" => $m::lines(&t(1)).to_string(),
                    "PT" => match $m::plain_title(&given(w[1], w[2])) {
                        Some(v) => format!("S{}", dig(v.as_bytes())),
                        None => "N".into(),
                    },
                    "GF" => failure($m::grok_failure_of(&t(1))).to_string(),
                    "GC" => cause($m::grok_cause_of(&t(1))).to_string(),
                    "AK" => activity($m::activity_kind(&given(w[1], w[2]), &given(w[3], w[4]), w[5] == "1")),
                    "MO" => b($m::model_ok(&t(1))).into(),
                    "NS" => b($m::not_signed_in(&t(1))).into(),
                    "LC" => b($m::lost_conversation(&t(1))).into(),
                    "AF" => failure($m::agy_failure_of(&t(1))).to_string(),
                    "AC" => cause($m::agy_cause_of(&t(1))).to_string(),
                    "PV" => match $m::parse_version(&t(1)) {
                        Some(v) => format!("1|{}|{}|{}", v.major, v.minor, v.patch),
                        None => "0|0|0|0".into(),
                    },
                    "OL" => b($m::older(&ints(w[1]), &ints(w[2]))).into(),
                    "PM" => models(&$m::parse_models(&t(1))),
                    "MS" => {
                        let code: Option<i64> = if w[1] == "1" { Some(w[2].parse().unwrap()) } else { None };
                        let out = t(3);
                        let v = $m::agy_models_verdict(code, &out, &t(4));
                        // a ready verdict carries parse_models(stdout)
                        if let $m::ModelsVerdict::Ready(list) = &v {
                            if models(list) != models(&$m::parse_models(&out)) { return "BADMODELS".into(); }
                        }
                        state(&v).to_string()
                    }
                    "CK" => failure($m::claude_failure_kind(&given(w[1], w[2]), &t(3), w[4] == "1")).to_string(),
                    "CC" => cause($m::claude_failure_cause(&given(w[1], w[2]), &t(3))).to_string(),
                    x => panic!("bad case {x}"),
                }
            }

            /// the five perf lanes in order: grokfail, agyfail, claude, title, models
            pub fn lanes(class: &str, listing: &str) -> Vec<Lane> {
                let (g, a, c) = (class.to_string(), class.to_string(), class.to_string());
                let title = Some(class.to_string());
                let text = class.to_string();
                let m = listing.to_string();
                vec![
                    Box::new(move || {
                        let t = black_box(g.as_str());
                        (failure($m::grok_failure_of(t)) + cause($m::grok_cause_of(t))) as u64
                    }),
                    Box::new(move || {
                        let t = black_box(a.as_str());
                        (failure($m::agy_failure_of(t)) + cause($m::agy_cause_of(t))) as u64
                            + $m::lost_conversation(t) as u64
                    }),
                    Box::new(move || {
                        let t = black_box(c.as_str());
                        (failure($m::claude_failure_kind(&None, t, false)) + cause($m::claude_failure_cause(&None, t))) as u64
                    }),
                    Box::new(move || {
                        $m::plain_title(black_box(&title)).map_or(0, |v| v.len()) as u64 + $m::lines(&text) as u64
                    }),
                    Box::new(move || {
                        let t = black_box(m.as_str());
                        $m::parse_models(t).len() as u64 + state(&$m::agy_models_verdict(Some(0), t, "")) as u64
                    }),
                ]
            }
        }
    };
}
host!(hand, on_hand);
host!(sol, on_sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", on_hand::case(&w), on_sol::case(&w))
}

// ---------------------------------------------------------------- perf (smoke)
const NAMES: [&str; 5] = ["grokfail", "agyfail", "claude", "title", "models"];

/// classifier text of `n` bytes with no pattern hit: ASCII words with near-miss prefixes and an astral char
fn class_text(n: usize) -> String {
    let unit = "conversat rate-lim quota_ 4290 5x9 timed overload contex hook — sign-on 😀 api erro ";
    let mut s = String::with_capacity(n + unit.len());
    while s.len() < n { s.push_str(unit); }
    while s.len() > n { s.pop(); }
    s
}
/// `agy models` output of `n` bytes in `lines` lines: `id<TAB>label`, a duplicate id every 7th line
fn models_text(n: usize, lines: usize) -> String {
    let per = n / lines;
    let mut s = String::with_capacity(n + 64);
    for k in 0..lines {
        let id = if k % 7 == 6 { format!("model-{}", k - 1) } else { format!("model-{k}") };
        let mut line = format!("{id}\tModel {k} ");
        while line.len() + 1 < per { line.push('x'); }
        s.push_str(&line);
        s.push('\n');
    }
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

/// one hand / Pruv lane pair per cell, timed alternately (the order flips each round) so drift hits both
fn perf(rounds: usize, nclass: usize, nmodels: usize, nlines: usize) {
    let (class, listing) = (class_text(nclass), models_text(nmodels, nlines));
    let (hand, pruv) = (on_hand::lanes(&class, &listing), on_sol::lanes(&class, &listing));
    for (k, name) in NAMES.iter().enumerate() {
        let n = if *name == "models" { format!("{nmodels}/{nlines}") } else { format!("{nclass}") };
        let pair = [&hand[k], &pruv[k]];
        let checks = [pair[0](), pair[1]()];
        let mut times: [Vec<u128>; 2] = [Vec::new(), Vec::new()];
        for r in 0..rounds {
            for j in 0..2 {
                let x = (r + j) % 2;
                let t = Instant::now();
                black_box(pair[x]());
                times[x].push(t.elapsed().as_nanos());
            }
        }
        for (x, lane) in ["hand", "pruv"].iter().enumerate() {
            println!("{{\"lane\":\"{name}_{lane}\",\"n\":\"{n}\",\"median_ns\":{},\"check\":{}}}", median(times[x].clone()), checks[x]);
        }
    }
}

fn mem(nclass: usize, nmodels: usize, nlines: usize, lane: &str) {
    let (class, listing) = (class_text(nclass), models_text(nmodels, nlines));
    let (name, side) = lane.rsplit_once('_').unwrap();
    let lanes = if side == "hand" { on_hand::lanes(&class, &listing) } else { on_sol::lanes(&class, &listing) };
    let run = &lanes[NAMES.iter().position(|n| *n == name).expect("lane")];
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&a[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() { out.push_str(&case(line)); out.push('\n'); }
            print!("{out}");
        }
        "perf" => perf(a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap()),
        "mem" => mem(a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap(), &a[5]),
        x => panic!("bad mode {x}"),
    }
}
