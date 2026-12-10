#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grew(size: u64) {
    ALLOCS.fetch_add(1, Ordering::Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(size, Ordering::Relaxed) + size, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { grew(l.size() as u64); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn num(t: &str) -> i64 { t.parse().unwrap() }
fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    String::from_utf8((0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect()).unwrap()
}
fn hx(s: &str) -> String {
    if s.is_empty() { return "-".into(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

// Each lane has its own types; the case words become records only here, before any timing.
macro_rules! lane {
    ($name:ident, $m:ident) => {
        fn $name(op: &str, v: &[&str], repeats: usize) -> String {
            use $m as m;
            let rect = |v: &[&str]| m::Rect { x: num(v[0]), y: num(v[1]), width: num(v[2]), height: num(v[3]) };
            let window = |v: &[&str]| m::RawWindow {
                target_ok: v[0] == "1", numbers_ok: v[1] == "1", bounds: rect(&v[2..6]), maximized: v[6] == "1",
                slot: if v[7] == "-" { None } else { Some(num(v[7])) },
            };
            let show = |r: &m::Rect| format!("{} {} {} {}", r.x, r.y, r.width, r.height);
            macro_rules! run {
                ($call:expr, $format:expr) => {{
                    let call = $call;
                    if repeats == 0 {
                        let out = call();
                        $format(out)
                    } else {
                        let allocs = ALLOCS.load(Ordering::Relaxed);
                        let live = LIVE.load(Ordering::Relaxed);
                        PEAK.store(live, Ordering::Relaxed);
                        let start = Instant::now();
                        for _ in 0..repeats {
                            black_box(black_box(&call)());
                        }
                        let ns = start.elapsed().as_secs_f64() * 1e9 / repeats as f64;
                        eprintln!("{} {} {}", ns, (ALLOCS.load(Ordering::Relaxed) - allocs) / repeats as u64,
                                  PEAK.load(Ordering::Relaxed) - live);
                        String::new()
                    }
                }};
            }
            match op {
                "parse" => {
                    let w = window(v);
                    run!(|| m::parse_window(black_box(w)), |out: Option<m::Placement>| match out {
                        None => "none".to_string(),
                        Some(p) => format!("{} {} {}", show(&p.bounds), p.maximized as u8, match p.slot {
                            m::Slot::Absent => "-".to_string(),
                            m::Slot::Given(n) => n.to_string(),
                        }),
                    })
                }
                "plan" => {
                    let ws: Vec<m::RawWindow> = v.chunks_exact(8).map(window).collect();
                    run!(|| m::window_plan(black_box(&ws)), |out: Vec<usize>|
                        out.iter().map(usize::to_string).collect::<Vec<_>>().join(" "))
                }
                "overlap" => {
                    let (a, b) = (rect(&v[0..4]), rect(&v[4..8]));
                    run!(|| m::overlap_area(black_box(a), black_box(b)), |out: i64| out.to_string())
                }
                "fit" => {
                    let b = rect(&v[0..4]);
                    let areas: Vec<m::Rect> = v[4..].chunks_exact(4).map(rect).collect();
                    run!(|| m::fit_bounds(black_box(b), black_box(&areas)), |out: Option<m::Rect>|
                        out.as_ref().map_or("none".to_string(), show))
                }
                "saved" => {
                    let source = match v[0] { "S" => m::IdSource::Saved, "O" => m::IdSource::Opened, _ => m::IdSource::Neither };
                    let target = unhex(v[1]);
                    let ids: Vec<String> = v[2..].iter().map(|t| unhex(t)).collect();
                    run!(|| m::saved_ids(source, black_box(&ids), black_box(&target)), |out: Vec<String>|
                        out.iter().map(|s| hx(s)).collect::<Vec<_>>().join(" "))
                }
                _ => panic!("bad operation"),
            }
        }
    };
}
lane!(run_hand, hand);
lane!(run_pruv, solution);

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split_whitespace().collect();
        let (op, v) = (words[0], &words[1..]);
        if args.is_empty() {
            println!("{}|{}", run_hand(op, v, 0), run_pruv(op, v, 0));
        } else {
            let repeats = args[1].parse().unwrap();
            if args[0] == "pruv" { run_pruv(op, v, repeats); } else { run_hand(op, v, repeats); }
        }
    }
}
