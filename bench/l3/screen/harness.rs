#![allow(dead_code, unused_imports)]
// LMAP-I harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. An inout record is `sol::Capture` on rs/rust and
// `sol::pruv_elements::Capture` on rs/llvm (SPEC R-6p-15 bindings), so run.py fills @SOLCAP@.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
type SolCap = @SOLCAP@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

macro_rules! cap {
    ($t:ty, $n:expr) => {{ let n = $n; let b = |k: usize| n[k] != 0;
        <$t>::from_fields(n[0], b(1), b(2), b(3), n[4], b(5), n[6], b(7), n[8], n[9], n[10]) }};
}
trait Fields: Sized { fn from_fields(a: i64, b: bool, c: bool, d: bool, e: i64, f: bool, g: i64, h: bool, i: i64, j: i64, k: i64) -> Self; fn show(&self) -> String; }
macro_rules! fields {
    ($t:ty) => {
        impl Fields for $t {
            fn from_fields(credits: i64, force_key: bool, need_config: bool, key_wait: bool, last_key_at: i64, has_input: bool,
                           last_input_ts: i64, starved: bool, last_starved: i64, dropped_deltas: i64, dropped: i64) -> Self {
                Self { credits, force_key, need_config, key_wait, last_key_at, has_input, last_input_ts, starved, last_starved, dropped_deltas, dropped }
            }
            fn show(&self) -> String {
                let b = |x: bool| x as i64;
                format!("{} {} {} {} {} {} {} {} {} {} {}", self.credits, b(self.force_key), b(self.need_config), b(self.key_wait),
                    self.last_key_at, b(self.has_input), self.last_input_ts, b(self.starved), self.last_starved, self.dropped_deltas, self.dropped)
            }
        }
    };
}
fields!(hand::Capture);
fields!(SolCap);

macro_rules! frame_code {
    ($m:ident, $a:expr) => { match $a { $m::FrameAction::NoSlot => "n", $m::FrameAction::FlushHold => "f", $m::FrameAction::QueueFull => "q",
        $m::FrameAction::BadTs => "t", $m::FrameAction::Delta => "d", $m::FrameAction::Key => "k" } };
}
macro_rules! chunk_code {
    ($m:ident, $a:expr) => { match $a { $m::ChunkAction::Stale => "x", $m::ChunkAction::DropDelta => "w", $m::ChunkAction::DropNoCredit => "c",
        $m::ChunkAction::WaitConfig => "g", $m::ChunkAction::Send => "s", $m::ChunkAction::ConfigSend => "S" } };
}
macro_rules! pop_code {
    ($m:ident, $a:expr) => { match $a { $m::PopAction::Restamp => "restamp", $m::PopAction::Stay => "stay",
        $m::PopAction::Back => "back", $m::PopAction::Forward => "forward" } };
}

// One capture session: ops are `K prev gen credits config`, `R n`, `F port gen tags flushing queue ts now`,
// `E live key decoder`, `P key sent`. Output: one code per op, then the final state.
macro_rules! session {
    ($m:ident, $c:ident, $ops:expr) => {{
        let mut codes = String::new();
        let ops: &[i64] = $ops;
        let mut k = 0;
        while k < ops.len() {
            match ops[k] {
                0 => { $m::door_keyframe(&mut $c, ops[k + 1], ops[k + 2], ops[k + 3], ops[k + 4] != 0); codes.push('K'); k += 5; }
                1 => { $m::door_credit(&mut $c, ops[k + 1]); codes.push('R'); k += 2; }
                2 => { let a = $m::frame_step(&mut $c, ops[k + 1] != 0, ops[k + 2], ops[k + 3], ops[k + 4] != 0, ops[k + 5], ops[k + 6], ops[k + 7]);
                       codes.push_str(frame_code!($m, a)); k += 8; }
                3 => { let a = $m::chunk_step(&mut $c, ops[k + 1] != 0, ops[k + 2] != 0, ops[k + 3] != 0); codes.push_str(chunk_code!($m, a)); k += 4; }
                _ => { $m::chunk_posted(&mut $c, ops[k + 1] != 0, ops[k + 2] != 0); codes.push('P'); k += 3; }
            }
        }
        format!("{} {}", codes, $c.show())
    }};
}

