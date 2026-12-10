#![allow(dead_code, unused_imports)]
// LMAP-DZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n_fold> <n_iso>` times both
// lanes; `mem <lane> <n_fold> <n_iso>` runs one lane once and prints its allocations and peak heap.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex (README.md "Entries").
//   D has text now                  -> arm_delay (`-1` printed for None)
//   S start has_edge op...          -> the host loop below (one per lane) over fold_stamps; op = k,now,closed,nk,text
// The host keeps the timer (pending instant, last instant), answers arm requests with closed / next, logs edge calls in
// judge.mjs's format and refolds the op prefix after each op (fold_stamps is online: the prefix output is a prefix of
// the whole output). The case text becomes hand / Pruv types only here.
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
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Step { k: u8, now: i64, closed: bool, nk: i64, text: String }

fn parse_step(w: &str) -> Step {
    let f: Vec<&str> = w.split(',').collect();
    Step { k: f[0].as_bytes()[0], now: f[1].parse().unwrap(), closed: f[2] == "1", nk: f[3].parse().unwrap(),
           text: unhex(f[4]) }
}

macro_rules! host {
    ($m:ident, $start:expr, $has_edge:expr, $xs:expr) => {{
        use $m::{Event, Op};
        let (start, has_edge, xs): (i64, bool, &[Step]) = ($start, $has_edge, $xs);
        let mut log: Vec<String> = Vec::new();
        let mut ops: Vec<Op> = Vec::new();
        let (mut pending, mut last): (Option<i64>, Option<i64>) = (None, None);
        let mut disposed = false;
        let mut seen = 0;
        for x in xs {
            let op = match x.k {
                b'm' => Op::Memory,
                b'e' => Op::MemoryEdge,
                b'r' => Op::Rules,
                b'f' => Op::Fields,
                b'x' => match pending.take() { Some(at) => Op::Fire(at, x.now, x.closed), None => continue },
                b'l' => match last { Some(at) if disposed => Op::Fire(at, x.now, x.closed), _ => continue },
                b'd' => { pending = None; disposed = true; Op::Dispose }
                _ => panic!("op"),
            };
            let fire = matches!(op, Op::Fire(..));
            ops.push(op);
            let out = $m::fold_stamps(start, &ops);
            for (j, event) in out.iter().enumerate().skip(seen) {
                if fire && j == seen && !matches!(event, Event::StopDisposed) {
                    log.push("C".into());
                }
                match *event {
                    Event::Arm => {
                        pending = None;
                        if has_edge {
                            log.push("C".into());
                            if !x.closed {
                                log.push("N".into());
                                let (has, text) = if x.nk == 1 { (true, x.text.as_str()) } else { (false, "") };
                                let at = $m::next_at_ms(has, text);
                                let d = $m::arm_delay(has, text, x.now);
                                assert_eq!(d.is_some(), at.is_some());
                                if let Some(d) = d {
                                    log.push(format!("T{d}"));
                                    pending = at;
                                    last = at;
                                }
                            }
                        }
                    }
                    // a count is present in the TS record iff it is not zero
                    Event::Fields(common_memory, edges, rules) => {
                        let bits = u8::from(common_memory != 0) + 2 * u8::from(edges != 0);
                        log.push(format!("F{bits},{common_memory},{edges},{rules}"));
                    }
                    Event::Notify => log.push("Y".into()),
                    Event::StopDisposed | Event::StopClosed => {}
                }
            }
            seen = out.len();
        }
        if log.is_empty() { "_".to_string() } else { log.join(" ") }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "D" => {
            let (has, t, now): (bool, String, i64) = (w[1] == "1", unhex(w[2]), w[3].parse().unwrap());
            format!("{}\t{}", hand::arm_delay(has, &t, now).unwrap_or(-1), sol::arm_delay(has, &t, now).unwrap_or(-1))
        }
        "S" => {
            let (start, edge): (i64, bool) = (w[1].parse().unwrap(), w[2] == "1");
            let xs: Vec<Step> = w[3..].iter().map(|s| parse_step(s)).collect();
            format!("{}\t{}", host!(hand, start, edge, &xs), host!(sol, start, edge, &xs))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n ops: mostly fields reads (every snapshot) and memory / rules changes, ~1/20 fires (half due), rare closed / dispose
macro_rules! lane {
    ($m:ident, $stream:ident, $sum:ident) => {
        fn $stream(n: usize) -> Vec<$m::Op> {
            use $m::Op;
            let mut s: u64 = 0x2545F4914F6CDD1D;
            let t0: i64 = 1_780_000_000_000;
            let mut ops = Vec::with_capacity(n);
            for i in 0..n {
                let r = xs(&mut s) % 100;
                let now = t0 + i as i64 * 10;
                let at = if xs(&mut s) % 2 == 0 { now - 5 } else { now + 5 };
                let closed = xs(&mut s) % 200 == 0;
                ops.push(if r < 50 { Op::Fields } else if r < 70 { Op::Memory } else if r < 75 { Op::MemoryEdge }
                         else if r < 94 { Op::Rules } else if r < 99 { Op::Fire(at, now, closed) }
                         else if i + 1 == n { Op::Dispose } else { Op::Fields });
            }
            ops
        }
        fn $sum(events: &[$m::Event]) -> u64 {
            use $m::Event;
            events.iter().fold(0u64, |a, e| {
                let x = match *e {
                    Event::Arm => 1,
                    Event::Fields(c, e, r) => 2 + c as u64 * 7 + e as u64 * 11 + r as u64 * 13,
                    Event::Notify => 3,
                    Event::StopDisposed => 4,
                    Event::StopClosed => 5,
                };
                a.wrapping_mul(31).wrapping_add(x)
            })
        }
    };
}
lane!(hand, hand_stream, hand_sum);
lane!(sol, sol_stream, sol_sum);

fn isos(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        let ms = 1_700_000_000_000i64 + (r % 100_000_000_000) as i64;
        let day = ms.div_euclid(86_400_000);
        let rem = ms.rem_euclid(86_400_000);
        // civil_from_days (Hinnant)
        let z = day + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + (m <= 2) as i64;
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3_600_000, rem / 60_000 % 60, rem / 1000 % 60, rem % 1000)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

const TINY_CALLS: usize = 1_000_000;

type Lane<'a> = (&'static str, usize, Box<dyn Fn() -> u64 + 'a>);

fn with_lanes(n_fold: usize, n_iso: usize, run: impl FnOnce(&[Lane])) {
    let (ho, so) = (hand_stream(n_fold), sol_stream(n_fold));
    let (ht, st) = (vec![hand::Op::Fields], vec![sol::Op::Fields]);
    let texts = isos(n_iso);
    let (ho, so, ht, st, t) = (&ho, &so, &ht, &st, &texts);
    let now: i64 = 1_750_000_000_000;
    let lanes: Vec<Lane> = vec![
        ("fold_hand", n_fold, Box::new(move || hand_sum(&hand::fold_stamps(1, black_box(ho))))),
        ("fold_pruv", n_fold, Box::new(move || sol_sum(&sol::fold_stamps(1, black_box(so))))),
        ("tiny_hand", TINY_CALLS, Box::new(move || (0..TINY_CALLS).fold(0u64, |a, _|
            a.wrapping_add(hand_sum(&hand::fold_stamps(1, black_box(ht))))))),
        ("tiny_pruv", TINY_CALLS, Box::new(move || (0..TINY_CALLS).fold(0u64, |a, _|
            a.wrapping_add(sol_sum(&sol::fold_stamps(1, black_box(st))))))),
        ("arm_hand", n_iso, Box::new(move || black_box(t).iter().map(|x| hand::arm_delay(true, x, now).unwrap_or(-1) as u64).sum())),
        ("arm_pruv", n_iso, Box::new(move || black_box(t).iter().map(|x| sol::arm_delay(true, x, now).unwrap_or(-1) as u64).sum())),
    ];
    run(&lanes);
}

fn perf(rounds: usize, n_fold: usize, n_iso: usize) {
    with_lanes(n_fold, n_iso, |lanes| {
        // rounds interleave the lanes (one timed call of each per round): a lane run after another lane's large free
        // measured up to 3x slower than the same lane run first (NOTES.md "Perf"), so no lane gets a fixed position
        for (_, _, f) in lanes.iter() {
            black_box(f());
        }
        let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
        let mut checks = vec![0u64; lanes.len()];
        for r in 0..rounds {
            for k in 0..lanes.len() {
                let x = (k + r) % lanes.len();
                let t = Instant::now();
                checks[x] = black_box((lanes[x].2)());
                times[x].push(t.elapsed().as_nanos());
            }
        }
        for (x, (name, n, _)) in lanes.iter().enumerate() {
            let m = median(times[x].clone());
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"check\":{}}}",
                m as f64 / *n as f64, checks[x]);
        }
    });
}

// allocations and peak heap (above the inputs) of one run of one lane
fn mem(lane: &str, n_fold: usize, n_iso: usize) {
    with_lanes(n_fold, n_iso, |lanes| {
        let (_, _, f) = lanes.iter().find(|l| l.0 == lane).expect("lane");
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let live = LIVE.load(Ordering::Relaxed);
        PEAK.store(live, Ordering::Relaxed);
        black_box(f());
        println!("{{\"allocs\":{},\"peak_bytes\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0,
            PEAK.load(Ordering::Relaxed) - live);
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        "mem" => mem(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n_fold> <n_iso> | mem <lane> <n_fold> <n_iso>"),
    }
}
