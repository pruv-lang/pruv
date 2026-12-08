#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// A frame as the test packet carries it (host facts): parent index or -1, the four tests, own origin text.
struct Packet {
    parent: i64,
    security_http: bool,
    security_set: bool,
    about_blank: bool,
    url_http: bool,
    text: String,
}

fn flag(field: &str) -> bool {
    field == "1"
}

fn read_frames<'a>(fields: &mut impl Iterator<Item = &'a str>, n: usize) -> Vec<Packet> {
    (0..n)
        .map(|_| Packet {
            parent: fields.next().unwrap().parse().unwrap(),
            security_http: flag(fields.next().unwrap()),
            security_set: flag(fields.next().unwrap()),
            about_blank: flag(fields.next().unwrap()),
            url_http: flag(fields.next().unwrap()),
            text: fields.next().unwrap()[1..].to_owned(),
        })
        .collect()
}

fn parent_of(parent: i64) -> Option<u32> {
    (parent >= 0).then_some(parent as u32)
}

fn hand_frames(packets: &[Packet]) -> Vec<hand::FrameFacts> {
    packets
        .iter()
        .map(|p| hand::FrameFacts {
            parent: parent_of(p.parent),
            source: if p.security_http {
                hand::Source::Security
            } else if p.security_set {
                hand::Source::Opaque
            } else if p.about_blank {
                hand::Source::Inherit
            } else if p.url_http {
                hand::Source::Url
            } else {
                hand::Source::Unparsed
            },
        })
        .collect()
}

// Entry param: `&Vec<FrameFacts>` on rs/rust, `&PruvOwned<FrameFacts>` on rs/llvm (run.py passes --cfg pruv_llvm).
#[cfg(not(pruv_llvm))]
use sol::FrameFacts as SolFacts;
#[cfg(pruv_llvm)]
use sol::pruv_elements::FrameFacts as SolFacts;
#[cfg(not(pruv_llvm))]
type SolFrames = Vec<SolFacts>;
#[cfg(pruv_llvm)]
type SolFrames = sol::pruv_owned::PruvOwned<SolFacts>;

// rs/llvm returns the narrow Option as PruvOption.
#[cfg(not(pruv_llvm))]
fn port_index(index: Option<usize>) -> Option<usize> { index }
#[cfg(pruv_llvm)]
fn port_index(index: sol::pruv_elements::PruvOption<usize>) -> Option<usize> {
    match index { sol::pruv_elements::PruvOption::Some(v) => Some(v), sol::pruv_elements::PruvOption::None => None }
}

#[cfg(not(pruv_llvm))]
fn sol_parent(parent: Option<u32>) -> Option<u32> { parent }
#[cfg(pruv_llvm)]
fn sol_parent(parent: Option<u32>) -> sol::pruv_elements::PruvOption<u32> {
    match parent { Some(v) => sol::pruv_elements::PruvOption::Some(v), None => sol::pruv_elements::PruvOption::None }
}

fn sol_frames(packets: &[Packet]) -> SolFrames {
    let facts = packets.iter().map(|p| SolFacts {
        parent: sol_parent(parent_of(p.parent)),
        security_http: p.security_http,
        security_set: p.security_set,
        about_blank: p.about_blank,
        url_http: p.url_http,
    });
    #[cfg(not(pruv_llvm))]
    return facts.collect();
    #[cfg(pruv_llvm)]
    {
        let mut owned = sol::pruv_owned::PruvOwned::with_capacity(packets.len());
        for fact in facts {
            owned.push(fact);
        }
        owned
    }
}

fn text_at(packets: &[Packet], index: Option<usize>) -> String {
    match index {
        Some(i) => packets[i].text.clone(),
        None => "-".to_owned(),
    }
}

fn key_text(key: u64) -> String {
    format!("{}:{}", key >> 32, key & 0xffff_ffff)
}

macro_rules! quad {
    ($m:ident, $c:expr) => {{
        let [x0, y0, x1, y1, x2, y2, x3, y3] = $c;
        $m::Quad { x0, y0, x1, y1, x2, y2, x3, y3 }
    }};
}

macro_rules! rect_text {
    ($m:ident, $value:expr) => {
        match $value {
            $m::AxisRect::Empty => "E".to_owned(),
            $m::AxisRect::Tilted => "T".to_owned(),
            $m::AxisRect::Rect(r) => {
                let [a, b, c, d] = [r.left, r.top, r.width, r.height];
                format!("R:{}", [a, b, c, d].map(|v| format!("{:016x}", v.to_bits())).join(","))
            }
        }
    };
}

macro_rules! axis_cell {
    ($m:ident, $i:expr) => {{
        let k = ($i % 64) as f64;
        let c = black_box([k, 1.0, k + 10.0 + (($i >> 6) % 3) as f64 * 0.25, 1.0 + (($i >> 8) % 3) as f64 * 0.75,
                           k + 10.0, 21.0, k, 21.0]);
        match $m::axis_rect(quad!($m, c)) {
            $m::AxisRect::Empty => 1,
            $m::AxisRect::Tilted => 2,
            $m::AxisRect::Rect(r) => r.left.to_bits() ^ r.top.to_bits() ^ r.width.to_bits() ^ r.height.to_bits(),
        }
    }};
}

