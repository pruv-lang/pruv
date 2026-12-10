#![allow(dead_code, unused_imports)]
// LMAP-DG / LMAP-YU harness: `cases <file>` prints `<hand>\t<pruv>` per case line;
// `perf <hand|pruv> <index|menu|ai> <M|L>` runs one lane and prints `ns allocs peak check`.
// The OUTIMPL slot adds the rs/llvm PruvText result impl. Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1,
// enums by variant name, position lists comma-separated (`-` empty), a lookup as the position or `None`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

// allocation count and peak heap of one measured round
struct Counting;
static ON: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ON.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if ON.load(Ordering::Relaxed) {
            let _ = LIVE.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| Some(v.saturating_sub(l.size())));
        }
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `str` / `String` (hand, rs/rust) or `PruvText` (rs/llvm).
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn list(v: &[usize]) -> String {
    if v.is_empty() { "-".to_string() } else { v.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",") }
}
fn b(x: bool) -> u8 { x as u8 }

// N | G | T i | I name | A Screen|Main | M Local|Remote
macro_rules! lane {
    ($p:ident, $w:expr) => {{
        use $p as p;
        let group = |g: p::Group| match g {
            p::Group::Go => "Go", p::Group::Chat => "Chat", p::Group::Pane => "Pane", p::Group::View => "View",
            p::Group::Project => "Project", p::Group::Settings => "Settings", p::Group::Help => "Help",
        };
        match $w[0] {
            "N" => p::command_count().to_string(),
            "G" => (0..p::group_order_count())
                .map(|k| format!("{}:{}", group(p::group_order_at(k)), hx(p::group_name(p::group_order_at(k)).text())))
                .collect::<Vec<_>>().join(","),
            "T" => {
                let i: usize = $w[1].parse().unwrap();
                format!("{}|{}|{}|{}|{}|{}|{}|{}|{}", hx(p::command_id(i).text()), group(p::command_group(i)),
                    match p::command_runs(i) { p::Runs::Screen => "Screen", p::Runs::Main => "Main" },
                    match p::command_target(i) { p::Target::Window => "Window", p::Target::Data => "Data" },
                    b(p::command_web(i)),
                    match p::command_ai(i) {
                        p::Ai::View => "View", p::Ai::Setting => "Setting", p::Ai::Read => "Read",
                        p::Ai::Change => "Change", p::Ai::Closed => "Closed",
                    },
                    b(p::command_key_owner_renderer(i)), b(p::command_has_menu_label(i)), b(p::command_guest_hidden(i)))
            }
            "I" => { let n = unhex($w[1]); p::command_index(&n).map_or("None".to_string(), |k| k.to_string()) }
            "A" => list(&p::commands_run_by(if $w[1] == "Screen" { p::Runs::Screen } else { p::Runs::Main })),
            "M" => list(&p::menu_command_ids(if $w[1] == "Local" { p::Mode::Local } else { p::Mode::Remote })),
            other => panic!("bad case {other}"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", lane!(hand, w), lane!(sol, w))
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// the ids a lookup sees: every table id, and unknown ids (one byte off, prefix-only, suffixed, inherited keys); n
// drawn from that pool (about one unknown in four)
fn names(n: usize) -> Vec<String> {
    let mut pool: Vec<String> = Vec::new();
    let mut s: u64 = 0x9E3779B97F4A7C15;
    for i in 0..hand::command_count() {
        let id = hand::command_id(i);
        pool.push(id.clone());
        pool.push(id.clone());
        pool.push(id.clone());
        let mut v = id.clone().into_bytes();
        let k = (xs(&mut s) % v.len() as u64) as usize;
        v[k] ^= 1;
        let unknown = match i % 3 { 0 => String::from_utf8(v).unwrap(), 1 => id[..id.len() - 1].to_string(), _ => format!("{id}x") };
        pool.push(unknown);
    }
    for u in ["", "toString", "__proto__", "constructor", "hasOwnProperty", "valueOf", "SETTINGS", "role:undo", "-"] {
        pool.push(u.to_string());
    }
    (0..n).map(|_| pool[(xs(&mut s) % pool.len() as u64) as usize].clone()).collect()
}

/// (ns per round, allocations of one round, peak heap bytes of one round, checksum)
fn time(mut body: impl FnMut() -> u64) -> (u128, usize, usize, u64) {
    black_box(body());
    ON.store(true, Ordering::Relaxed);
    let check = black_box(body());
    ON.store(false, Ordering::Relaxed);
    let mut times = Vec::with_capacity(5);
    for _ in 0..5 {
        let t = Instant::now();
        black_box(body());
        times.push(t.elapsed().as_nanos());
    }
    times.sort();
    (times[2], ALLOCS.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed), check)
}

// one round is n calls: M 10,000, L 1,000,000; menu alternates both modes, ai walks random positions
macro_rules! perf {
    ($p:ident, $cell:expr, $n:expr) => {{
        use $p as p;
        let n: usize = $n;
        match $cell {
            "index" => {
                let ns = names(n);
                time(|| ns.iter().map(|x| p::command_index(black_box(x)).map_or(999, |k| k as u64)).fold(0u64, u64::wrapping_add))
            }
            "menu" => time(|| (0..n).map(|k| {
                let mode = if k % 2 == 0 { p::Mode::Local } else { p::Mode::Remote };
                p::menu_command_ids(black_box(mode)).iter().map(|&x| x as u64).sum::<u64>()
            }).sum()),
            "ai" => {
                let mut s: u64 = 0x9E3779B97F4A7C15;
                let at: Vec<usize> = (0..n).map(|_| (xs(&mut s) % 180) as usize).collect();
                time(|| at.iter().map(|&i| match p::command_ai(black_box(i)) {
                    p::Ai::View => 1u64, p::Ai::Setting => 2, p::Ai::Read => 3, p::Ai::Change => 4, p::Ai::Closed => 5,
                }).sum())
            }
            other => panic!("bad perf cell {other}"),
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => {
            let n = if args[4] == "M" { 10_000 } else { 1_000_000 };
            let (ns, allocs, peak, check) = match args[2].as_str() {
                "hand" => perf!(hand, args[3].as_str(), n),
                "pruv" => perf!(sol, args[3].as_str(), n),
                other => panic!("bad lane {other}"),
            };
            println!("{ns} {allocs} {peak} {check}");
        }
        _ => panic!("usage: cases <file> | perf <hand|pruv> <index|menu|ai> <M|L>"),
    }
}
