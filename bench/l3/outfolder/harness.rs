#![allow(dead_code, unused_imports)]
// LMAP-EL harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <lane>` times one lane.
// The compiled Pruv module is @SOL@, the hand Rust hand/{form,outfolder}.rs. A Pruv `String` result is a std String on
// rs/rust and a PruvText on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl).
// The host steps of prepareOutputFolder (realpath, sound, mkdir, reading the previous folder) run here on the case's fs
// world, the same world judge.mjs gives the TS; the decisions are the module's. Cases carry engine and mode numbers
// (judge.mjs ENGINES / MODES); the host turns them into the enums, an unknown engine into None and an unknown mode into
// a mode other than Execute. An empty optional text runs twice, as None and as Some(""): both must answer the same.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/outfolder.rs"] pub mod outfolder;
}

// The hand takes Option<&str>; both lanes are called with the same owned values.
mod hand_lane {
    pub use super::hand::outfolder::*;
    use super::hand::outfolder as h;
    pub fn applies(off: bool, workspace: &Option<String>, mode: RequestMode, engine: Option<Engine>, temporary: bool,
                   terminal: bool, assistant: bool, participant: bool) -> bool {
        h::applies(off, workspace.as_deref(), mode, engine, temporary, terminal, assistant, participant)
    }
    pub fn save_root_scope(output_root: &Option<String>, worktree_root: &Option<String>, path: &str) -> Option<RootScope> {
        h::save_root_scope(output_root.as_deref(), worktree_root.as_deref(), path)
    }
    pub fn keep_previous(previous: &Option<String>, expected: &str, sound: bool) -> bool {
        h::keep_previous(previous.as_deref(), expected, sound)
    }
    pub fn prepare_verdict(stage: Stage, keep: bool, flag: bool, output_root: &Option<String>) -> Verdict {
        h::prepare_verdict(stage, keep, flag, output_root.as_deref())
    }
    pub fn overlap_verdict(expected_real: &str, real_data: &str, real_project: &str, real_origin: &Option<String>,
                           real_extras: &Vec<String>, keep: bool) -> Verdict {
        h::overlap_verdict(expected_real, real_data, real_project, real_origin.as_deref(), real_extras, keep)
    }
    pub fn run_folders(folders: &Vec<String>, output: &Option<String>) -> Option<Vec<String>> {
        h::run_folders(folders, output.as_deref())
    }
    pub fn delegation_base_own(previous: &Option<String>, session_id: &str, created_at: &str, target: &str) -> bool {
        h::delegation_base_own(previous.as_deref(), session_id, created_at, target)
    }
}
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::{HashMap, HashSet};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grew(size: usize) {
    let live = LIVE.fetch_add(size as u64, Ordering::Relaxed) + size as u64;
    PEAK.fetch_max(live, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grew(l.size()); System.alloc(l) }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grew(l.size());
        System.alloc_zeroed(l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grew(size);
        System.realloc(p, l, size)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

// A text as the judge prints it: hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}
fn hex_list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn list(xs: &[String]) -> String {
    let s: Vec<String> = xs.iter().map(|x| format!("k{}", dig(x.as_bytes()))).collect();
    if s.is_empty() { "-".into() } else { s.join(",") }
}
fn flag(w: &str) -> bool { w == "1" }
// An optional text: '' is None, or Some("") on the second run.
fn opt(s: String, empty_some: bool) -> Option<String> { if s.is_empty() && !empty_some { None } else { Some(s) } }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).into() }

// The fs world of a P case (judge.mjs setWorld): real(p) the mapped path (last entry wins) or p; sound = membership;
// mkdir fails (EACCES) for the listed paths.
struct World { real: HashMap<String, String>, sound: HashSet<String>, mkfail: HashSet<String> }
impl World {
    fn real(&self, p: &str) -> String { self.real.get(p).cloned().unwrap_or_else(|| p.to_string()) }
    fn sound(&self, p: &str) -> bool { self.sound.contains(p) }
}

