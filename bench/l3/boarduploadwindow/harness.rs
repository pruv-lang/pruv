#[path = "@MODULE@"]
mod solution;

use solution::{chunk_bytes, slice_end};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn track(size: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() {
            track(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(pointer, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

enum Case {
    Chunk(usize),
    End { offset: usize, chunk: usize },
}

impl Case {
    fn evaluate(&self) -> usize {
        match *self {
            Self::Chunk(requested) => chunk_bytes(requested),
            Self::End { offset, chunk } => slice_end(offset, chunk),
        }
    }
}

fn main() -> io::Result<()> {
    let cases: Vec<Case> = io::stdin().lock().lines().map(|line| {
        let line = line.unwrap();
        let (operation, operands) = line.split_once(' ').unwrap();
        match operation {
            "chunk" => Case::Chunk(operands.parse().unwrap()),
            "end" => {
                let (offset, chunk) = operands.split_once(' ').unwrap();
                Case::End { offset: offset.parse().unwrap(), chunk: chunk.parse().unwrap() }
            }
            _ => panic!("unknown operation {operation}"),
        }
    }).collect();
    match std::env::args().nth(1).as_deref() {
        Some("chunk") => {
            let prepared: Vec<_> = cases.into_iter().map(|case| {
                let Case::Chunk(requested) = case else { panic!("expected chunk case") };
                requested
            }).collect();
            smoke(&prepared, |&requested| chunk_bytes(requested));
        }
        Some("end") => {
            let prepared: Vec<_> = cases.into_iter().map(|case| {
                let Case::End { offset, chunk } = case else { panic!("expected end case") };
                (offset, chunk)
            }).collect();
            smoke(&prepared, |&(offset, chunk)| slice_end(offset, chunk));
        }
        _ => {
            let mut out = io::BufWriter::new(io::stdout().lock());
            for case in cases {
                writeln!(out, "{}", case.evaluate())?;
            }
            out.flush()?;
        }
    }
    Ok(())
}

fn smoke<T>(cases: &[T], evaluate: impl Fn(&T) -> usize) {
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    let began = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..4096 {
        for case in black_box(cases) {
            checksum = checksum.wrapping_add(evaluate(case));
        }
    }
    let elapsed = began.elapsed().as_nanos();
    let allocations = ALLOCATIONS.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    println!("{elapsed} {} {allocations} {peak} {}", black_box(checksum), peak - live);
}
