#![allow(dead_code, unused_imports)]
// LMAP-FC harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes, hand
// and Pruv alternating round by round (cell `L` speed_pick, `M` model_change). The compiled Pruv module and the hand
// Rust are the two `#[path]` mods. `&Vec<..>` passes as both params (the hand takes slices). The Vec<i64> results are
// PruvOwned<i64> on rs/llvm; both are read through `as_slice()`.
// The harness is the host: it reads model_plan, picks the model list with account_list, calls model_change with the
// dep answers of the case, and writes the fields from the returned codes, printing them as judge.mjs does.
// Line formats (texts hex UTF-8, `-` the empty text; kind 0 undefined, 1 null, 2 text; has 0/1):
//   T <temporary> <engine>
//   K <explicit> <kind> <speed> <model> <list>
//   M <req engine> <sess engine> <temporary> <engine on> <acct kind> <acct> <sess has acct> <sess acct> <pickable>
//     <acct engine> <run as> <login ok> <effort kind> <answer kind> <answer> <sess has effort> <sess effort> <req model>
//     <sess model> <sess has speed> <sess speed> <assistant> <account list> <engine list>
//   E <has engine> <effort kind> <effort> <answer has> <answer> <sess has effort> <sess effort>
//   S <has engine> <speed kind> <speed> <sess model> <sess has acct> <sess acct> <sess has speed> <sess speed>
//     <account list> <engine list>
//   list: `<models> <speed ids>`, models `=` (none) or `<id>.<start>.<end>` joined by `/`, speed ids `=` or joined by `/`
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

const IDS: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{:02x}", b)).collect()
}
fn opt(has: bool, s: &str) -> String { if has { hex(s) } else { "~".to_string() } }
fn num(t: &str) -> i64 { t.parse().unwrap() }

