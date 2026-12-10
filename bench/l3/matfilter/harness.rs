#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let c = CUR.fetch_add(layout.size() as u64, Relaxed) + layout.size() as u64;
        PEAK.fetch_max(c, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        if size >= layout.size() {
            let c = CUR.fetch_add((size - layout.size()) as u64, Relaxed) + (size - layout.size()) as u64;
            PEAK.fetch_max(c, Relaxed);
        } else {
            CUR.fetch_sub((layout.size() - size) as u64, Relaxed);
        }
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CUR.fetch_sub(layout.size() as u64, Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }

#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Text {
    fn bytes(&self) -> &[u8];
}

impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

@OUTIMPL@

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }

    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn hex(value: &impl Text) -> String {
    value.bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

// The protocol rows keep the judge's integer codes; they exist only here.
macro_rules! kind_filter {
    ($m:ident, $n:expr) => {
        match $n { 0 => $m::KindFilter::All, 1 => $m::KindFilter::Attachment, 2 => $m::KindFilter::Result,
            3 => $m::KindFilter::Image, _ => panic!("unknown kind filter") }
    };
}
macro_rules! item_kind {
    ($m:ident, $n:expr) => {
        match $n { 0 => $m::ItemKind::Attachment, 1 => $m::ItemKind::Result, _ => panic!("unknown item kind") }
    };
}
macro_rules! via {
    ($m:ident, $n:expr) => {
        match $n { 0 => None, 1 => Some($m::Via::Pending), 2 => Some($m::Via::Queue), 3 => Some($m::Via::Steer),
            4 => Some($m::Via::Generated), _ => panic!("unknown via") }
    };
}
macro_rules! kind_name {
    ($m:ident, $v:expr) => {
        match $v { $m::FileKind::Image => "image", $m::FileKind::Video => "video", $m::FileKind::Audio => "audio",
            $m::FileKind::Doc => "doc", $m::FileKind::Code => "code", $m::FileKind::Other => "other" }
    };
}
macro_rules! filter_row {
    ($m:ident, $v:expr) => {{
        let f = $v;
        let source = match f.source { $m::SourceFilter::All => 0, $m::SourceFilter::Attachment => 1, $m::SourceFilter::Result => 2 };
        let kind = match f.kind { None => 0, Some($m::FileKind::Image) => 3, Some(_) => 9 };
        format!("[{},{},{}]", source, kind, f.hide_broken)
    }};
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let mut wire = Wire(line.split_whitespace());
            match wire.0.next().unwrap() {
                "filter" => {
                    let query = wire.string();
                    let kind = kind_filter!($lane, wire.number());
                    println!("[{},{},{},{:?}]", filter_row!($lane, $lane::base_filter()),
                        filter_row!($lane, $lane::search_filter(kind)), $lane::filtering(&query, kind),
                        hex(&$lane::search_key(&query, kind)));
                }
                "types" => {
                    let name = wire.string();
                    let kind = kind_name!($lane, $lane::file_kind(&name));
                    println!("[{:?},{:?}]", hex(&$lane::file_ext(&name)), hex(&kind.to_string()));
                }
                "kind" => {
                    let filter = kind_filter!($lane, wire.number());
                    let item = item_kind!($lane, wire.number());
                    println!("{}", $lane::kind_matches(filter, item, &wire.string()));
                }
                "visible" => {
                    let query = wire.string();
                    let kind = kind_filter!($lane, wire.number());
                    let current = wire.flag();
                    let n = wire.number();
                    let names: Vec<_> = (0..n).map(|_| wire.string()).collect();
                    let items: Vec<_> = names.into_iter()
                        .map(|name| $lane::Item { name, kind: item_kind!($lane, wire.number()) }).collect();
                    let indexes = $lane::visible_indexes(&items, &query, kind, current);
                    println!("{:?}", indexes.as_slice());
                }
                "bucket" => {
                    let via = via!($lane, wire.number());
                    let group = if wire.flag() { $lane::GroupBy::File } else { $lane::GroupBy::Turn };
                    let code = match $lane::bucket_of(via, group) { $lane::Bucket::Pending => 0, $lane::Bucket::Queue => 1,
                        $lane::Bucket::Turn => 2, $lane::Bucket::File => 3 };
                    println!("{code}");
                }
                "last" => {
                    let (last, filtering, group, active) = (wire.flag(), wire.flag(), wire.flag(), wire.flag());
                    println!("[{},{}]", $lane::placeholder_needed(last, filtering, group, active),
                        $lane::last_fields_applied(last, filtering, group, active));
                }
                "shown" => println!("{}", $lane::group_shown(wire.number() as usize, wire.number() as usize)),
                "problem" => {
                    let problem = match wire.number() { 0 => None, 1 => Some($lane::ItemProblem::Denied),
                        2 => Some($lane::ItemProblem::Missing), _ => panic!("unknown problem") };
                    let (available, note) = (wire.flag(), wire.flag());
                    let kind = item_kind!($lane, wire.number());
                    let (has_status, active) = (wire.flag(), wire.flag());
                    let name = wire.string();
                    let (has_size, size) = (wire.flag(), wire.number() as usize);
                    let found = $lane::problem_of(problem, available, note, kind, has_status && active, &name,
                        if has_size { Some(size) } else { None });
                    let code = match found { None => 0, Some($lane::Problem::Preparing) => 1, Some($lane::Problem::Denied) => 2,
                        Some($lane::Problem::Missing) => 3, Some($lane::Problem::Unsupported) => 4 };
                    println!("{code}");
                }
                "relative" => println!("{:?}", hex(&$lane::relative_in(&wire.string(), &wire.string()))),
                "version" => {
                    let kind = item_kind!($lane, wire.number());
                    let via = via!($lane, wire.number());
                    let (turn, available) = (wire.flag(), wire.flag());
                    let change = match wire.number() { 0 => None, 1 => Some($lane::Change::Added),
                        2 => Some($lane::Change::Modified), _ => panic!("unknown change") };
                    println!("{}", $lane::version_eligible(kind, via, turn, available, change));
                }
                "version_key" => println!("{:?}", hex(&$lane::version_key(&wire.string(), &wire.string(), &wire.string()))),
                op => panic!("unknown operation {op}"),
            }
        }
    };
}