// One case on one lane. Forms (judge.mjs prints the same; a text is hex or `-`, a list `-` or `k<hex>` items by `,`):
// A <off> <ws> <mode> <engine> <temp> <term> <assist> <part>      applies: T / F
// O <root> <sid> <at>                                            outputFolderPath: dig
// I <a> <b>                                                      withinPath(a, b, true): T / F
// S <outputRoot> <worktreeRoot> <path>                           saveRootScope: N or S<scope dig>
// R <has> <folders> <out>                                        runFoldersOf: U (undefined) or list
// V <turns>                                                      previousOutputFolder: N or dig
// D <turns> <sid> <at> <project> <target>                        delegationBase: dig
// P <off> <mode> <engine> <ws> <hor> <oroot> <data> <proj> <origin> <extras> <sid> <at> <turns> <chat> <rk> <rv>
//   <sound> <mkfail>                                             prepareOutputFolder: S / P / M<outputRoot dig> / D<path dig>
macro_rules! engine {
    ($m:ident, $code:expr) => {
        match $code {
            1 => Some($m::Engine::Claude), 2 => Some($m::Engine::Codex), 3 => Some($m::Engine::Agy),
            4 => Some($m::Engine::Qwen), 5 => Some($m::Engine::Opencode), 6 => Some($m::Engine::Grok),
            7 => Some($m::Engine::Kiro), 9 => Some($m::Engine::Gemini), 10 => Some($m::Engine::Copilot),
            11 => Some($m::Engine::Cursor), _ => None,
        }
    };
}
macro_rules! mode {
    ($m:ident, $code:expr) => {
        match $code { 1 => $m::RequestMode::Plan, 2 => $m::RequestMode::Execute, _ => $m::RequestMode::Research }
    };
}

