#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-AP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv String result is read through @SB@ (`.as_bytes()` on
// rs/rust, `.as_slice()` of the PruvOwned<u8> an rs/llvm entry returns); a Vec<i64> param goes through iv() (a Vec on
// rs/rust, a PruvOwned<i64> on rs/llvm, `--cfg llvm`). The fillSlot / fillPreset entries take Vec<String> next to
// Vec<i64> params; rs/llvm refuses them (LMAPAJ-G1), so they are built only with `--cfg sp` and that lane prints `wait`
// for S / P cases.
// Line formats (texts are hex UTF-8, `-` is the empty text or an empty list):
//   R|O|A|D <role>   I <engine>   T <model hex>   E <level> <efforts>
//   S <tier> <level> <other 0|1> <example engine> <example pattern hex> <mode> <avoid> <models>
//   P <id> <models>   G <base> <layers>
// efforts: `-` or `x<hex>` words joined by `/`; models: `-` or `<engine>:<model hex>:<modes bit set>:<efforts>` joined
// by `,`; base: `-` or ids joined by `,`; layers: `-` or `<ts>:<ids joined by .>:<fs>:<f>:<ss>:<s>` joined by `;`.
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

#[cfg(llvm)]
fn iv(v: &Vec<i64>) -> sol::pruv_owned::PruvOwned<i64> { sol::pruv_owned::PruvOwned::from_slice(v) }
#[cfg(not(llvm))]
fn iv(v: &Vec<i64>) -> Vec<i64> { v.clone() }

