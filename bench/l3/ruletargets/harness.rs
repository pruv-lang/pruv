#![allow(dead_code, unused_imports)]
// LMAP-AG harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// Compiled Pruv module: @SOL@ (root.pruv, or a stub that panics when the back end cannot build it: HAVE = false and
// every line prints `wait`). Hand Rust: @HAND@. `targets_for` is called directly on rs/rust; on rs/llvm (struct holding
// a Vec has no C ABI, LG-27 LLVM half) it goes through the flat driver `targets_for_codes` (run.py fills sol_t).
// Case lines: `T <engines csv | ~> <7 fact digits> <claudeAbove linked changed>`, `L|B|C <7 fact digits>`, `N <rel>`,
// `K <hex text | ~> <hex declaringRel | ~>`. Canonical output as judge.mjs prints it.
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

const HAVE: bool = @HAVE@;

// Pruv String / Vec results: std on rs/rust, `PruvOwned<T>` on rs/llvm (run.py adds those impls there).
trait Bytes { fn b(&self) -> Vec<u8>; }
impl Bytes for String { fn b(&self) -> Vec<u8> { self.as_bytes().to_vec() } }
trait Ints { fn v(&self) -> Vec<i64>; fn n(&self) -> usize; }
impl Ints for Vec<i64> { fn v(&self) -> Vec<i64> { self.clone() } fn n(&self) -> usize { self.len() } }
@LLVM_IMPLS@

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> String {
    if s == "~" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// TS `qwen === true` / `claudeLocal === true`: digit 2 is true, 0 (absent) and 1 (false) are false.
fn hand_facts(d: &[u8]) -> hand::Facts {
    hand::Facts { agents: d[0] == b'1', override_md: d[1] == b'1', claude: d[2] == b'1', claude_nested: d[3] == b'1',
        qwen: d[4] == b'2', claude_local: d[5] == b'2', opencode_above: (d[6] - b'0') as i64 }
}
fn sol_facts(d: &[u8]) -> sol::Facts {
    sol::Facts { agents: d[0] == b'1', override_md: d[1] == b'1', claude: d[2] == b'1', claude_nested: d[3] == b'1',
        qwen: d[4] == b'2', claude_local: d[5] == b'2', opencode_above: (d[6] - b'0') as i64 }
}

fn file_line(rel: i64, role: i64, action: i64, line: Option<Vec<u8>>) -> String {
    format!("{rel}:{role}:{action}:{}", match line { Some(b) => hex(&b), None => "-".into() })
}

// The flat plan `[n, (rel, role, action, has_line) * n, notes...]` as a canonical line; the line text through linkLineOf.
fn codes_line(v: &[i64], line_of: &dyn Fn(i64) -> Vec<u8>) -> String {
    let n = v[0] as usize;
    let files: Vec<String> = (0..n).map(|k| {
        let f = &v[1 + 4 * k..5 + 4 * k];
        file_line(f[0], f[1], f[2], if f[3] != 0 { Some(line_of(f[0])) } else { None })
    }).collect();
    let notes: Vec<String> = v[1 + 4 * n..].iter().map(|x| x.to_string()).collect();
    format!("{}/{}", files.join(","), notes.join(","))
}

fn hand_t(engines: &[i64], d: &[u8], x: &[bool; 3]) -> String {
    let p = hand::targets_for(&hand::TargetInput { engines: engines.to_vec(), has: hand_facts(d), claude_above: x[0], linked: x[1],
        claude_changed: x[2] });
    let files: Vec<String> = p.files.iter().map(|f| file_line(f.rel, f.role, f.action,
        if f.has_line { Some(hand::link_line_of(f.rel).into_bytes()) } else { None })).collect();
    let notes: Vec<String> = p.notes.iter().map(|x| x.to_string()).collect();
    format!("{}/{}", files.join(","), notes.join(","))
}

// sol_t (canonical line), sol_n / hand_n (perf: files + notes, no text): run.py fills these per back end.
@SOL_T@

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, s) = match w[0] {
        "T" => {
            let e: Vec<i64> = if w[1] == "~" { vec![] } else { w[1].split(',').map(|x| x.parse().unwrap()).collect() };
            let d = w[2].as_bytes();
            let xb = w[3].as_bytes();
            let x = [xb[0] == b'1', xb[1] == b'1', xb[2] == b'1'];
            (hand_t(&e, d, &x), if HAVE { sol_t(&e, d, &x) } else { String::new() })
        }
        "L" => {
            let d = w[1].as_bytes();
            let f = hand::link_target_of(&hand_facts(d));
            let h = file_line(f.rel, f.role, f.action, if f.has_line { Some(hand::link_line_of(f.rel).into_bytes()) } else { None });
            let s = if HAVE {
                let f = sol::link_target_of(sol_facts(d));
                file_line(f.rel, f.role, f.action, if f.has_line { Some(sol::link_line_of(f.rel).b()) } else { None })
            } else { String::new() };
            (h, s)
        }
        "B" => (hand::bridge_source_of(&hand_facts(w[1].as_bytes())).to_string(),
            if HAVE { sol::bridge_source_of(sol_facts(w[1].as_bytes())).to_string() } else { String::new() }),
        "C" => (hand::claude_file_of(&hand_facts(w[1].as_bytes())).to_string(),
            if HAVE { sol::claude_file_of(sol_facts(w[1].as_bytes())).to_string() } else { String::new() }),
        "N" => {
            let r: i64 = w[1].parse().unwrap();
            (hex(hand::link_line_of(r).as_bytes()), if HAVE { hex(&sol::link_line_of(r).b()) } else { String::new() })
        }
        "K" => {
            let (a, b) = (unhex(w[1]), unhex(w[2]));
            ((hand::has_agents_link(&a, &b) as u8).to_string(),
                if HAVE { (sol::has_agents_link(&a, &b) as u8).to_string() } else { String::new() })
        }
        _ => panic!("bad case {line}"),
    };
    format!("{}|{}", h, if HAVE { s } else { "wait".into() })
}

