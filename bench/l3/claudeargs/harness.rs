#![allow(dead_code, unused_imports)]
// LMAP-UK harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Case lines (texts `x<hex of UTF-8>`, options `-`, lists `n item..`):
//   TL web_off part | CA model thread mode(-rpw) effort eph part user_mcp web_off fork rewind settings prompt | WV tool host n sites..
//   FA n args.. | RC has_list n (path kind)*n | SC model thread eph scratch | RO part has_relays mode eph
//   LT n folders.. part light | CW tokens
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
        let now = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size(), Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "-" { None } else { Some(unhex(w)) } }
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn lst(v: &[String]) -> String { if v.is_empty() { "L_".into() } else { format!("L{}", v.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",")) } }
fn list(w: &[&str], at: usize) -> (Vec<String>, usize) { let n: usize = w[at].parse().unwrap(); ((0..n).map(|k| unhex(w[at + 1 + k])).collect(), at + 1 + n) }
fn bit(w: &str) -> bool { w == "1" }
fn mode_h(w: &str) -> Option<hand::Mode> { match w { "-" => None, "r" => Some(hand::Mode::Research), "p" => Some(hand::Mode::Plan), _ => Some(hand::Mode::Work) } }
fn mode_s(w: &str) -> Option<sol::Mode> { match w { "-" => None, "r" => Some(sol::Mode::Research), "p" => Some(sol::Mode::Plan), _ => Some(sol::Mode::Work) } }
fn verdict_h(v: hand::Verdict) -> &'static str { match v { hand::Verdict::Scope => "S", hand::Verdict::Pass => "P", hand::Verdict::Deny => "D" } }
fn verdict_s(v: sol::Verdict) -> &'static str { match v { sol::Verdict::Scope => "S", sol::Verdict::Pass => "P", sol::Verdict::Deny => "D" } }
fn lab(l: &Option<String>) -> String { match l { Some(s) => hex(s), None => "-".into() } }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "TL" => { let (a, b) = (bit(w[1]), bit(w[2])); format!("{}|{}", lst(&hand::tool_list(a, b)), lst(&sol::tool_list(a, b))) }
        "CA" => {
            let model = unhex(w[1]);
            let (thread, effort, rewind) = (opt(w[2]), opt(w[4]), opt(w[10]));
            let (settings, prompt) = (unhex(w[11]), unhex(w[12]));
            let (eph, part, um, wo, fork) = (bit(w[5]), bit(w[6]), bit(w[7]), bit(w[8]), bit(w[9]));
            let oh = hand::ArgOpts { mode: mode_h(w[3]), effort: effort.clone(), ephemeral: eph, participant: part, user_mcp: um, web_off: wo, fork, rewind_at: rewind.clone() };
            let os = sol::ArgOpts { mode: mode_s(w[3]), effort, ephemeral: eph, participant: part, user_mcp: um, web_off: wo, fork, rewind_at: rewind };
            format!("{}|{}", lst(&hand::claude_args(&model, &thread, &oh, &settings, &prompt)), lst(&sol::claude_args(&model, &thread, &os, &settings, &prompt)))
        }
        "WV" => {
            let (tool, host) = (unhex(w[1]), opt(w[2]));
            let n: usize = w[3].parse().unwrap();
            let sites: Vec<String> = (0..n).map(|k| unhex(w[4 + k])).collect();
            format!("{}|{}", verdict_h(hand::web_scope_verdict(&tool, &host, &sites)), verdict_s(sol::web_scope_verdict(&tool, &host, &sites)))
        }
        "FA" => { let (a, _) = list(&w, 1); format!("{}|{}", lst(&hand::fingerprint_args(&a)), lst(&sol::fingerprint_args(&a))) }
        "RC" => {
            let has = bit(w[1]);
            let n: usize = w[2].parse().unwrap();
            let ih: Vec<hand::MemIn> = (0..n).map(|k| hand::MemIn { path: opt(w[3 + 2 * k]), kind: opt(w[4 + 2 * k]) }).collect();
            let is: Vec<sol::MemIn> = (0..n).map(|k| sol::MemIn { path: opt(w[3 + 2 * k]), kind: opt(w[4 + 2 * k]) }).collect();
            let a: Vec<String> = hand::read_context_usage(has, &ih).iter().map(|f| format!("{}:{}:{}", hex(&f.path), f.kind, lab(&f.label))).collect();
            let b: Vec<String> = sol::read_context_usage(has, &is).iter().map(|f| format!("{}:{}:{}", hex(&f.path), f.kind, lab(&f.label))).collect();
            let f = |v: Vec<String>| if v.is_empty() { "R_".to_string() } else { format!("R{}", v.join(",")) };
            // has_list false: an empty result is the host's "undefined" (U); anything else is shown
            let g = |v: Vec<String>| if has { f(v) } else if v.is_empty() { "U".to_string() } else { f(v) };
            format!("{}|{}", g(a), g(b))
        }
        "SC" => {
            let (model, thread, eph, scratch) = (unhex(w[1]), opt(w[2]), bit(w[3]), opt(w[4]));
            let eh = match hand::spec_check(&model, &thread, eph, &scratch) { None => "N".to_string(), Some(e) => format!("E{}", e as i64) };
            let es = match sol::spec_check(&model, &thread, eph, &scratch) { None => "N".to_string(), Some(e) => format!("E{}", e as i64) };
            format!("{eh}|{es}")
        }
        "RO" => {
            let (p, r, e) = (bit(w[1]), bit(w[2]), bit(w[4]));
            let t = |b: bool| if b { "T" } else { "F" };
            format!("{}|{}", t(hand::relays_on(p, r, mode_h(w[3]), e)), t(sol::relays_on(p, r, mode_s(w[3]), e)))
        }
        "LT" => {
            let (f, at) = list(&w, 1);
            let (p, l) = (bit(w[at]), bit(w[at + 1]));
            format!("{}|{}", lst(&hand::launch_tail(&f, p, l)), lst(&sol::launch_tail(&f, p, l)))
        }
        "CW" => {
            let t: Option<i64> = if w[1] == "-" { None } else { Some(w[1].parse().unwrap()) };
            let f = |r: Option<String>| match r { None => "N".to_string(), Some(s) => format!("S{}", hex(&s)) };
            format!("{}|{}", f(hand::compact_window(t)), f(sol::compact_window(t)))
        }
        _ => panic!("case kind {}", w[0]),
    }
}