fn measure(name: &str, rounds: usize, calls: usize, lane: &str, f: impl Fn() -> usize) {
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Relaxed);
    let mut peak = 0u64;
    let mut sum = 0;
    for _ in 0..rounds {
        let base = CUR.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        sum = black_box(f());
        times.push(start.elapsed().as_nanos());
        peak = peak.max(PEAK.load(Relaxed) - base);
    }
    let allocs = (ALLOCS.load(Relaxed) - a0) / rounds as u64;
    times.sort_unstable();
    let median = times[rounds / 2];
    println!("{{\"lane\":\"{lane}\",\"n\":\"{name}\",\"median_ns\":{median},\"calls\":{calls},\"ns_per_call\":{:.2},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"check\":{sum}}}",
        median as f64 / calls as f64);
}

// One lane per process (`lane` = hand | pruv) so RSS is per lane; run.py alternates the two.
#[cfg(not(hand_only))]
fn perf(rounds: usize, cell: &str, lane: &str) {
    macro_rules! items {
        ($lane:ident) => {
            (0..100_000).map(|i| $lane::Item {
                name: if i % 2 == 0 { format!("Report-{i}.pdf") } else { format!("Photo-{i}.png") },
                kind: if i % 3 != 0 { $lane::ItemKind::Result } else { $lane::ItemKind::Attachment },
            }).collect::<Vec<_>>()
        };
    }
    macro_rules! visible {
        ($lane:ident, $items:expr) => {{
            let indexes = $lane::visible_indexes(black_box($items), black_box("report"),
                black_box($lane::KindFilter::Result), black_box(false));
            black_box(indexes.as_slice()).len()
        }};
    }
    macro_rules! relative {
        ($lane:ident) => {{
            let mut bytes = 0;
            for _ in 0..100_000 {
                let (root, path) = black_box(("C:\\work\\자료\\", "C:\\work\\자료\\out\\v2/status.txt"));
                let value = $lane::relative_in(root, path);
                bytes += black_box(value.bytes()).len();
            }
            bytes
        }};
    }
    match (cell, lane) {
        ("visible_L", "hand") => {
            let items = items!(hand);
            measure(cell, rounds, 1, lane, || visible!(hand, &items));
        }
        ("visible_L", "pruv") => {
            let items = items!(pruv);
            measure(cell, rounds, 1, lane, || visible!(pruv, &items));
        }
        ("relative_M", "hand") => measure(cell, rounds, 100_000, lane, || relative!(hand)),
        ("relative_M", "pruv") => measure(cell, rounds, 100_000, lane, || relative!(pruv)),
        _ => panic!("unknown performance cell"),
    }
    println!("{{\"lane\":\"rss_{lane}\",\"n\":\"{cell}\",\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" => cases!(hand, std::fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, std::fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: hand|pruv <cases> | perf <rounds> <cell> hand|pruv"),
    }
}
