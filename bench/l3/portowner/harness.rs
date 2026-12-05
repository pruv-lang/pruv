#[path = "hand/portowner.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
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
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unhex(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(value: &[u8]) -> String {
    if value.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in value { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn csv(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    let mut out = String::new();
    for (i, value) in values.iter().enumerate() {
        if i != 0 { out.push(','); }
        write!(out, "{value}").unwrap();
    }
    out
}

trait Values<T> {
    fn values(&self) -> &[T];
}

impl<T> Values<T> for Vec<T> {
    fn values(&self) -> &[T] { self.as_slice() }
}

impl Values<u8> for String {
    fn values(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(llvm)]
impl<T: Copy> Values<T> for pruv::pruv_owned::PruvOwned<T> {
    fn values(&self) -> &[T] { self.as_slice() }
}

type Parser<R> = fn(&str) -> R;

fn cases<R: Values<i64>, S: Values<u8>>(lsof: Parser<R>, windows: Parser<R>, user: fn(&str, &str) -> S) {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let op = fields.next().unwrap();
        let text = unhex(fields.next().unwrap());
        let result = match op {
            "lsof" => csv(lsof(&text).values()),
            "windows" => csv(windows(&text).values()),
            "user" => hex(user(&text, &unhex(fields.next().unwrap())).values()),
            _ => panic!("unknown operation {op}"),
        };
        assert!(fields.next().is_none());
        println!("{result}");
    }
}

fn perf<R: Values<i64>>(lsof: Parser<R>, windows: Parser<R>, cell: &str, iterations: u64) {
    let (parser, processes): (Parser<R>, usize) = match cell {
        "lsof-M" => (lsof, 5),
        "lsof-L" => (lsof, 500),
        "windows-M" => (windows, 5),
        _ => panic!("unknown timing cell {cell}"),
    };
    let mut text = String::new();
    for i in 1..=processes {
        if cell == "windows-M" {
            write!(text, "{i}\tÉditeur.EXE\tDOMAIN\tUSER\r\n").unwrap();
        } else {
            write!(text, "p{i}\ncÉditeur\nu501\n").unwrap();
        }
    }
    let start_allocs = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..iterations {
        let rows = black_box(parser(black_box(&text)));
        let rows = rows.values();
        checksum += rows.len() as u64 + *rows.last().unwrap() as u64;
    }
    let elapsed = start.elapsed();
    let allocations = ALLOCS.load(Relaxed) - start_allocs;
    println!("{} {} {checksum}", elapsed.as_nanos() as f64 / iterations as f64,
        allocations as f64 / iterations as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" if args.len() == 2 => cases(hand::parse_lsof, hand::parse_windows, hand::windows_user),
        "hand" => perf(hand::parse_lsof, hand::parse_windows, &args[2], args[3].parse().unwrap()),
        #[cfg(not(hand_only))]
        "pruv" if args.len() == 2 => cases(pruv::parse_lsof, pruv::parse_windows, pruv::windows_user),
        #[cfg(not(hand_only))]
        "pruv" => perf(pruv::parse_lsof, pruv::parse_windows, &args[2], args[3].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
