#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;
use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: Counter = Counter;

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

struct Packet<'a>(std::str::Split<'a, char>);
impl Packet<'_> {
    fn get(&mut self) -> &str { self.0.next().unwrap() }
    fn count(&mut self) -> usize { self.get().parse().unwrap() }
    fn text(&mut self) -> String {
        let hex = self.get();
        assert_eq!(hex.len() % 2, 0);
        String::from_utf8((0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()).unwrap()
    }
}

fn measure<T>(
    rounds: usize, call: impl Fn() -> T, format: impl Fn(T) -> String, checksum: impl Fn(T) -> u64,
) -> String {
    if rounds == 0 { return format(call()); }
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = 0;
    for _ in 0..rounds {
        sum = u64::wrapping_add(sum, checksum(black_box(call())));
    }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    format!("{ns} {allocations} {sum}")
}

fn hex(s: &str) -> String {
    let mut out = String::new();
    for byte in s.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

macro_rules! candidates {
    ($m:ident, $p:ident) => {
        (0..$p.count()).map(|i| $m::CandList {
            kind: match i {
                0 => $m::CandKind::Detected,
                1 => $m::CandKind::Ports,
                2 => $m::CandKind::Recent,
                _ => unreachable!(),
            },
            urls: (0..$p.count()).map(|_| $p.text()).collect(),
        }).collect::<Vec<_>>()
    };
}

macro_rules! lane {
    ($m:ident, $line:expr, $rounds:expr) => {{
        let mut p = Packet($line.split('\t'));
        let op = p.0.next().unwrap();
        let typed = p.text();
        match op {
            "C" => {
                let text = p.text();
                measure($rounds, || $m::contains_ci(black_box(&text), black_box(&typed)),
                        |hit| u8::from(hit).to_string(), u64::from)
            }
            "G" => {
                let local = candidates!($m, p);
                measure($rounds, || $m::candidate_groups(black_box(&local), black_box(&typed)),
                    |groups| groups.iter().map(|group| {
                        let kind = match group.kind {
                            $m::CandKind::Detected => 0,
                            $m::CandKind::Ports => 1,
                            $m::CandKind::Recent => 2,
                        };
                        format!("{kind}:{}", group.urls.iter().map(|url| hex(url)).collect::<Vec<_>>().join(","))
                    }).collect::<Vec<_>>().join(";"),
                    |groups| groups.iter().map(|group| group.urls.len() as u64).sum())
            }
            "S" => {
                let tabs = (0..p.count()).map(|_| $m::TabFacts {
                    shown: p.get() == "1", title: p.text(), url: p.text(),
                }).collect::<Vec<_>>();
                let marks = (0..p.count()).map(|_| $m::Mark { title: p.text(), url: p.text() }).collect::<Vec<_>>();
                let history = (0..p.count()).map(|_| $m::Mark { title: p.text(), url: p.text() }).collect::<Vec<_>>();
                let local = candidates!($m, p);
                measure($rounds, || $m::suggest_groups(
                            black_box(&typed), black_box(&tabs), black_box(&marks), black_box(&history), black_box(&local)),
                    |rows| rows.iter().map(|row| {
                        let kind = match row.kind {
                            $m::SuggestKind::Tab => 0,
                            $m::SuggestKind::Bookmark => 1,
                            $m::SuggestKind::History => 2,
                            $m::SuggestKind::Local => 3,
                        };
                        format!("{kind}:{}", row.source)
                    }).collect::<Vec<_>>().join(","),
                    |rows| rows.iter().map(|row| u64::from(row.source) + 1).sum())
            }
            _ => panic!("unknown operation {op}"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mut lines = io::stdin().lock().lines();
    if args[1] == "perf" {
        let line = lines.next().unwrap().unwrap();
        let rounds = args[3].parse::<usize>().unwrap();
        let result = match args[2].as_str() {
            "hand" => lane!(hand, line, rounds),
            "pruv" => lane!(sol, line, rounds),
            _ => panic!("unknown lane"),
        };
        println!("{result}");
    } else {
        for line in lines {
            let line = line.unwrap();
            println!("{}\t{}", lane!(hand, line, 0), lane!(sol, line, 0));
        }
    }
}
