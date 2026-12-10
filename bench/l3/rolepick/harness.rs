#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-ACW harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes;
// `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS of that
// process). The compiled Pruv module is @SOL@, the hand Rust @HAND@. The case lines carry integer codes; they are
// turned into each module's enums and records here (packets live only in the harness).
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
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" || h.is_empty() { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn opt(o: Option<&str>) -> String { match o { None => "N".into(), Some(s) => "S".to_string() + &hx(s) } }
fn efforts(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split('/').map(|w| unhex(&w[1..])).collect()
}
fn ids(h: &str, sep: char) -> Vec<i64> {
    if h == "-" || h.is_empty() { return Vec::new(); }
    h.split(sep).map(|x| x.parse().unwrap()).collect()
}

// one model as the case line carries it
#[derive(Clone)]
pub struct Raw { engine: i64, model: String, modes: i64, efforts: Vec<String> }
fn raws(h: &str) -> Vec<Raw> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|item| {
        let f: Vec<&str> = item.split(':').collect();
        Raw { engine: f[0].parse().unwrap(), model: unhex(f[1]), modes: f[2].parse().unwrap(), efforts: efforts(f[3]) }
    }).collect()
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        pub mod $name {
            use super::*;
            use super::$m as m;

            pub fn engine(e: i64) -> m::EngineId {
                use m::EngineId::*;
                match e { 0 => Codex, 1 => Claude, 2 => Agy, 3 => Grok, 4 => Opencode, 5 => Kiro, 6 => Qwen, 7 => Gemini, 8 => Copilot, 9 => Cursor, _ => panic!("engine {e}") }
            }
            fn engine_code(e: &m::EngineId) -> i64 {
                use m::EngineId::*;
                match e { Codex => 0, Claude => 1, Agy => 2, Grok => 3, Opencode => 4, Kiro => 5, Qwen => 6, Gemini => 7, Copilot => 8, Cursor => 9 }
            }
            pub fn mode(k: i64) -> m::WorkerMode {
                use m::WorkerMode::*;
                match k { 0 => Research, 1 => Generate, 2 => Write, 3 => Check, _ => panic!("mode {k}") }
            }
            fn mode_code(k: &m::WorkerMode) -> i64 {
                use m::WorkerMode::*;
                match k { Research => 0, Generate => 1, Write => 2, Check => 3 }
            }
            fn tier(k: i64) -> m::ModelTier {
                use m::ModelTier::*;
                match k { 0 => Cheap, 1 => Mid, 2 => Strong, _ => panic!("tier {k}") }
            }
            pub fn tier_code(k: &m::ModelTier) -> i64 {
                use m::ModelTier::*;
                match k { Cheap => 0, Mid => 1, Strong => 2 }
            }
            pub fn level(k: i64) -> Option<m::EffortLevel> {
                use m::EffortLevel::*;
                match k { -1 => None, 0 => Some(Low), 1 => Some(Medium), 2 => Some(High), _ => panic!("level {k}") }
            }
            fn use_code(u: &m::RoleUse) -> i64 {
                use m::RoleUse::*;
                match u { Delegate => 0, Main => 1, Off => 2 }
            }
            fn frequency_code(f: &m::Frequency) -> i64 {
                use m::Frequency::*;
                match f { Low => 0, Normal => 1, High => 2 }
            }
            pub fn preset(k: i64) -> m::PresetId {
                use m::PresetId::*;
                match k { 0 => Save, 1 => Balanced, 2 => Best, 3 => LairDev, _ => panic!("preset {k}") }
            }
            pub fn models(raw: &[Raw]) -> Vec<m::AvailableModel> {
                raw.iter().map(|r| m::AvailableModel {
                    engine: engine(r.engine), model: r.model.clone(), efforts: r.efforts.clone(),
                    modes: (0..4).filter(|k| (r.modes >> k) & 1 == 1).map(mode).collect(),
                }).collect()
            }
            fn target(t: &m::RoleTarget) -> String {
                format!("{},{},{}", engine_code(&t.engine), hx(&t.model), opt(t.effort.as_deref()))
            }
            fn slot(w: &[&str]) -> String {
                let n = |k: usize| -> i64 { w[k].parse().unwrap() };
                let slot = m::PresetSlot { tier: tier(n(1)), effort: level(n(2)), other_engine: n(3) == 1 };
                let example = if n(4) < 0 { None } else { Some(m::Example { engine: engine(n(4)), pattern: unhex(w[5]) }) };
                let avoid = if n(7) < 0 { None } else { Some(engine(n(7))) };
                let ms = models(&raws(w[8]));
                match m::fill_slot(slot, &example, mode(n(6)), &ms, avoid) { None => "N".into(), Some(t) => target(&t) }
            }
            fn filled(id: i64, raw: &str) -> String {
                let ms = models(&raws(raw));
                let roles = m::fill_preset(preset(id), &ms);
                let r: Vec<String> = roles.iter().map(|r| {
                    let t = match &r.targets { None => "x".to_string(), Some(ts) => ts.iter().map(target).collect::<Vec<_>>().join("+") };
                    format!("{}:{t}", use_code(&r.role_use))
                }).collect();
                let u = m::preset_rules(preset(id));
                format!("{}|{},{},{},{},{}", r.join(";"), frequency_code(&u.frequency), u.review_rounds, u.allow_write as i64,
                        u.main_applies as i64, hx(&u.notes))
            }
            fn list_field(state: &str, items: &str) -> m::ListField {
                match state { "0" => m::ListField::Inherit, "1" => m::ListField::Clear, _ => m::ListField::Set(ids(items, '.')) }
            }
            fn field(state: &str, v: &str) -> m::Field {
                match state { "0" => m::Field::Inherit, "1" => m::Field::Clear, _ => m::Field::Set(v.parse().unwrap()) }
            }
            pub fn layer(text: &str) -> m::Layer {
                let f: Vec<&str> = text.split(':').collect();
                m::Layer { targets: list_field(f[0], f[1]), first: field(f[2], f[3]), second: field(f[4], f[5]) }
            }
            fn merge(w: &[&str]) -> String {
                let base = ids(w[1], ',');
                let layers: Vec<m::Layer> = if w[2] == "-" { Vec::new() } else { w[2].split(';').map(layer).collect() };
                m::merge_role_slots(&base, &layers).iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
            }
            pub fn case(w: &[&str]) -> String {
                let n = |k: usize| -> i64 { w[k].parse().unwrap() };
                match w[0] {
                    "R" => "S".to_string() + &hx(m::role_id(m::role_at(n(1) as usize)).as_str()),
                    "I" => "S".to_string() + &hx(m::engine_id(engine(n(1))).as_str()),
                    "O" => (m::is_optional_role(m::role_at(n(1) as usize)) as i64).to_string(),
                    "A" => use_code(&m::app_use(m::role_at(n(1) as usize))).to_string(),
                    "D" => mode_code(&m::role_default_mode(m::role_at(n(1) as usize))).to_string(),
                    "T" => tier_code(&m::tier_of(&unhex(w[1]))).to_string(),
                    "E" => opt(m::pick_effort(level(n(1)), &efforts(w[2])).as_deref()),
                    "S" => slot(w),
                    "P" => filled(n(1), w[2]),
                    "G" => merge(w),
                    _ => panic!("bad case {w:?}"),
                }
            }

            // ---------------------------------------------------------------- perf inputs (built once, outside the timed loops)
            pub struct Inputs { models: Vec<m::AvailableModel>, base: Vec<i64>, layers: Vec<m::Layer>, reps: usize }
            pub fn inputs(n: usize) -> Inputs {
                let long = if n >= 1000 { 64 } else { 8 };
                let ms = models(&super::perf_models(n, long));
                // layers: old slot fields, with a targets replacement every 16th layer
                let layers: Vec<m::Layer> = (0..n).map(|i| m::Layer {
                    targets: if i % 16 == 7 { m::ListField::Set((0..(i % 5) as i64).collect()) } else if i % 41 == 40 { m::ListField::Clear } else { m::ListField::Inherit },
                    first: if i % 3 == 0 { m::Field::Set(i as i64) } else { m::Field::Inherit },
                    second: if i % 5 == 0 { m::Field::Clear } else if i % 7 == 0 { m::Field::Set(i as i64) } else { m::Field::Inherit },
                }).collect();
                Inputs { models: ms, base: vec![1, 2, 3], layers, reps: if n >= 1000 { 20 } else { 100 } }
            }
            pub fn tier_lane(x: &Inputs) -> u64 {
                x.models.iter().map(|a| tier_code(&m::tier_of(black_box(&a.model))) as u64).sum()
            }
            // pickEffort once per model on that model's own effort list (0..`long` words)
            pub fn effort_lane(x: &Inputs) -> u64 {
                x.models.iter().enumerate().map(|(k, a)| m::pick_effort(level((k % 3) as i64), black_box(&a.efforts)).map_or(0, |s| s.len() as u64)).sum()
            }
            pub fn slot_lane(x: &Inputs) -> u64 {
                (0..x.reps).map(|k| {
                    let slot = m::PresetSlot { tier: tier((k % 3) as i64), effort: level(2), other_engine: true };
                    m::fill_slot(slot, &None, mode(2), black_box(&x.models), Some(engine(0)))
                        .map_or(0, |t| (engine_code(&t.engine) as u64) + t.model.len() as u64 + t.effort.map_or(0, |e| e.len() as u64))
                }).sum()
            }
            pub fn preset_lane(x: &Inputs) -> u64 {
                (0..x.reps).map(|k| {
                    m::fill_preset(preset((k % 4) as i64), black_box(&x.models)).iter()
                        .map(|r| use_code(&r.role_use) as u64 + r.targets.as_ref().map_or(0, |ts| ts.iter().map(|t| t.model.len() as u64).sum()))
                        .sum::<u64>()
                }).sum()
            }
            pub fn merge_lane(x: &Inputs) -> u64 {
                (0..x.reps).map(|_| m::merge_role_slots(black_box(&x.base), black_box(&x.layers)).iter().map(|&v| v as u64 + 1).sum::<u64>()).sum()
            }
        }
    };
}
lane!(h, hand);
lane!(p, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", h::case(&w), p::case(&w))
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const NAMES: [&str; 12] = ["gpt-5.5-codex", "claude-sonnet-5-5", "gemini-3-pro", "grok-5", "qwen3-coder-plus", "kimi-k2",
    "deepseek-v4", "glm-5", "o5-high", "llama-5-70b", "mistral-large-3", "command-r7"];
const TAILS: [&str; 6] = ["", "-preview", "-2026-11-01", "-latest", "-beta", "-exp"];
const WORDS: [&str; 7] = ["minimal", "low", "medium", "high", "xhigh", "max", "ultra-think"];

// n models with names that avoid every tier pattern except the last few (so the find walks the list), modes and
// effort lists of 0..`long` words
fn perf_models(n: usize, long: usize) -> Vec<Raw> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|i| {
        let r = xs(&mut s);
        let tier = if i + 3 >= n { ["-haiku", "", "-opus"][n - 1 - i] } else { "" };
        let model = format!("{}{}{}-{i}", NAMES[(r >> 8) as usize % 12], TAILS[(r >> 16) as usize % 6], tier);
        let modes = if i + 3 >= n { 15 } else { ((r >> 24) % 16) as i64 & 0b1011 };
        let k = (xs(&mut s) as usize) % (long + 1);
        let efforts = (0..k).map(|j| format!("{}{}", WORDS[(j + i) % 7], if j >= 7 { j.to_string() } else { String::new() })).collect();
        Raw { engine: (r % 10) as i64, model, modes, efforts }
    }).collect()
}

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

