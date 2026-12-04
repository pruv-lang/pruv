#![allow(dead_code, unused_imports)]
// LMAP-CB harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <servers> <values>` times both
// lanes, hand and Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods.
// A `Vec<i64>` result is a `Vec<i64>` on rs/rust and a `PruvOwned<i64>` on rs/llvm, a `String` result a `String` /
// `PruvOwned<u8>`, so run.py fills the OUTIMPL slot with the llvm result impls. `&Vec<..>` passes as both params.
// Line formats (texts hex UTF-8, `-` the empty text):
//   C   E <is_string> <value>   L <has_last> <status> <has_mode> <mode>
//   U <engine> <has project> <project> <servers>
//   S <has session> <temporary> <is_string> <value> <has project> <project> <servers>
//   servers: `-` or `<enabled>:<10 engine flags 0|1>:<scope all>:<scope project>` joined by `/`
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

// lane results as slices
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
trait Text { fn utf8(&self) -> &[u8]; }
impl Text for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// the server columns; `flags[i]` the 10 engine flags of server i (the host's `server.engines` record)
struct Servers { enabled: Vec<i64>, flags: Vec<Vec<i64>>, all: Vec<i64>, project: Vec<String> }
fn servers(t: &str) -> Servers {
    let mut s = Servers { enabled: Vec::new(), flags: Vec::new(), all: Vec::new(), project: Vec::new() };
    if t == "-" { return s; }
    for item in t.split('/') {
        let f: Vec<&str> = item.split(':').collect();
        s.enabled.push(f[0].parse().unwrap());
        s.flags.push(f[1].bytes().map(|b| (b == b'1') as i64).collect());
        s.all.push(f[2].parse().unwrap());
        s.project.push(unhex(f[3]));
    }
    s
}
// host read of `server.engines[engine]` (LG-16); an id outside the table (a retired one) reads as off
fn engine_on(s: &Servers, engine: i64) -> Vec<i64> {
    s.flags.iter().map(|f| if engine >= 0 && (engine as usize) < f.len() { f[engine as usize] } else { 0 }).collect()
}
fn picked(r: &[i64]) -> String {
    format!("{}|{}", r.len(), r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => {
                let ids: Vec<String> = (0..$m::engine_count()).map(|k| String::from_utf8($m::engine_id(k).utf8().to_vec()).unwrap()).collect();
                let retired: Vec<String> = Vec::new();
                assert_eq!($m::retired_engine_count(), 0);
                format!("{}|{}", ids.join(","), retired.join(","))
            }
            "E" => {
                let is = t.flag();
                let v = unhex(t.next());
                format!("{},{}", $m::engine_id_of(is, &v), ($m::retired_index(is, &v) >= 0) as i64)
            }
            "U" => {
                let engine = t.int();
                let hp = t.flag();
                let project = unhex(t.next());
                let s = servers(t.next());
                let on = engine_on(&s, engine);
                picked($m::usable_mcp_servers(&s.enabled, &on, &s.all, &s.project, engine, hp, &project).ints())
            }
            "S" => {
                let (has, temporary, is) = (t.flag(), t.flag(), t.flag());
                let v = unhex(t.next());
                let hp = t.flag();
                let project = unhex(t.next());
                let s = servers(t.next());
                let on = engine_on(&s, $m::engine_id_of(is, &v));
                picked($m::session_mcp_servers_of(&s.enabled, &on, &s.all, &s.project, has, temporary, is, &v, hp, &project).ints())
            }
            "L" => {
                let hl = t.flag();
                let status = unhex(t.next());
                let hm = t.flag();
                let mode = unhex(t.next());
                ($m::session_mcp_locked(hl, &status, hm, &mode) as i64).to_string()
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` servers, mixed: about 3/4 enabled, the grok slot on for 5/6, every 3rd all-scope, the rest across 8 projects
fn perf_servers(n: usize) -> (Vec<i64>, Vec<i64>, Vec<i64>, Vec<String>) {
    let enabled = (0..n).map(|k| (k % 4 != 3) as i64).collect();
    let on = (0..n).map(|k| (k % 6 != 5) as i64).collect();
    let all = (0..n).map(|k| (k % 3 == 0) as i64).collect();
    let project = (0..n).map(|k| format!("proj-{:04}", k % 8)).collect();
    (enabled, on, all, project)
}
// `n` engine values: every id, unknown ids, case and prefix near misses, ''
fn perf_values(n: usize) -> Vec<String> {
    let pool = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "Codex",
                "gpt", "cursor-agent", "", "geminI", "claude-code"];
    (0..n).map(|k| pool[(k * 7) % pool.len()].to_string()).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $kind:expr, $sv:expr, $vals:expr, $reps:expr) => {{
        let sv: &'static (Vec<i64>, Vec<i64>, Vec<i64>, String, Vec<String>) = $sv;
        let vals: &'static Vec<String> = $vals;
        let reps: usize = $reps;
        let f: Box<dyn Fn() -> u64> = if $kind == "usable" {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let r = $m::usable_mcp_servers(&sv.0, &sv.1, &sv.2, &sv.4, black_box(3), true, black_box(sv.3.as_str()));
                    let r = r.ints();
                    sum += r.len() as u64 + r.last().copied().unwrap_or(0) as u64;
                }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    for v in vals.iter() {
                        sum += $m::engine_id_of(true, black_box(v.as_str())) as u64;
                    }
                }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, n_servers: usize, n_values: usize) {
    let (enabled, on, all, project) = perf_servers(n_servers);
    let sv: &'static (Vec<i64>, Vec<i64>, Vec<i64>, String, Vec<String>) =
        Box::leak(Box::new((enabled, on, all, "proj-0003".to_string(), project)));
    let vals: &'static Vec<String> = Box::leak(Box::new(perf_values(n_values)));
    for (kind, n, reps) in [("usable", n_servers, (10_000 / n_servers).max(1)), ("engine_id_of", n_values, (100_000 / n_values).max(1))] {
        let lanes = [lane!(hand, kind, sv, vals, reps), lane!(sol, kind, sv, vals, reps)];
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
            let calls = if kind == "usable" { reps } else { reps * n };
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, sums[k]);
        }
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <servers> <values>"),
    }
}