// Deterministic perf input: a CLAUDE.md of n lines (prose, fences of ``` and ~~~, inline code spans, near links), the
// one real `@AGENTS.md` on the last line, so hasAgentsLink reads all of it. targets_for runs over random fact /
// engine shapes (n random inputs); its lanes count files + notes (the driver shape on rs/llvm for both).
fn perf_text(n: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut word = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    let mut t = String::new();
    for i in 0..n {
        let x = word();
        match x % 11 {
            0 => t.push_str("```ts"),
            1 => t.push_str("```"),
            2 => t.push_str("~~~~"),
            3 => t.push_str(&format!("see `@AGENTS.md` and x@AGENTS.md {i}")),
            4 => t.push_str(&format!("mail a@AGENTS.mdx or @AGENTS.md.bak {:x}", x >> 40)),
            _ => t.push_str(&format!("rule line {i}: keep it short ({:x})", x >> 32)),
        }
        t.push_str(if i % 3 == 0 { "\r\n" } else { "\n" });
    }
    t.push_str("```\n~~~~~\n@AGENTS.md\n");
    t
}

fn perf_inputs(n: usize) -> Vec<(Vec<i64>, [u8; 7], [bool; 3])> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut word = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    (0..n).map(|_| {
        let x = word();
        let e: Vec<i64> = (0..(x % 6) as usize).map(|k| ((x >> (8 + 3 * k)) % 5 + 1) as i64).collect();
        let mut d = [b'0'; 7];
        for k in 0..4 { d[k] = b'0' + ((x >> (30 + k)) & 1) as u8; }
        for k in 4..7 { d[k] = b'0' + ((x >> (36 + 2 * k)) % 3) as u8; }
        (e, d, [(x >> 50) & 1 == 1, (x >> 51) & 1 == 1, (x >> 52) & 1 == 1])
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let t = perf_text(n);
    let inputs = perf_inputs(n);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    lanes.push(("link_hand", Box::new(|| hand::has_agents_link(black_box(&t), "CLAUDE.md") as u64)));
    lanes.push(("targets_hand", Box::new(|| {
        let mut sum = 0u64;
        for (e, d, x) in inputs.iter() { sum += hand_n(black_box(e), d, x); }
        sum
    })));
    if HAVE {
        lanes.push(("link_pruv", Box::new(|| sol::has_agents_link(black_box(&t), "CLAUDE.md") as u64)));
        lanes.push(("targets_pruv", Box::new(|| {
            let mut sum = 0u64;
            for (e, d, x) in inputs.iter() {
                sum += sol_n(black_box(e), d, x);
            }
            sum
        })));
    }
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"bytes\":{},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}", t.len());
    }
}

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