fn lanes<'a>(hx: &'a h::Inputs, px: &'a p::Inputs) -> Vec<Lane<'a>> {
    vec![
        ("tier_hand", Box::new(move || h::tier_lane(hx))), ("tier_pruv", Box::new(move || p::tier_lane(px))),
        ("effort_hand", Box::new(move || h::effort_lane(hx))), ("effort_pruv", Box::new(move || p::effort_lane(px))),
        ("slot_hand", Box::new(move || h::slot_lane(hx))), ("slot_pruv", Box::new(move || p::slot_lane(px))),
        ("preset_hand", Box::new(move || h::preset_lane(hx))), ("preset_pruv", Box::new(move || p::preset_lane(px))),
        ("merge_hand", Box::new(move || h::merge_lane(hx))), ("merge_pruv", Box::new(move || p::merge_lane(px))),
    ]
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (hx, px) = (h::inputs(n), p::inputs(n));
    let all = lanes(&hx, &px);
    for pair in all.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64; 2];
        let mut sums = [0u64; 2];
        for j in 0..2 { black_box((pair[j].1)()); }
        for round in 0..rounds {
            for k in 0..2 {
                let j = (round + k) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, s) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{s}}}");
        }
    }
}

fn mem(n: usize, lane: &str) {
    // only the inputs of the lane's own side are built, so the process max RSS is that side's
    let side_hand = lane.ends_with("_hand");
    let hx = h::inputs(if side_hand { n } else { 0 });
    let px = p::inputs(if side_hand { 0 } else { n });
    let all = lanes(&hx, &px);
    let run = &all.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
