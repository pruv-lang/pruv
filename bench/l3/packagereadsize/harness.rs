#[path = "@MODULE@"]
mod solution;

use solution::request_length;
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

fn scripted_read(
    out: &mut impl Write,
    origin: usize,
    length: usize,
    limits: impl Iterator<Item = usize>,
) -> io::Result<()> {
    let mut bytes = vec![0; length];
    let mut done = 0;
    for limit in limits {
        if done >= length {
            break;
        }
        let requested = request_length(length, done);
        let absolute = origin + done;
        let actual = limit.min(requested).min(length - done);
        if done > 0 {
            write!(out, ";")?;
        }
        write!(out, "{done},{absolute},{requested},{actual}")?;
        if actual == 0 {
            return writeln!(out, "|bad-zip");
        }
        for (i, byte) in bytes[done..done + actual].iter_mut().enumerate() {
            *byte = ((absolute + i) % 251) as u8;
        }
        done += actual;
    }
    assert!(done >= length, "script ended early");
    write!(out, "|")?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in bytes {
        out.write_all(&[HEX[(byte >> 4) as usize], HEX[(byte & 15) as usize]])?;
    }
    writeln!(out)
}

fn check(inputs: impl BufRead) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in inputs.lines() {
        let row = line?;
        let mut fields = row.split_ascii_whitespace();
        let mode = fields.next().unwrap();
        let mut numbers = fields.map(|word| word.parse::<usize>().unwrap());
        let first = numbers.next().unwrap();
        let second = numbers.next().unwrap();
        match mode {
            "size" => {
                assert!(second <= first && numbers.next().is_none());
                writeln!(out, "{}", request_length(first, second))?;
            }
            "read" => scripted_read(&mut out, first, second, numbers)?,
            _ => panic!("unknown fixture kind {mode}"),
        }
    }
    out.flush()
}

fn smoke(inputs: impl BufRead) -> io::Result<()> {
    let mut cases = Vec::new();
    for line in inputs.lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        if fields.next() == Some("size") {
            let length: usize = fields.next().unwrap().parse().unwrap();
            let done: usize = fields.next().unwrap().parse().unwrap();
            assert!(done <= length);
            cases.push((length, done));
        }
    }
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    let began = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..4096 {
        for &(length, done) in black_box(cases.as_slice()) {
            checksum = checksum.wrapping_add(request_length(length, done));
        }
    }
    let elapsed = began.elapsed().as_nanos();
    let allocations = ALLOCATIONS.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    println!("{elapsed} {} {allocations} {peak} {}", black_box(checksum), peak - live);
    Ok(())
}

fn main() -> io::Result<()> {
    let inputs = io::stdin().lock();
    if std::env::args().nth(1).as_deref() == Some("smoke") {
        smoke(inputs)
    } else {
        check(inputs)
    }
}