struct List { models: Vec<String>, ms: Vec<i64>, me: Vec<i64>, ids: Vec<String> }
fn parse_list(models: &str, ids: &str) -> List {
    let mut l = List { models: vec![], ms: vec![], me: vec![], ids: vec![] };
    if models != "=" {
        for r in models.split('/') {
            let f: Vec<&str> = r.split('.').collect();
            l.models.push(unhex(f[0])); l.ms.push(num(f[1])); l.me.push(num(f[2]));
        }
    }
    if ids != "=" {
        l.ids = ids.split('/').map(unhex).collect();
    }
    l
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        match t[0] {
            "T" => $m::temporary_engine(num(t[1]), num(t[2])).to_string(),
            "K" => {
                let l = parse_list(t[5], t[6]);
                let k = $m::speeds_of(&l.models, &unhex(t[4]));
                let speeds: Vec<String> = if k >= 0 { l.ids[l.ms[k as usize] as usize..l.me[k as usize] as usize].to_vec() } else { vec![] };
                let r = $m::speed_pick(num(t[1]), num(t[2]), &speeds, &unhex(t[3]));
                if r == -2 { "R".to_string() } else if r < 0 { "~".to_string() } else { hex(&speeds[r as usize]) }
            }
            "M" => {
                let (re, se, ra_kind, rf_kind) = (num(t[1]), num(t[2]), num(t[5]), num(t[13]));
                let (ra, sa, ev, sf, rm, sm, ss) = (unhex(t[6]), unhex(t[8]), unhex(t[15]), unhex(t[17]), unhex(t[18]), unhex(t[19]), unhex(t[21]));
                let sa_has = num(t[7]);
                let plan_v = $m::model_plan(re, se, ra_kind, rf_kind);
                let plan = plan_v.as_slice();
                let (present, acct): (bool, &str) = match plan[0] { 1 => (true, &ra), 2 => (sa_has != 0, &sa), _ => (false, "") };
                let l = if $m::account_list(present as i64, acct) { parse_list(t[23], t[24]) } else { parse_list(t[25], t[26]) };
                let r = $m::model_change(re, se, num(t[3]), num(t[4]), ra_kind, &ra, sa_has, &sa, num(t[9]), num(t[10]),
                                         num(t[11]), num(t[12]), rf_kind, num(t[14]), &ev, num(t[16]), &sf, &rm, &sm,
                                         &l.models, &l.ms, &l.me, &l.ids, num(t[20]), &ss, num(t[22]));
                let r = r.as_slice();
                let mut out = if r[0] != 0 {
                    format!("R{}", r[0])
                } else if r[1] == 0 {
                    "N".to_string()
                } else {
                    let eng = if r[4] >= 0 { IDS[r[4] as usize] } else if se >= 0 { IDS[se as usize] } else { "~" };
                    let mode = if r[5] >= 0 { format!("mode-{}", IDS[r[5] as usize]) } else { "orig".to_string() };
                    let account = match r[6] { 1 => hex(&ra), 2 => hex(&sa), _ => "~".to_string() };
                    format!("C {} {} {} {} {} {}", hex(&rm), opt(r[2] == 1, &ev), opt(r[3] >= 0, if r[3] >= 0 { &l.ids[r[3] as usize] } else { "" }),
                            eng, mode, account)
                };
                if r[0] == 0 || r[0] == 7 {
                    out += &format!(" |{}:{}", if plan[1] == 1 { "x" } else { "k" }, opt(present, acct));
                }
                out
            }
            "E" => match $m::effort_change(num(t[1]), (num(t[2]) == 2) as i64, &unhex(t[3]), num(t[4]), &unhex(t[5]), num(t[6]), &unhex(t[7])) {
                3 => "R".to_string(),
                0 => "N".to_string(),
                1 => format!("C {}", hex(&unhex(t[5]))),
                _ => "C ~".to_string(),
            },
            "S" => {
                let l = if $m::account_list(num(t[5]), &unhex(t[6])) { parse_list(t[9], t[10]) } else { parse_list(t[11], t[12]) };
                let rs = unhex(t[3]);
                match $m::speed_change(num(t[1]), num(t[2]), &rs, &unhex(t[4]), &l.models, &l.ms, &l.me, &l.ids, num(t[7]), &unhex(t[8])) {
                    -3 => "R".to_string(),
                    -2 => "N".to_string(),
                    -1 => "C ~".to_string(),
                    k => format!("C {}", hex(&l.ids[k as usize])),
                }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// L: speed_pick over one model's 8 speeds, 100,000 picks per round (the speed cycles through the 8 and one miss, keep and
// explicit alternating). M: model_change over 50 models of 4 speeds each, 1,000 requests per round (the requested model
// cycles through the 50 and one miss, the session speed through each model's region).
struct Perf { speeds: Vec<String>, picks: Vec<String>, models: Vec<String>, ms: Vec<i64>, me: Vec<i64>, ids: Vec<String> }
fn perf_data() -> Perf {
    let speeds: Vec<String> = (0..8).map(|k| format!("speed-tier-{k}")).collect();
    let mut picks = speeds.clone(); picks.push("speed-tier-x".to_string());
    let (mut models, mut ms, mut me, mut ids) = (vec![], vec![], vec![], vec![]);
    for k in 0..50 {
        models.push(format!("model-family-{k:03}"));
        ms.push(ids.len() as i64);
        for s in 0..4 { ids.push(format!("speed-{s}")); }
        me.push(ids.len() as i64);
    }
    Perf { speeds, picks, models, ms, me, ids }
}

macro_rules! lane_l {
    ($m:ident, $p:expr) => {{
        let p: &Perf = $p;
        let mut s = 0u64;
        for i in 0..100_000usize {
            s = s.wrapping_add($m::speed_pick((i & 1) as i64, 2, black_box(&p.speeds), &p.picks[i % 9]) as u64);
        }
        s
    }};
}
macro_rules! lane_m {
    ($m:ident, $p:expr) => {{
        let p: &Perf = $p;
        let mut s = 0u64;
        for i in 0..1000usize {
            let rm = if i % 51 == 50 { "model-missing" } else { &p.models[i % 51] };
            let r = $m::model_change(1, 1, 0, 1, 0, "", 0, "", 1, 1, 0, 1, 0, 1, "high", 1, "low", rm, &p.models[0],
                                     black_box(&p.models), &p.ms, &p.me, &p.ids, 1, &p.ids[i % 5], 0);
            let r = r.as_slice();
            s = s.wrapping_add((r[1] * 7 + r[3]) as u64);
        }
        s
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let p: &'static Perf = Box::leak(Box::new(perf_data()));
    let (calls, name): (usize, &str) = if cell == "L" { (100_000, "speed_pick") } else { (1000, "model_change") };
    let lanes: [Box<dyn Fn() -> u64>; 2] = if cell == "L" {
        [Box::new(move || lane_l!(hand, p)), Box::new(move || lane_l!(sol, p))]
    } else {
        [Box::new(move || lane_m!(hand, p)), Box::new(move || lane_m!(sol, p))]
    };
    let (mut times, mut allocs, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2]);
    for f in lanes.iter() { black_box(f()); }
    // alternate: even rounds hand first, odd rounds Pruv first
    for r in 0..rounds {
        for j in 0..2 {
            let k = if r % 2 == 0 { j } else { 1 - j };
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            sums[k] = black_box(lanes[k]());
            times[k].push(t.elapsed().as_nanos());
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for (k, tag) in [(0, "hand"), (1, "pruv")] {
        let m = median(times[k].clone());
        println!("{{\"lane\":\"{name}_{tag}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{},\"check\":{}}}",
            m as f64 / calls as f64, allocs[k] / rounds as u64, sums[k]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <L|M>"),
    }
}