fn median(v: &mut Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// perf lanes: name, n calls. Each lane is timed hand / pruv alternately; allocs and peak per round are read from the counting allocator.
fn perf(rounds: usize, calls: usize) {
    let sites: Vec<String> = (0..20).map(|i| format!("site{i}.example.com")).collect();
    let args40: Vec<String> = (0..40).map(|i| match i % 8 { 0 => "--resume".into(), 1 => "sid".into(), 2 => "--fork-session".into(), _ => format!("--flag-{i}") }).collect();
    let args4000: Vec<String> = (0..4000).map(|i| match i % 8 { 0 => "--resume".into(), 1 => "sid".into(), 2 => "--fork-session".into(), _ => format!("--flag-{i}") }).collect();
    let items_h: Vec<hand::MemIn> = (0..100).map(|i| hand::MemIn { path: Some(format!("/home/user/project/{}/rules/{i}.md", "deep/".repeat(40))), kind: Some(["User", "Project", "Local", "Managed", "AutoMem", "Custom kind label"][i % 6].to_string()) }).collect();
    let items_s: Vec<sol::MemIn> = (0..100).map(|i| sol::MemIn { path: Some(format!("/home/user/project/{}/rules/{i}.md", "deep/".repeat(40))), kind: Some(["User", "Project", "Local", "Managed", "AutoMem", "Custom kind label"][i % 6].to_string()) }).collect();
    let thread = Some("123e4567-e89b-12d3-a456-426614174000".to_string());
    let mk_h = |i: usize| hand::ArgOpts { mode: [None, Some(hand::Mode::Plan), Some(hand::Mode::Research), Some(hand::Mode::Work)][i % 4], effort: if i % 3 == 0 { Some("high".into()) } else { None }, ephemeral: i % 5 == 0, participant: i % 7 == 0, user_mcp: i % 2 == 0, web_off: i % 11 == 0, fork: i % 13 == 0, rewind_at: if i % 17 == 0 { Some("msg-1".into()) } else { None } };
    let mk_s = |i: usize| sol::ArgOpts { mode: [None, Some(sol::Mode::Plan), Some(sol::Mode::Research), Some(sol::Mode::Work)][i % 4], effort: if i % 3 == 0 { Some("high".into()) } else { None }, ephemeral: i % 5 == 0, participant: i % 7 == 0, user_mcp: i % 2 == 0, web_off: i % 11 == 0, fork: i % 13 == 0, rewind_at: if i % 17 == 0 { Some("msg-1".into()) } else { None } };
    macro_rules! lane {
        ($name:expr, $n:expr, $hand:expr, $sol:expr) => {{
            let mut th = Vec::new(); let mut ts = Vec::new();
            let (mut ah, mut as_, mut ph, mut ps) = (0u64, 0u64, 0usize, 0usize);
            let mut ch = 0u64; let mut cs = 0u64;
            for _ in 0..rounds {
                for lane in 0..2 {
                    ALLOCS.store(0, Ordering::Relaxed); PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
                    let t = Instant::now();
                    let c: u64 = if lane == 0 { $hand } else { $sol };
                    let e = t.elapsed().as_nanos();
                    let (al, pk) = (ALLOCS.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed) - 0);
                    if lane == 0 { th.push(e); ah = al; ph = pk; ch = c } else { ts.push(e); as_ = al; ps = pk; cs = c }
                }
            }
            println!("{{\"lane\":\"{}_hand\",\"n\":{},\"median_ns\":{},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}", $name, $n, median(&mut th), ah, ph, ch);
            println!("{{\"lane\":\"{}_pruv\",\"n\":{},\"median_ns\":{},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}", $name, $n, median(&mut ts), as_, ps, cs);
        }};
    }
    lane!("claude_args", calls, { let mut s = 0u64; for i in 0..calls { s += hand::claude_args("sonnet", &if i % 3 == 0 { thread.clone() } else { None }, &mk_h(i), "{\"permissions\":{}}", "PROMPT").len() as u64; } s },
        { let mut s = 0u64; for i in 0..calls { s += sol::claude_args("sonnet", &if i % 3 == 0 { thread.clone() } else { None }, &mk_s(i), "{\"permissions\":{}}", "PROMPT").len() as u64; } s });
    lane!("fingerprint40", calls, { let mut s = 0u64; for _ in 0..calls { s += hand::fingerprint_args(&args40).len() as u64; } s },
        { let mut s = 0u64; for _ in 0..calls { s += sol::fingerprint_args(&args40).len() as u64; } s });
    let big = (calls / 100).max(1);
    lane!("fingerprint4000", big, { let mut s = 0u64; for _ in 0..big { s += hand::fingerprint_args(&args4000).len() as u64; } s },
        { let mut s = 0u64; for _ in 0..big { s += sol::fingerprint_args(&args4000).len() as u64; } s });
    let ctx = (calls / 10).max(1);
    lane!("read_context", ctx, { let mut s = 0u64; for _ in 0..ctx { s += hand::read_context_usage(true, &items_h).len() as u64; } s },
        { let mut s = 0u64; for _ in 0..ctx { s += sol::read_context_usage(true, &items_s).len() as u64; } s });
    lane!("web_scope", calls, { let mut s = 0u64; for i in 0..calls { s += hand::web_scope_verdict("WebFetch", &Some(format!("a{}.site{}.example.com", i % 7, i % 25)), &sites) as u64; } s },
        { let mut s = 0u64; for i in 0..calls { s += sol::web_scope_verdict("WebFetch", &Some(format!("a{}.site{}.example.com", i % 7, i % 25)), &sites) as u64; } s });
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&a[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(a[2].parse().unwrap(), a[3].parse().unwrap()),
        _ => panic!("mode"),
    }
}
