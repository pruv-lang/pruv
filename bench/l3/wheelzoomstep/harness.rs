#[derive(Clone, Copy)]
struct Event {
    delta: f64,
    at: f64,
    mode: i64,
    ctrl: bool,
    meta: bool,
    excluded: bool,
    prevented: bool,
    has_view: bool,
    view_is_main: bool,
    browser_panel: bool,
}

struct Input {
    has_reported: bool,
    reported: f64,
    mac: bool,
    events: Vec<Event>,
}

fn read_input(line: &str) -> Input {
    let mut fields = line.split_whitespace();
    let mut next = || fields.next().unwrap();
    let flag = |value: &str| value == "1";
    let has_reported = flag(next());
    let reported = next().parse().unwrap();
    let mac = flag(next());
    let length: usize = next().parse().unwrap();
    let events = (0..length)
        .map(|_| Event {
            delta: f64::from_bits(u64::from_str_radix(next(), 16).unwrap()),
            at: next().parse().unwrap(),
            mode: next().parse().unwrap(),
            ctrl: flag(next()),
            meta: flag(next()),
            excluded: flag(next()),
            prevented: flag(next()),
            has_view: flag(next()),
            view_is_main: flag(next()),
            browser_panel: flag(next()),
        })
        .collect();
    assert!(fields.next().is_none());
    Input {
        has_reported,
        reported,
        mac,
        events,
    }
}

#[derive(Debug, Clone, Copy)]
struct Observation {
    pixels: f64,
    direction: i64,
    at: f64,
    has_pending: bool,
    pending: f64,
    prevent: bool,
    action: i64,
    factor: f64,
}

// The same host initializes each fixture and feeds back the returned state
// without changing the reported factor before an acknowledgement.
macro_rules! sequence {
    ($name:ident, $kernel:ident) => {
        fn $name(input: &Input, mut observe: impl FnMut(Observation)) {
            let mut state = $kernel::ScalarState {
                pixels: 0.0,
                direction: 0,
                at: 0.0,
                has_pending: false,
                pending: 0.0,
            };
            for &event in &input.events {
                let out = $kernel::observe(
                    state,
                    input.has_reported,
                    input.reported,
                    $kernel::Event {
                        delta: event.delta,
                        at: event.at,
                        mode: event.mode,
                        ctrl: event.ctrl,
                        meta: event.meta,
                        mac: input.mac,
                        excluded: event.excluded,
                        prevented: event.prevented,
                        has_view: event.has_view,
                        view_is_main: event.view_is_main,
                        browser_panel: event.browser_panel,
                    },
                );
                state = out.state;
                observe(Observation {
                    pixels: state.pixels,
                    direction: state.direction,
                    at: state.at,
                    has_pending: state.has_pending,
                    pending: state.pending,
                    prevent: out.prevent,
                    action: out.action,
                    factor: out.factor,
                });
            }
        }
    };
}
sequence!(hand_run, hand);
sequence!(port_run, port);

fn print_output(input: &Input, run: impl Fn(&Input, &mut dyn FnMut(Observation))) {
    let mut first = true;
    run(input, &mut |out| {
        if !first {
            print!(" | ");
        }
        first = false;
        print!(
            "{:016x} {} {:016x} ",
            out.pixels.to_bits(),
            out.direction,
            out.at.to_bits()
        );
        if out.has_pending {
            print!("{:016x}", out.pending.to_bits());
        } else {
            print!("-");
        }
        if out.prevent {
            print!(" P");
        }
        match out.action {
            0 => (),
            1 => print!(" I"),
            -1 => print!(" O"),
            2 => print!(" S{:016x}", out.factor.to_bits()),
            action => panic!("unexpected wheel action {action}"),
        }
    });
    println!();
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

fn measure(input: &Input, run: impl Fn(&Input)) {
    let repetitions = 2_000_000 / input.events.len();
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        run(black_box(input));
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    let count = repetitions * input.events.len();
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "{} {} {}",
        elapsed.as_nanos() as f64 / count as f64,
        ALLOCS.load(Relaxed),
        PEAK.load(Relaxed)
    );
}

fn main() {
    let inputs: Vec<_> = io::stdin()
        .lock()
        .lines()
        .map(|line| read_input(&line.unwrap()))
        .collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => inputs
            .iter()
            .for_each(|input| print_output(input, |input, observer| hand_run(input, observer))),
        Some("port") => inputs
            .iter()
            .for_each(|input| print_output(input, |input, observer| port_run(input, observer))),
        Some("time-hand") => measure(&inputs[0], |input| {
            hand_run(input, |out| {
                black_box(out);
            })
        }),
        Some("time-port") => measure(&inputs[0], |input| {
            port_run(input, |out| {
                black_box(out);
            })
        }),
        _ => panic!("expected hand, port, time-hand, or time-port"),
    }
}
