#![allow(dead_code, unused_imports)]
// LMAP-EL harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/{form,outfolder}.rs. A Pruv `String` result is a std String on
// rs/rust and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl).
// The host steps of prepareOutputFolder (realpath, sound, mkdir, reading the previous folder) run here on the case's fs
// world, the same world judge.mjs gives the TS; the decisions are the module's.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/outfolder.rs"] pub mod outfolder;
}
use hand::outfolder as hd;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::{HashMap, HashSet};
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

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

// Verdict and stage codes (root.pruv / hand consts).
const GO: i64 = 0;
const SKIP: i64 = 1;
const PROBLEM: i64 = 2;
const MISSING: i64 = 3;
const PATH: i64 = 4;
const ASK: i64 = 5;
const STAGE_CHAT_ROOT: i64 = 0;
const STAGE_BASE: i64 = 1;
const STAGE_PARENT: i64 = 2;
const STAGE_FOLDER: i64 = 3;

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
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let n = |i: usize| w[i].parse::<i64>().unwrap();
        match w[0] {
            "A" => tf($m::applies(flag(w[1]), &unhex(w[2]), n(3), n(4), flag(w[5]), flag(w[6]), flag(w[7]), flag(w[8]))),
            "O" => dig(text($m::output_folder_path(&unhex(w[1]), &unhex(w[2]), &unhex(w[3]))).as_bytes()),
            "I" => tf($m::within_path(&unhex(w[1]), &unhex(w[2]))),
            "S" => {
                let (o, t) = (unhex(w[1]), unhex(w[2]));
                let code = $m::save_root_scope(&o, &t, &unhex(w[3]));
                if code == 0 { "N".to_string() } else { format!("S{}", dig(text($m::scope_path(code, &o, &t)).as_bytes())) }
            }
            "R" => {
                let (folders, out) = (hex_list(w[2]), unhex(w[3]));
                if !flag(w[1]) || !$m::run_folders_some(&folders, &out) { "U".to_string() }
                else { list(&$m::run_folders(&folders, &out)) }
            }
            "V" => {
                let turns = hex_list(w[1]);
                let k = $m::previous_output_index(&turns);
                if k < 0 { "N".to_string() } else { dig(turns[k as usize].as_bytes()) }
            }
            "D" => {
                let turns = hex_list(w[1]);
                let k = $m::previous_output_index(&turns);
                let prev = if k < 0 { String::new() } else { turns[k as usize].clone() };
                let (sid, at, proj, target) = (unhex(w[2]), unhex(w[3]), unhex(w[4]), unhex(w[5]));
                dig(if $m::delegation_base_own(&prev, &sid, &at, &target) { prev.as_bytes() } else { proj.as_bytes() })
            }
            "P" => {
                let (rk, rv) = (hex_list(w[15]), hex_list(w[16]));
                let world = World { real: rk.into_iter().zip(rv).collect(), sound: hex_list(w[17]).into_iter().collect(),
                                    mkfail: hex_list(w[18]).into_iter().collect() };
                let (ws, oroot) = (unhex(w[4]), unhex(w[6]));
                let has_or = flag(w[5]);
                let (data, proj, origin, extras) = (unhex(w[7]), unhex(w[8]), unhex(w[9]), hex_list(w[10]));
                let (sid, at, turns, chat) = (unhex(w[11]), unhex(w[12]), hex_list(w[13]), flag(w[14]));
                prepare!($m, world, flag(w[1]), n(2), n(3), ws, has_or, oroot, data, proj, origin, extras, sid, at, turns, chat)
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// prepareOutputFolder: the host steps between the module's verdicts.
macro_rules! prepare {
    ($m:ident, $world:expr, $off:expr, $mode:expr, $engine:expr, $ws:expr, $has_or:expr, $oroot:expr, $data:expr,
     $proj:expr, $origin:expr, $extras:expr, $sid:expr, $at:expr, $turns:expr, $chat:expr) => {{
        let world = &$world;
        let out = |v: i64, path: &str| -> String {
            match v {
                SKIP => "S".into(),
                MISSING => format!("M{}", dig($oroot.as_bytes())),
                PATH => format!("D{}", dig(path.as_bytes())),
                _ => "P".into(),
            }
        };
        (|| -> String {
            if !$m::applies($off, &$ws, $mode, $engine, false, false, false, false) { return "S".into(); }
            let (real_root, real_project) = (world.real(&$ws), world.real(&$proj));
            let mut v = $m::root_verdict(&real_root, &real_project, -1);
            if v == ASK { v = $m::prepare_verdict(STAGE_CHAT_ROOT, false, $chat, ""); }
            if v != GO { return out(v, ""); }
            let base = if $has_or { $oroot.clone() } else { $ws.clone() };
            let oroot_arg = if $has_or { $oroot.clone() } else { String::new() };
            let expected = text($m::output_folder_path(&base, &$sid, &$at));
            let k = $m::previous_output_index(&$turns);
            let previous = if k < 0 { String::new() } else { $turns[k as usize].clone() };
            let keep = $m::keep_previous(&previous, &expected, world.sound(&previous));
            let v = $m::prepare_verdict(STAGE_BASE, keep, world.sound(&base), &oroot_arg);
            if v != GO { return out(v, ""); }
            let expected_real = if keep { world.real(&previous) }
                                else { text($m::output_folder_path(&world.real(&base), &$sid, &$at)) };
            let origin_real = if $origin.is_empty() { String::new() } else { world.real(&$origin) };
            let extras_real: Vec<String> = $extras.iter().map(|e: &String| world.real(e)).collect();
            let v = $m::overlap_verdict(&expected_real, &world.real(&$data), &real_project, &origin_real, &extras_real, keep);
            if v == PATH { return out(v, &previous); }
            if v != GO { return out(v, ""); }
            let parent = text($m::scope_path(1, &base, ""));
            if world.mkfail.contains(&parent) { return "P".into(); }
            let v = $m::prepare_verdict(STAGE_PARENT, false, world.sound(&parent), "");
            if v != GO { return out(v, ""); }
            if world.mkfail.contains(&expected) { return "P".into(); }
            out($m::prepare_verdict(STAGE_FOLDER, false, world.sound(&expected), ""), &expected)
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

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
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
    let m = median(times);
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
        m as f64 / n as f64);
}

macro_rules! lanes {
    ($name:expr, $n:expr, $rounds:expr, |$m:ident| $body:expr) => {{
        { use hd as $m; time(&format!("{}_hand", $name), $n, $rounds, &|| $body); }
        { use sol as $m; time(&format!("{}_pruv", $name), $n, $rounds, &|| $body); }
    }};
}

fn perf(rounds: usize, cell: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    match cell {
        "ofp" => {
            let n = 100_000;
            let xs: Vec<(String, String, String)> = (0..n).map(|_| {
                let r = next();
                (perf_path(&mut next, 120), format!("{:016x}-{}", r, word(r, 8)), format!("2026-12-{:02}T01:02:03.000Z", r % 28 + 1))
            }).collect();
            lanes!("output_folder_path", n, rounds, |m| xs.iter()
                .map(|(a, b, c)| text(m::output_folder_path(black_box(a), black_box(b), black_box(c))).len() as u64).sum());
        }
        "verdict" => {
            let n = 100_000;
            let xs: Vec<(i64, bool, bool, String)> = (0..n).map(|_| {
                let r = next();
                ((r % 5) as i64, r & 32 != 0, r & 64 != 0, if r & 128 != 0 { String::from("/ext") } else { String::new() })
            }).collect();
            lanes!("prepare_verdict", n, rounds, |m| xs.iter()
                .map(|(s, k, f, o)| m::prepare_verdict(black_box(*s), *k, *f, black_box(o)) as u64).sum());
        }
        "prev_m" | "prev_l" => {
            let n = if cell == "prev_m" { 1_000 } else { 10_000 };
            let sessions: Vec<Vec<String>> = (0..n).map(|_| (0..200).map(|_| {
                let r = next();
                if r % 3 == 0 { format!("/w/Lair Outputs/2026-12-05 {}", word(r, 8)) } else { String::new() }
            }).collect()).collect();
            lanes!("previous_output_index", n, rounds, |m| sessions.iter()
                .map(|t| m::previous_output_index(black_box(t)) as u64).sum());
        }
        "deleg" => {
            let n = 100_000;
            let xs: Vec<(String, String, String, String)> = (0..n).map(|_| {
                let r = next();
                let sid = format!("{:016x}", r);
                let at = String::from("2026-12-05T01:02:03.000Z");
                let prev = format!("{}/Lair Outputs/2026-12-05 {}", perf_path(&mut next, 120), &sid[..8]);
                let target = match r % 3 { 0 => format!("{prev}/sub/{}", word(r, 10)), 1 => prev.clone(), _ => perf_path(&mut next, 200) };
                (prev, sid, at, target)
            }).collect();
            lanes!("delegation_base_own", n, rounds, |m| xs.iter()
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
            for line in text.lines() {
                out.push_str(&case!(hd, line));
                out.push('\t');
                out.push_str(&case!(sol, line));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
