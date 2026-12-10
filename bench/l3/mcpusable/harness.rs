#![allow(dead_code, unused_imports)]
// LMAP-CB harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <servers> <values>` times both
// lanes, hand and Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods.
// Both backends take and return the same types. Case codes and flag strings become enums and records only here.
//   `rss <hand|pruv> <rounds> <servers> <values>` runs one lane alone and prints its max RSS (Linux VmHWM).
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

// The hand takes Option<&T>; the bindings take &Option<T>.
macro_rules! text_arg {
    (hand, $x:expr) => { $x.as_deref() };
    (sol, $x:expr) => { &$x };
}
macro_rules! session_arg {
    (hand, $x:expr) => { $x.as_ref() };
    (sol, $x:expr) => { &$x };
}
macro_rules! engines {
    ($m:ident) => {{
        use $m::Engine as E;
        [E::Codex, E::Claude, E::Agy, E::Grok, E::Opencode, E::Kiro, E::Qwen, E::Gemini, E::Copilot, E::Cursor]
    }};
}
// the judge's engine code: the ENGINE_IDS position, a retired id 10 + its position
macro_rules! engine_code {
    ($m:ident, $r:expr) => {
        match $r { $m::RecordEngine::Live(e) => e as usize, $m::RecordEngine::Retired(p) => 10 + p }
    };
}

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// one server of a case line: enabled, the 10 engine flags, scope all, scope project
struct Row { enabled: bool, flags: [bool; 10], all: bool, project: String }
fn rows(t: &str) -> Vec<Row> {
    if t == "-" { return Vec::new(); }
    t.split('/').map(|item| {
        let f: Vec<&str> = item.split(':').collect();
        let mut flags = [false; 10];
        for (k, b) in f[1].bytes().enumerate() { flags[k] = b == b'1'; }
        Row { enabled: f[0] == "1", flags, all: f[2] == "1", project: unhex(f[3]) }
    }).collect()
}
macro_rules! servers {
    ($m:ident, $rows:expr) => {
        $rows.into_iter().map(|r: Row| {
            let f = r.flags;
            $m::McpServer {
                enabled: r.enabled,
                engines: $m::EngineFlags { codex: f[0], claude: f[1], agy: f[2], grok: f[3], opencode: f[4], kiro: f[5],
                                           qwen: f[6], gemini: f[7], copilot: f[8], cursor: f[9] },
                scope_all: r.all,
                // an all scope has no projectId
                scope_project: if r.all { None } else { Some(r.project) },
            }
        }).collect::<Vec<$m::McpServer>>()
    };
}
fn picked(r: &[usize]) -> String {
    format!("{}|{}", r.len(), r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))
}
fn optional(present: bool, text: String) -> Option<String> { if present { Some(text) } else { None } }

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
                let ids: Vec<&str> = engines!($m).into_iter().map(|e| $m::engine_id(e)).collect();
                format!("{}|", ids.join(","))
            }
            "E" => {
                let is = t.flag();
                let value = optional(is, unhex(t.next()));
                let engine = $m::engine_id_of(text_arg!($m, value));
                format!("{},{}", engine_code!($m, engine), $m::retired_index(&value).is_some() as i64)
            }
            "U" => {
                let engine = $m::RecordEngine::Live(engines!($m)[t.int() as usize]);
                let hp = t.flag();
                let project = optional(hp, unhex(t.next()));
                let s = servers!($m, rows(t.next()));
                picked(&$m::usable_mcp_servers(&s, engine, text_arg!($m, project)))
            }
            "S" => {
                let (has, temporary, is) = (t.flag(), t.flag(), t.flag());
                let engine = optional(is, unhex(t.next()));
                let hp = t.flag();
                let project_id = optional(hp, unhex(t.next()));
                let s = servers!($m, rows(t.next()));
                let session = if has { Some($m::Session { engine, project_id, temporary }) } else { None };
                picked(&$m::session_mcp_servers_of(&s, session_arg!($m, session)))
            }
            "L" => {
                let hl = t.flag();
                let status = optional(hl, unhex(t.next()));
                let hm = t.flag();
                let mode = optional(hm, unhex(t.next()));
                ($m::session_mcp_locked(text_arg!($m, status), text_arg!($m, mode)) as i64).to_string()
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` servers, mixed: about 3/4 enabled, the grok slot on for 5/6, every 3rd all-scope, the rest across 8 projects
fn perf_rows(n: usize) -> Vec<Row> {
    (0..n).map(|k| {
        let mut flags = [true; 10];
        flags[3] = k % 6 != 5;
        Row { enabled: k % 4 != 3, flags, all: k % 3 == 0, project: format!("proj-{:04}", k % 8) }
    }).collect()
}
// `n` engine values: every id, unknown ids, case and prefix near misses, ''
fn perf_values(n: usize) -> Vec<Option<String>> {
    let pool = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "Codex",
                "gpt", "cursor-agent", "", "geminI", "claude-code"];
    (0..n).map(|k| Some(pool[(k * 7) % pool.len()].to_string())).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $kind:expr, $n_servers:expr, $vals:expr, $reps:expr) => {{
        let servers = servers!($m, perf_rows($n_servers));
        let project: Option<String> = Some("proj-0003".to_string());
        let vals: &'static Vec<Option<String>> = $vals;
        let reps: usize = $reps;
        let f: Box<dyn Fn() -> u64> = if $kind == "usable" {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let engine = $m::RecordEngine::Live($m::Engine::Grok);
                    let r = $m::usable_mcp_servers(black_box(&servers), black_box(engine), text_arg!($m, *black_box(&project)));
                    sum += r.len() as u64 + r.last().copied().unwrap_or(0) as u64;
                }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    for v in vals.iter() {
                        sum += engine_code!($m, $m::engine_id_of(text_arg!($m, *black_box(v)))) as u64;
                    }
                }
                sum
            })
        };
        f
    }};
}

fn cells(n_servers: usize, n_values: usize) -> [(&'static str, usize, usize); 2] {
    [("usable", n_servers, (10_000 / n_servers).max(1)), ("engine_id_of", n_values, (100_000 / n_values).max(1))]
}

fn perf(rounds: usize, n_servers: usize, n_values: usize) {
    let vals: &'static Vec<Option<String>> = Box::leak(Box::new(perf_values(n_values)));
    for (kind, n, reps) in cells(n_servers, n_values) {
        let lanes = [lane!(hand, kind, n_servers, vals, reps), lane!(sol, kind, n_servers, vals, reps)];
        let (mut times, mut allocs, mut peaks, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2], [0u64; 2]);
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for r in 0..rounds {
            for j in 0..2 {
                let k = if r % 2 == 0 { j } else { 1 - j };
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live = LIVE.load(Ordering::Relaxed);
                PEAK.store(live, Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[k] = peaks[k].max(PEAK.load(Ordering::Relaxed) - live);
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            let calls = if kind == "usable" { reps } else { reps * n };
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{},\"peak\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, peaks[k], sums[k]);
        }
    }
}

fn rss(side: &str, rounds: usize, n_servers: usize, n_values: usize) {
    let vals: &'static Vec<Option<String>> = Box::leak(Box::new(perf_values(n_values)));
    for (kind, _, reps) in cells(n_servers, n_values) {
        let f = if side == "hand" { lane!(hand, kind, n_servers, vals, reps) } else { lane!(sol, kind, n_servers, vals, reps) };
        for _ in 0..rounds { black_box(f()); }
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("VmHWM: n/a");
    println!("{}", line.split_whitespace().nth(1).unwrap_or("n/a"));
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
        "rss" => rss(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <servers> <values> | rss <lane> <rounds> <servers> <values>"),
    }
}