macro_rules! case {
    ($m:ident, $line:expr, $es:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let n = |i: usize| w[i].parse::<i64>().unwrap();
        let es: bool = $es;
        match w[0] {
            "A" => tf($m::applies(flag(w[1]), &opt(unhex(w[2]), es), mode!($m, n(3)), engine!($m, n(4)), flag(w[5]),
                                  flag(w[6]), flag(w[7]), flag(w[8]))),
            "O" => dig(text($m::output_folder_path(&unhex(w[1]), &unhex(w[2]), &unhex(w[3]))).as_bytes()),
            "I" => tf($m::within_path(&unhex(w[1]), &unhex(w[2]))),
            "S" => {
                let (o, t) = (unhex(w[1]), unhex(w[2]));
                match $m::save_root_scope(&opt(o.clone(), es), &opt(t.clone(), es), &unhex(w[3])) {
                    None => "N".to_string(),
                    Some(scope) => {
                        let root = match scope { $m::RootScope::Output => &o, $m::RootScope::Worktree => &t };
                        format!("S{}", dig(text($m::scope_path(scope, root)).as_bytes()))
                    }
                }
            }
            "R" => {
                let (folders, out) = (hex_list(w[2]), opt(unhex(w[3]), es));
                match if flag(w[1]) { $m::run_folders(&folders, &out) } else { None } {
                    None => "U".to_string(),
                    Some(all) => list(&all.into_iter().map(text).collect::<Vec<String>>()),
                }
            }
            "V" => {
                let turns = hex_list(w[1]);
                match $m::previous_output_index(&turns) {
                    None => "N".to_string(),
                    Some(k) => dig(turns[k].as_bytes()),
                }
            }
            "D" => {
                let turns = hex_list(w[1]);
                let prev = match $m::previous_output_index(&turns) {
                    Some(k) => Some(turns[k].clone()),
                    None => opt(String::new(), es),
                };
                let (sid, at, proj, target) = (unhex(w[2]), unhex(w[3]), unhex(w[4]), unhex(w[5]));
                let own = $m::delegation_base_own(&prev, &sid, &at, &target);
                dig(match &prev { Some(p) if own => p.as_bytes(), _ => proj.as_bytes() })
            }
            "P" => {
                let (rk, rv) = (hex_list(w[15]), hex_list(w[16]));
                let world = World { real: rk.into_iter().zip(rv).collect(), sound: hex_list(w[17]).into_iter().collect(),
                                    mkfail: hex_list(w[18]).into_iter().collect() };
                let (ws, oroot) = (unhex(w[4]), unhex(w[6]));
                let has_or = flag(w[5]);
                let (data, proj, origin, extras) = (unhex(w[7]), unhex(w[8]), unhex(w[9]), hex_list(w[10]));
                let (sid, at, turns, chat) = (unhex(w[11]), unhex(w[12]), hex_list(w[13]), flag(w[14]));
                prepare!($m, world, es, flag(w[1]), n(2), n(3), ws, has_or, oroot, data, proj, origin, extras, sid, at,
                         turns, chat)
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// prepareOutputFolder: the host steps between the module's verdicts.
macro_rules! prepare {
    ($m:ident, $world:expr, $es:expr, $off:expr, $mode:expr, $engine:expr, $ws:expr, $has_or:expr, $oroot:expr,
     $data:expr, $proj:expr, $origin:expr, $extras:expr, $sid:expr, $at:expr, $turns:expr, $chat:expr) => {{
        let world = &$world;
        let es: bool = $es;
        let out = |v: $m::Verdict, path: &str| -> String {
            match v {
                $m::Verdict::Skip => "S".into(),
                $m::Verdict::Missing => format!("M{}", dig($oroot.as_bytes())),
                $m::Verdict::Path => format!("D{}", dig(path.as_bytes())),
                _ => "P".into(),
            }
        };
        (|| -> String {
            let none = opt(String::new(), es);
            if !$m::applies($off, &opt($ws.clone(), es), mode!($m, $mode), engine!($m, $engine), false, false, false,
                            false) {
                return "S".into();
            }
            let (real_root, real_project) = (world.real(&$ws), world.real(&$proj));
            let mut v = $m::root_verdict(&real_root, &real_project, None);
            if matches!(v, $m::Verdict::Ask) { v = $m::prepare_verdict($m::Stage::ChatRoot, false, $chat, &none); }
            if !matches!(v, $m::Verdict::Go) { return out(v, ""); }
            let base = if $has_or { $oroot.clone() } else { $ws.clone() };
            let oroot_arg = if $has_or { Some($oroot.clone()) } else { none.clone() };
            let expected = text($m::output_folder_path(&base, &$sid, &$at));
            let previous = match $m::previous_output_index(&$turns) {
                Some(k) => Some($turns[k].clone()),
                None => none.clone(),
            };
            let previous_text = previous.clone().unwrap_or_default();
            let keep = $m::keep_previous(&previous, &expected, world.sound(&previous_text));
            let v = $m::prepare_verdict($m::Stage::Base, keep, world.sound(&base), &oroot_arg);
            if !matches!(v, $m::Verdict::Go) { return out(v, ""); }
            let expected_real = if keep { world.real(&previous_text) }
                                else { text($m::output_folder_path(&world.real(&base), &$sid, &$at)) };
            let origin_real = if $origin.is_empty() { none.clone() } else { Some(world.real(&$origin)) };
            let extras_real: Vec<String> = $extras.iter().map(|e: &String| world.real(e)).collect();
            let v = $m::overlap_verdict(&expected_real, &world.real(&$data), &real_project, &origin_real, &extras_real, keep);
            if matches!(v, $m::Verdict::Path) { return out(v, &previous_text); }
            if !matches!(v, $m::Verdict::Go) { return out(v, ""); }
            let parent = text($m::scope_path($m::RootScope::Output, &base));
            let caught = || out($m::prepare_verdict($m::Stage::Caught, false, false, &none), "");
            if world.mkfail.contains(&parent) { return caught(); }
            let v = $m::prepare_verdict($m::Stage::Parent, false, world.sound(&parent), &none);
            if !matches!(v, $m::Verdict::Go) { return out(v, ""); }
            if world.mkfail.contains(&expected) { return caught(); }
            out($m::prepare_verdict($m::Stage::Folder, false, world.sound(&expected), &none), &expected)
        })()
    }};
}

// Perf cells (brief): output_folder_path L 100,000; prepare_verdict L 100,000; previous_output_index M 1,000 / L 10,000
// sessions x 200 turns; delegation_base_own L 100,000 paths <= 200 bytes. Deterministic inputs.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }
fn word(r: u64, len: u64) -> String { (0..len).map(|i| (b'a' + ((r >> (i % 20 * 3)) % 26) as u8) as char).collect() }
fn perf_path(next: &mut impl FnMut() -> u64, max: usize) -> String {
    let mut p = String::from("/Users/me");
    while p.len() < max - 20 {
        let r = next();
        if r % 5 == 0 { break; }
        p.push('/');
        p.push_str(&word(r, 3 + r % 12));
    }
    p
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let (mut sum, mut allocs, mut peak) = (0, 0, 0);
    for _ in 0..rounds {
        let before = ALLOCS.load(Ordering::Relaxed);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let t = Instant::now();
        sum = black_box(f());
        times.push(t.elapsed().as_nanos());
        allocs = ALLOCS.load(Ordering::Relaxed) - before;
        peak = peak.max(PEAK.load(Ordering::Relaxed) - base);
    }
    let m = median(times);
    println!("{{\"median_ns\":{m},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}");
}

macro_rules! lanes {
    ($lane:expr, $rounds:expr, |$m:ident| $body:expr) => {{
        match $lane {
            "hand" => { use hand_lane as $m; time($rounds, &|| $body); }
            "pruv" => { use sol as $m; time($rounds, &|| $body); }
            other => panic!("bad lane {other}"),
        }
    }};
}

fn perf(rounds: usize, cell: &str, lane: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    match cell {
        "ofp" => {
            let n = 100_000;
            let xs: Vec<(String, String, String)> = (0..n).map(|_| {
                let r = next();
                (perf_path(&mut next, 120), format!("{:016x}-{}", r, word(r, 8)), format!("2026-12-{:02}T01:02:03.000Z", r % 28 + 1))
            }).collect();
            lanes!(lane, rounds, |m| xs.iter()
                .map(|(a, b, c)| text(m::output_folder_path(black_box(a), black_box(b), black_box(c))).len() as u64).sum());
        }
        "verdict" => {
            let n = 100_000;
            let xs: Vec<(u64, bool, bool, Option<String>)> = (0..n).map(|_| {
                let r = next();
                (r % 5, r & 32 != 0, r & 64 != 0, if r & 128 != 0 { Some(String::from("/ext")) } else { None })
            }).collect();
            lanes!(lane, rounds, |m| xs.iter()
                .map(|(s, k, f, o)| {
                    let stage = match *s {
                        0 => m::Stage::ChatRoot, 1 => m::Stage::Base, 2 => m::Stage::Parent, 3 => m::Stage::Folder,
                        _ => m::Stage::Caught,
                    };
                    m::prepare_verdict(black_box(stage), *k, *f, black_box(o)) as u64
                }).sum());
        }
        "prev_m" | "prev_l" => {
            let n = if cell == "prev_m" { 1_000 } else { 10_000 };
            let sessions: Vec<Vec<String>> = (0..n).map(|_| (0..200).map(|_| {
                let r = next();
                if r % 3 == 0 { format!("/w/Lair Outputs/2026-12-05 {}", word(r, 8)) } else { String::new() }
            }).collect()).collect();
            lanes!(lane, rounds, |m| sessions.iter()
                .map(|t| m::previous_output_index(black_box(t)).map_or(u64::from(u32::MAX), |k| k as u64)).sum());
        }
        "deleg" => {
            let n = 100_000;
            let xs: Vec<(Option<String>, String, String, String)> = (0..n).map(|_| {
                let r = next();
                let sid = format!("{:016x}", r);
                let at = String::from("2026-12-05T01:02:03.000Z");
                let prev = format!("{}/Lair Outputs/2026-12-05 {}", perf_path(&mut next, 120), &sid[..8]);
                let target = match r % 3 { 0 => format!("{prev}/sub/{}", word(r, 10)), 1 => prev.clone(), _ => perf_path(&mut next, 200) };
                (Some(prev), sid, at, target)
            }).collect();
            lanes!(lane, rounds, |m| xs.iter()
                .map(|(p, s, a, t)| m::delegation_base_own(black_box(p), black_box(s), black_box(a), black_box(t)) as u64).sum());
        }
        _ => panic!("bad cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            let both = |a: String, b: String| if a == b { a } else { format!("{a} != Some(\"\") {b}") };
            for line in text.lines() {
                out.push_str(&both(case!(hand_lane, line, false), case!(hand_lane, line, true)));
                out.push('\t');
                out.push_str(&both(case!(sol, line, false), case!(sol, line, true)));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <lane>"),
    }
}