fn check_line(line: &str) -> (String, String) {
    let mut fields = line.split('\t');
    let result = match fields.next().unwrap() {
        "K" => {
            let a: u32 = fields.next().unwrap().parse().unwrap();
            let b: u32 = fields.next().unwrap().parse().unwrap();
            (key_text(hand::frame_key(a, b)), key_text(sol::frame_key(a, b)))
        }
        "O" => {
            let start: i64 = fields.next().unwrap().parse().unwrap();
            let n: usize = fields.next().unwrap().parse().unwrap();
            let packets = read_frames(&mut fields, n);
            let start = start as u32;
            let h = hand::origin_index(&hand_frames(&packets), start);
            let p = port_index(sol::origin_index(&sol_frames(&packets), start));
            (text_at(&packets, h), text_at(&packets, p))
        }
        op @ ("C" | "Y") => {
            let root: u32 = fields.next().unwrap().parse().unwrap();
            let target: u32 = fields.next().unwrap().parse().unwrap();
            let n: usize = fields.next().unwrap().parse().unwrap();
            let _ = op;
            let packets = read_frames(&mut fields, n);
            (
                u8::from(hand::contains(&hand_frames(&packets), root, target)).to_string(),
                u8::from(sol::contains(&sol_frames(&packets), root, target)).to_string(),
            )
        }
        "Q" => {
            let c = std::array::from_fn(|_| fields.next().unwrap().parse::<f64>().unwrap());
            #[cfg(pruv_geometry)]
            let pruv = rect_text!(sol, sol::axis_rect(quad!(sol, c)));
            #[cfg(not(pruv_geometry))]
            let pruv = "-".to_owned();
            (rect_text!(hand, hand::axis_rect(quad!(hand, c))), pruv)
        }
        op => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

// A chain of `depth` inherit frames below one frame that has an own origin; the last frame is the leaf.
fn chain(depth: usize) -> Vec<Packet> {
    let mut frames = vec![Packet {
        parent: -1,
        security_http: true,
        security_set: true,
        about_blank: false,
        url_http: false,
        text: String::new(),
    }];
    for i in 0..depth {
        frames.push(Packet {
            parent: i as i64,
            security_http: false,
            security_set: false,
            about_blank: true,
            url_http: false,
            text: String::new(),
        });
    }
    frames
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    match (cell, lane) {
        ("frame_key", "hand") => measure(rounds, 1_000_000, |i| hand::frame_key(i as u32, (i >> 3) as u32)),
        ("frame_key", "pruv") => measure(rounds, 1_000_000, |i| sol::frame_key(i as u32, (i >> 3) as u32)),
        ("origin_index", _) | ("contains", _) => {
            let hands: Vec<_> = (0..17).map(|d| hand_frames(&chain(d))).collect();
            let sols: Vec<_> = (0..17).map(|d| sol_frames(&chain(d))).collect();
            let is_origin = cell == "origin_index";
            if lane == "handnever" {
                // Isolation lane: the hand call is not inlined, like Pruv's cross-object entry.
                #[inline(never)]
                fn origin_never(f: &[hand::FrameFacts], l: u32) -> Option<usize> { hand::origin_index(f, l) }
                #[inline(never)]
                fn contains_never(f: &[hand::FrameFacts], l: u32) -> bool { hand::contains(f, 0, l) }
                measure(rounds, 100_000, |i| {
                    let frames = &hands[i % 17];
                    let leaf = (frames.len() - 1) as u32;
                    if is_origin {
                        origin_never(black_box(frames), leaf).map_or(0, |v| v as u64 + 1)
                    } else {
                        u64::from(contains_never(black_box(frames), leaf))
                    }
                })
            } else if lane == "hand" {
                measure(rounds, 100_000, |i| {
                    let frames = &hands[i % 17];
                    let leaf = (frames.len() - 1) as u32;
                    if is_origin {
                        hand::origin_index(black_box(frames), leaf).map_or(0, |v| v as u64 + 1)
                    } else {
                        u64::from(hand::contains(black_box(frames), 0, leaf))
                    }
                })
            } else {
                measure(rounds, 100_000, |i| {
                    let frames = &sols[i % 17];
                    let leaf = (frames.len() - 1) as u32;
                    if is_origin {
                        port_index(sol::origin_index(black_box(frames), leaf)).map_or(0, |v| v as u64 + 1)
                    } else {
                        u64::from(sol::contains(black_box(frames), 0, leaf))
                    }
                })
            }
        }
        ("axis_rect", "hand") => measure(rounds, 1_000_000, |i| axis_cell!(hand, i)),
        #[cfg(pruv_geometry)]
        ("axis_rect", "pruv") => measure(rounds, 1_000_000, |i| axis_cell!(sol, i)),
        _ => panic!("unknown perf cell/lane {cell}/{lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