fn unhex(h: &str) -> String {
    if h == "-" || h.is_empty() { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn opt(o: Option<&[u8]>) -> String { match o { None => "N".into(), Some(b) => "S".to_string() + &hx(b) } }
fn efforts(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split('/').map(|w| unhex(&w[1..])).collect()
}
fn ids(h: &str, sep: char) -> Vec<i64> {
    if h == "-" || h.is_empty() { return Vec::new(); }
    h.split(sep).map(|x| x.parse().unwrap()).collect()
}

// the per-field model params: engines, models, modes, effort words, cumulative effort ends
pub struct Models { engines: Vec<i64>, models: Vec<String>, modes: Vec<i64>, words: Vec<String>, ends: Vec<i64> }
fn models(h: &str) -> Models {
    let mut m = Models { engines: vec![], models: vec![], modes: vec![], words: vec![], ends: vec![] };
    if h == "-" { return m; }
    for item in h.split(',') {
        let f: Vec<&str> = item.split(':').collect();
        m.engines.push(f[0].parse().unwrap());
        m.models.push(unhex(f[1]));
        m.modes.push(f[2].parse().unwrap());
        m.words.extend(efforts(f[3]));
        m.ends.push(m.words.len() as i64);
    }
    m
}
fn target(m: &Models, index: i64, effort: Option<&[u8]>) -> String {
    if index < 0 { return "N".into(); }
    let i = index as usize;
    format!("{},{},{}", m.engines[i], hx(m.models[i].as_bytes()), opt(effort))
}

#[cfg(sp)]
fn slot(w: &[&str], m: &Models) -> (String, String) {
    let n = |k: usize| -> i64 { w[k].parse().unwrap() };
    let (tier, l, o, xe, xp, mode, av) = (n(1), n(2), n(3) == 1, n(4), unhex(w[5]), n(6), n(7));
    let hi = hand::fill_slot_index(tier, l, o, xe, &xp, mode, av, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
    let he = hand::fill_slot_effort(tier, l, o, xe, &xp, mode, av, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
    let pi = sol::fill_slot_index(tier, l, o, xe, &xp, mode, av, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
    let pe = sol::fill_slot_effort(tier, l, o, xe, &xp, mode, av, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
    (target(m, hi, he.as_deref().map(str::as_bytes)), target(m, pi, pe.as_ref().map(|s| s.as_bytes())))
}
#[cfg(not(sp))]
fn slot(_: &[&str], _: &Models) -> (String, String) { ("wait".into(), "wait".into()) }

#[cfg(sp)]
fn preset(id: i64, m: &Models) -> (String, String) {
    let hr = hand::fill_preset_roles(id, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
    let pr = sol::fill_preset_roles(id, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
    let mut h = Vec::new();
    let mut p = Vec::new();
    for role in 0..9usize {
        let render = |r: &[i64], eff: &dyn Fn(i64) -> Option<Vec<u8>>| -> String {
            let n = r[4 * role + 1];
            let mut s = format!("{}:", r[4 * role]);
            if n == 0 {
                s.push('x');
            } else {
                let t: Vec<String> = (0..n).map(|k| target(m, r[4 * role + 2 + k as usize], eff(k).as_deref())).collect();
                s.push_str(&t.join("+"));
            }
            s
        };
        h.push(render(&hr, &|k| hand::fill_preset_effort(id, role as i64, k, &m.engines, &m.models, &m.modes, &m.words, &m.ends).map(String::into_bytes)));
        p.push(render(&pr, &|k| sol::fill_preset_effort(id, role as i64, k, &m.engines, &m.models, &m.modes, &m.words, &m.ends).map(String::into_bytes)));
    }
    (h.join(";"), p.join(";"))
}
#[cfg(not(sp))]
fn preset(_: i64, _: &Models) -> (String, String) { ("wait".into(), "wait".into()) }

fn rules(id: i64) -> (String, String) {
    let hr = hand::preset_rules(id);
    let pr = sol::preset_rules(id);
    let f = |r: &[i64], notes: &[u8]| format!("{},{},{},{},{}", r[0], r[1], r[2], r[3], hx(notes));
    (f(&hr, hand::preset_notes(id).as_bytes()), f(pr.as_slice(), sol::preset_notes(id)@SB@))
}

fn merge(w: &[&str]) -> (String, String) {
    let base = ids(w[1], ',');
    let (mut ts, mut ti, mut te, mut fs, mut fv, mut ss, mut sv) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    if w[2] != "-" {
        for layer in w[2].split(';') {
            let f: Vec<&str> = layer.split(':').collect();
            ts.push(f[0].parse::<i64>().unwrap());
            ti.extend(ids(f[1], '.'));
            te.push(ti.len() as i64);
            fs.push(f[2].parse::<i64>().unwrap());
            fv.push(f[3].parse::<i64>().unwrap());
            ss.push(f[4].parse::<i64>().unwrap());
            sv.push(f[5].parse::<i64>().unwrap());
        }
    }
    let j = |v: &[i64]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let h = hand::merge_role_slots(&base, &ts, &ti, &te, &fs, &fv, &ss, &sv);
    let p = sol::merge_role_slots(&iv(&base), &iv(&ts), &iv(&ti), &iv(&te), &iv(&fs), &iv(&fv), &iv(&ss), &iv(&sv));
    (j(&h), j(p.as_slice()))
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let n = |k: usize| -> i64 { w[k].parse().unwrap() };
    let (h, p) = match w[0] {
        "R" => ("S".to_string() + &hx(hand::role_id(n(1)).as_bytes()), "S".to_string() + &hx(sol::role_id(n(1))@SB@)),
        "I" => ("S".to_string() + &hx(hand::engine_id(n(1)).as_bytes()), "S".to_string() + &hx(sol::engine_id(n(1))@SB@)),
        "O" => ((hand::is_optional_role(n(1)) as i64).to_string(), (sol::is_optional_role(n(1)) as i64).to_string()),
        "A" => (hand::app_use(n(1)).to_string(), sol::app_use(n(1)).to_string()),
        "D" => (hand::role_default_mode(n(1)).to_string(), sol::role_default_mode(n(1)).to_string()),
        "T" => { let t = unhex(w[1]); (hand::tier_of(&t).to_string(), sol::tier_of(&t).to_string()) }
        "E" => {
            let e = efforts(w[2]);
            (opt(hand::pick_effort(n(1), &e).as_deref().map(str::as_bytes)), opt(sol::pick_effort(n(1), &e).as_ref().map(|s| s.as_bytes())))
        }
        "S" => slot(&w, &models(w[8])),
        "P" => {
            let (hp, pp) = preset(n(1), &models(w[2]));
            let (hr, pr) = rules(n(1));
            if hp == "wait" { ("wait".into(), "wait".into()) } else { (format!("{hp}|{hr}"), format!("{pp}|{pr}")) }
        }
        "G" => merge(&w),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const NAMES: [&str; 12] = ["gpt-5.5-codex", "claude-sonnet-5-5", "gemini-3-pro", "grok-5", "qwen3-coder-plus", "kimi-k2",
    "deepseek-v4", "glm-5", "o5-high", "llama-5-70b", "mistral-large-3", "command-r7"];
const TAILS: [&str; 6] = ["", "-preview", "-2026-11-01", "-latest", "-beta", "-exp"];
const WORDS: [&str; 7] = ["minimal", "low", "medium", "high", "xhigh", "max", "ultra-think"];

// n models with names that avoid every tier pattern except the last few (so the find walks the list), modes and
// effort lists of 0..`long` words
fn inputs(n: usize, long: usize) -> Models {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut m = Models { engines: vec![], models: vec![], modes: vec![], words: vec![], ends: vec![] };
    for i in 0..n {
        let r = xs(&mut s);
        m.engines.push((r % 10) as i64);
        let tier = if i + 3 >= n { ["-haiku", "", "-opus"][n - 1 - i] } else { "" };
        m.models.push(format!("{}{}{}-{i}", NAMES[(r >> 8) as usize % 12], TAILS[(r >> 16) as usize % 6], tier));
        m.modes.push(if i + 3 >= n { 15 } else { ((r >> 24) % 16) as i64 & 0b1011 });
        let k = (xs(&mut s) as usize) % (long + 1);
        for j in 0..k { m.words.push(format!("{}{}", WORDS[(j + i) % 7], if j >= 7 { j.to_string() } else { String::new() })); }
        m.ends.push(m.words.len() as i64);
    }
    m
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let long = if n >= 1000 { 64 } else { 8 };
    let m = inputs(n, long);
    // slot / preset calls per round: one call walks all n models, so L takes fewer calls but still enough to time
    let reps: usize = if n >= 1000 { 20 } else { 100 };
    let ms = &m;
    // the effort lane calls pickEffort once per model on that model's own effort list (0..`long` words)
    let lists: Vec<Vec<String>> = (0..n).map(|i| {
        let lo = if i == 0 { 0 } else { ms.ends[i - 1] as usize };
        ms.words[lo..ms.ends[i] as usize].to_vec()
    }).collect();
    let all = &lists;
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("tier_hand", Box::new(move || ms.models.iter().map(|x| hand::tier_of(black_box(x)) as u64).sum())),
        ("tier_pruv", Box::new(move || ms.models.iter().map(|x| sol::tier_of(black_box(x)) as u64).sum())),
        ("effort_hand", Box::new(|| all.iter().enumerate().map(|(k, e)| hand::pick_effort((k % 3) as i64, black_box(e)).map_or(0, |s| s.len() as u64)).sum())),
        ("effort_pruv", Box::new(|| all.iter().enumerate().map(|(k, e)| sol::pick_effort((k % 3) as i64, black_box(e)).map_or(0, |s| s.len() as u64)).sum())),
    ];
    sp_lanes(&mut lanes, ms, reps);
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let md = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{md},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

#[cfg(sp)]
fn sp_lanes<'a>(lanes: &mut Vec<(&str, Box<dyn Fn() -> u64 + 'a>)>, m: &'a Models, reps: usize) {
    lanes.push(("slot_hand", Box::new(move || (0..reps).map(|k| {
        let t = (k % 3) as i64;
        let i = hand::fill_slot_index(t, 2, true, -1, "", 2, 0, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
        let e = hand::fill_slot_effort(t, 2, true, -1, "", 2, 0, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
        i as u64 + e.map_or(0, |s| s.len() as u64)
    }).sum())));
    lanes.push(("slot_pruv", Box::new(move || (0..reps).map(|k| {
        let t = (k % 3) as i64;
        let i = sol::fill_slot_index(t, 2, true, -1, "", 2, 0, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
        let e = sol::fill_slot_effort(t, 2, true, -1, "", 2, 0, &m.engines, &m.models, &m.modes, &m.words, &m.ends);
        i as u64 + e.map_or(0, |s| s.len() as u64)
    }).sum())));
    lanes.push(("preset_hand", Box::new(move || (0..reps).map(|k| {
        hand::fill_preset_roles((k % 4) as i64, &m.engines, &m.models, &m.modes, &m.words, &m.ends).iter().map(|&x| x as u64).sum::<u64>()
    }).sum())));
    lanes.push(("preset_pruv", Box::new(move || (0..reps).map(|k| {
        sol::fill_preset_roles((k % 4) as i64, &m.engines, &m.models, &m.modes, &m.words, &m.ends).iter().map(|&x| x as u64).sum::<u64>()
    }).sum())));
}
#[cfg(not(sp))]
fn sp_lanes<'a>(_: &mut Vec<(&str, Box<dyn Fn() -> u64 + 'a>)>, _: &'a Models, _: usize) {}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
