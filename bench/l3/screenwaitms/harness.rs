type Input = (String, i64, String, i64, String);
type Output = i64;

fn decode(encoded: &str) -> String {
    let bytes = (0..encoded.len()).step_by(2)
        .map(|at| u8::from_str_radix(&encoded[at..at + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn read_input(line: &str) -> Input {
    let fields: Vec<_> = line.split('\t').collect();
    let [command, media_kind, media, asset_kind, asset] = fields[..] else {
        panic!("invalid screen command");
    };
    (decode(command), media_kind.parse().unwrap(), decode(media), asset_kind.parse().unwrap(), decode(asset))
}

fn hand_call(input: &Input) -> Output {
    let (command, media_kind, media, asset_kind, asset) = input;
    hand::screen_command_wait_ms(command, *media_kind, media, *asset_kind, asset)
}
fn port_call(input: &Input) -> Output {
    let (command, media_kind, media, asset_kind, asset) = input;
    port::screen_command_wait_ms(command, *media_kind, media, *asset_kind, asset)
}

fn print_output(out: Output) {
    println!("{out}");
}

#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn added(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ENABLED.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn measure(cases: &[Input], call: impl Fn(&Input) -> Output) {
    let repetitions = 4_000_000 / cases.len();
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for input in cases {
            black_box(call(black_box(input)));
        }
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    let count = cases.len() * repetitions;
    assert_eq!(LIVE.load(Relaxed), 0);
    println!("{} {} {}", elapsed.as_nanos() as f64 / count as f64,
             ALLOCS.load(Relaxed) as f64 / count as f64, PEAK.load(Relaxed));
}

fn main() {
    let cases: Vec<Input> = io::stdin().lock().lines()
        .map(|line| read_input(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => cases.iter().for_each(|input| print_output(hand_call(input))),
        Some("port") => cases.iter().for_each(|input| print_output(port_call(input))),
        Some("time-hand") => measure(&cases, hand_call),
        Some("time-port") => measure(&cases, port_call),
        _ => panic!("expected hand, port, time-hand, or time-port"),
    }
}
