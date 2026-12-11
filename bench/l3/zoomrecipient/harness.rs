#[derive(Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct Tab {
    closed: bool,
    suspended: bool,
    leased: bool,
    destroyed: bool,
    shown: bool,
    focused: bool,
    covered: bool,
    bounds: Option<Bounds>,
    used: f64,
}

struct Input {
    active: bool,
    has_host: bool,
    dead_host: bool,
    origin_x: f64,
    origin_y: f64,
    cursor_x: f64,
    cursor_y: f64,
    tabs: Vec<Tab>,
}

fn read_input(line: &str) -> Input {
    let mut fields = line.split_whitespace();
    let mut next = || fields.next().unwrap();
    let flag = |value: &str| value == "1";
    let number = |value: &str| value.parse::<f64>().unwrap();
    let active = flag(next());
    let has_host = flag(next());
    let dead_host = flag(next());
    let origin_x = number(next());
    let origin_y = number(next());
    let cursor_x = number(next());
    let cursor_y = number(next());
    let length: usize = next().parse().unwrap();
    let tabs = (0..length)
        .map(|_| {
            let closed = flag(next());
            let suspended = flag(next());
            let leased = flag(next());
            let destroyed = flag(next());
            let shown = flag(next());
            let focused = flag(next());
            let covered = flag(next());
            let has_bounds = flag(next());
            let used = number(next());
            let bounds = Bounds {
                x: number(next()),
                y: number(next()),
                width: number(next()),
                height: number(next()),
            };
            Tab {
                closed,
                suspended,
                leased,
                destroyed,
                shown,
                focused,
                covered,
                bounds: has_bounds.then_some(bounds),
                used,
            }
        })
        .collect();
    assert!(fields.next().is_none());
    Input {
        active,
        has_host,
        dead_host,
        origin_x,
        origin_y,
        cursor_x,
        cursor_y,
        tabs,
    }
}

trait Observer {
    fn read<T>(&mut self, code: usize, value: T) -> T;
}

#[derive(Default)]
struct Trace(Vec<usize>);
impl Observer for Trace {
    fn read<T>(&mut self, code: usize, value: T) -> T {
        self.0.push(code);
        value
    }
}

struct NoTrace;
impl Observer for NoTrace {
    fn read<T>(&mut self, _code: usize, value: T) -> T {
        value
    }
}

// Compile the same host adapter against the two scalar decision interfaces.
macro_rules! selector {
    ($name:ident, $kernel:ident) => {
        fn $name<'a>(input: &'a Input, trace: &mut impl Observer) -> Option<&'a Tab> {
            let mut winner: Option<(usize, &Tab)> = None;
            for (i, tab) in input.tabs.iter().enumerate() {
                let tab = trace.read(10 + i, tab);
                if !$kernel::can_probe(tab.closed, tab.suspended, tab.leased) {
                    continue;
                }
                if !$kernel::can_read_shown(trace.read(20 + i, tab.destroyed))
                    || !trace.read(30 + i, tab.shown)
                {
                    continue;
                }
                if let Some((previous, selected)) = winner {
                    if !$kernel::replaces(
                        trace.read(40 + i, tab.used),
                        trace.read(40 + previous, selected.used),
                    ) {
                        continue;
                    }
                }
                winner = Some((i, tab));
            }
            let (i, tab) = winner?;
            if !$kernel::needs_focus(input.active) || trace.read(50 + i, tab.focused) {
                return Some(tab);
            }
            if !$kernel::needs_host(tab.bounds.is_some(), tab.covered, input.has_host)
                || trace.read(60, input.dead_host)
            {
                return None;
            }
            let bounds = tab.bounds?;
            let (origin_x, origin_y) = trace.read(61, (input.origin_x, input.origin_y));
            let (cursor_x, cursor_y) = trace.read(62, (input.cursor_x, input.cursor_y));
            $kernel::hit(
                $kernel::Bounds {
                    x: bounds.x,
                    y: bounds.y,
                    width: bounds.width,
                    height: bounds.height,
                },
                origin_x,
                origin_y,
                cursor_x,
                cursor_y,
            )
            .then_some(tab)
        }
    };
}

selector!(hand_select, hand);
selector!(port_select, port);

fn print_output(input: &Input, selection: Option<&Tab>, trace: Trace) {
    let index = selection.map_or(-1, |tab| {
        input
            .tabs
            .iter()
            .position(|candidate| std::ptr::eq(candidate, tab))
            .unwrap() as i64
    });
    print!("{index}");
    for code in trace.0 {
        print!(" {code}");
    }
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

fn measure<'a>(input: &'a Input, select: impl Fn(&'a Input, &mut NoTrace) -> Option<&'a Tab>) {
    let count = 2_000_000;
    let mut observer = NoTrace;
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..count {
        black_box(select(black_box(input), &mut observer));
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "{} {} {}",
        elapsed.as_nanos() as f64 / f64::from(count),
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
        Some("hand") => inputs.iter().for_each(|input| {
            let mut trace = Trace::default();
            print_output(input, hand_select(input, &mut trace), trace);
        }),
        Some("port") => inputs.iter().for_each(|input| {
            let mut trace = Trace::default();
            print_output(input, port_select(input, &mut trace), trace);
        }),
        Some("time-hand") => measure(&inputs[0], hand_select),
        Some("time-port") => measure(&inputs[0], port_select),
        _ => panic!("expected hand, port, time-hand, or time-port"),
    }
}