macro_rules! pop {
    ($m:ident, $n:expr) => {{
        let n: &[i64] = $n;
        let nav = $m::nav_of(n[0] != 0, n[1] != 0, n[2], n[3] != 0, n[4]);
        match $m::pop_target(nav, n[5]) {
            None => "seek=none restamp".to_string(),
            Some(t) => format!("seek={} {}", t, pop_code!($m, $m::pop_after(t, n[6], n[7], n[8], n[9], n[10]))),
        }
    }};
}

macro_rules! pop_num {
    ($m:ident, $n:expr) => {{
        let n: &[i64] = $n;
        let nav = $m::nav_of(n[0] != 0, n[1] != 0, n[2], n[3] != 0, n[4]);
        match $m::pop_target(nav, n[5]) {
            None => 7u64,
            Some(t) => t as u64 + $m::pop_after(t, n[6], n[7], n[8], n[9], n[10]) as u64 + $m::seek_delta(t, n[6]) as u64,
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let n: Vec<i64> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
    match w[0] {
        "C" => {
            let mut h: hand::Capture = cap!(hand::Capture, &n[..11]);
            let mut s: SolCap = cap!(SolCap, &n[..11]);
            format!("{}|{}", session!(hand, h, &n[11..]), session!(sol, s, &n[11..]))
        }
        "N" => format!("{}|{}", pop!(hand, &n), pop!(sol, &n)),
        "S" => format!("{}|{}", hand::seek_delta(n[0], n[1]), sol::seek_delta(n[0], n[1])),
        _ => panic!("bad case {line}"),
    }
}

// Deterministic capture traffic: credit grants, frames at 16 ms with occasional starvation, chunks with keys.
fn perf_ops(n: usize) -> Vec<[i64; 8]> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|i| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        let i = i as i64;
        match s % 8 {
            0 => [1, (s >> 8) as i64 % 4, 0, 0, 0, 0, 0, 0],
            1 | 2 | 3 | 4 => [2, 1, 1, ((s >> 8) % 3) as i64, ((s >> 12) & 15 == 0) as i64, ((s >> 16) % 4) as i64, i * 16_666 - ((s >> 20) & 1) as i64 * 40_000, i * 16],
            _ => [3, ((s >> 8) & 7 != 0) as i64, ((s >> 11) % 6 == 0) as i64, 1, 0, 0, 0, 0],
        }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! drive {
    ($m:ident, $c:ident, $ops:expr) => {{
        let mut sum: u64 = 0;
        for o in $ops.iter() {
            let o = black_box(o);
            match o[0] {
                1 => { $m::door_credit(&mut $c, o[1]); }
                2 => { sum += $m::frame_step(&mut $c, o[1] != 0, o[2], o[3], o[4] != 0, o[5], o[6], o[7]) as u64; }
                _ => { sum += $m::chunk_step(&mut $c, o[1] != 0, o[2] != 0, o[3] != 0) as u64; }
            }
        }
        sum + $c.credits as u64
    }};
}

fn perf(rounds: usize, n: usize) {
    let ops = perf_ops(n);
    let navs: Vec<[i64; 11]> = (0..n as i64).map(|i| [((i % 7) != 0) as i64, ((i % 11) != 0) as i64, i % 3, 1, i % 50, 1, 25, (i % 4 == 0) as i64, if i % 9 == 0 { 0 } else { i % 50 }, 3, 47]).collect();
    let zero = [0i64, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0];
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [
        ("capture_hand", &|| { let mut c: hand::Capture = cap!(hand::Capture, &zero); drive!(hand, c, ops) }),
        ("capture_pruv", &|| { let mut c: SolCap = cap!(SolCap, &zero); drive!(sol, c, ops) }),
        ("history_hand", &|| navs.iter().map(|x| pop_num!(hand, black_box(&x[..]))).sum()),
        ("history_pruv", &|| navs.iter().map(|x| pop_num!(sol, black_box(&x[..]))).sum()),
    ];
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
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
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
