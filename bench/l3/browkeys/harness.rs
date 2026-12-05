#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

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

#[global_allocator]
static ALLOCATOR: Counter = Counter;

type Browser = fn(&str, &str, bool, bool, bool, bool, bool, bool, i64, bool) -> i64;
type Accelerator = fn(&str, &str, bool, bool, bool, bool, bool) -> Result<String, i64>;

#[derive(Clone, Copy)]
struct Event<'a> {
    key: &'a str,
    code: &'a str,
    flags: u32,
    key_code: i64,
}

impl Event<'_> {
    fn flag(&self, bit: u32) -> bool {
        self.flags & (1 << bit) != 0
    }

    fn browser(&self, f: Browser) -> i64 {
        f(self.key, self.code, self.flag(0), self.flag(1), self.flag(2), self.flag(3),
            self.flag(4), self.flag(5), self.key_code, self.flag(6))
    }

    fn accelerator(&self, f: Accelerator) -> Result<String, i64> {
        f(self.code, self.key, self.flag(0), self.flag(1), self.flag(2), self.flag(3), self.flag(4))
    }
}

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn show(out: &mut impl Write, answer: Result<String, i64>) -> io::Result<()> {
    match answer {
        Ok(value) => {
            write!(out, "O")?;
            for byte in value.bytes() {
                write!(out, "{byte:02x}")?;
            }
            Ok(())
        }
        Err(code) => write!(out, "E{code}"),
    }
}

fn cases() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_ascii_whitespace();
        let kind = words.next().unwrap();
        let key = decode(words.next().unwrap());
        let code = decode(words.next().unwrap());
        let event = Event {
            key: &key, code: &code,
            flags: words.next().unwrap().parse().unwrap(),
            key_code: words.next().unwrap().parse().unwrap(),
        };
        assert!(words.next().is_none());
        match kind {
            "B" => writeln!(out, "{} {}", event.browser(hand::browser_key_action),
                event.browser(pruv::browser_key_action))?,
            "A" => {
                show(&mut out, event.accelerator(hand::accelerator_of))?;
                write!(out, " ")?;
                show(&mut out, event.accelerator(pruv::accelerator_of))?;
                writeln!(out)?;
            }
            _ => panic!("unknown case kind"),
        }
    }
    out.flush()
}

fn measure<T>(events: &[Event], calls: usize, run: &impl Fn(Event) -> T) -> (f64, f64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for i in 0..calls {
        black_box(run(black_box(events[i % events.len()])));
    }
    let elapsed = start.elapsed().as_nanos() as f64;
    let allocations = ALLOCS.load(Relaxed) - before;
    (elapsed / calls as f64, allocations as f64 / calls as f64)
}

fn cell<T>(name: &str, events: &[Event], rounds: usize, calls: usize,
           hand: impl Fn(Event) -> T, pruv: impl Fn(Event) -> T) {
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    measure(events, calls.min(10_000), &hand);
    measure(events, calls.min(10_000), &pruv);
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            let h = measure(events, calls, &hand);
            (h, measure(events, calls, &pruv))
        } else {
            let p = measure(events, calls, &pruv);
            (measure(events, calls, &hand), p)
        };
        hand_times.push(h);
        pruv_times.push(p);
    }
    hand_times.sort_by(|a, b| a.0.total_cmp(&b.0));
    pruv_times.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (h, ha) = hand_times[rounds / 2];
    let (p, pa) = pruv_times[rounds / 2];
    println!("{name} M: hand {h:.2} ns/call, Pruv {p:.2} ns/call, ratio {:.2}x, allocations/call {ha:.3}/{pa:.3}", p / h);
}

fn perf(rounds: usize, calls: usize) {
    let events = |rows: &[(&'static str, &'static str, u32, i64)]| -> Vec<Event<'static>> {
        rows.iter().map(|&(key, code, flags, key_code)| Event { key, code, flags, key_code }).collect()
    };
    let browser = events(&[
        ("R", "KeyR", 3, 0), ("F5", "F5", 4, 0), ("L", "KeyL", 4, 0),
        ("ArrowLeft", "ArrowLeft", 8, 0), ("ArrowRight", "ArrowRight", 72, 0),
        ("}", "BracketRight", 19, 0), ("Tab", "Tab", 21, 0),
        ("î", "KeyI", 11, 0), ("F12", "F12", 0, 0), ("r", "KeyR", 3, 229),
        ("ARROWLEFTx", "ArrowLeft", 8, 0), ("unknown", "Other", 0, 0),
        ("arrowlefx", "Other", 8, 0), ("F5", "F5", 3, 0),
    ]);
    let capture = events(&[
        ("A", "KeyA", 3, 0), ("b", "KeyB", 4, 0), ("-", "Minus", 12, 0),
        ("Enter", "Enter", 31, 0), ("x", "Digit0", 14, 0), ("1", "Numpad1", 16, 0),
        ("F24", "F24", 2, 0), ("F1", "F1", 28, 0), ("+", "Equal", 7, 0),
        (" ", "Space", 18, 0), ("AltGraph", "AltRight", 8, 0), ("x", "F25", 4, 0),
    ]);
    cell("browser_key_action", &browser, rounds, calls,
        |event| event.browser(hand::browser_key_action),
        |event| event.browser(pruv::browser_key_action));
    cell("accelerator_of", &capture, rounds, calls,
        |event| event.accelerator(hand::accelerator_of),
        |event| event.accelerator(pruv::accelerator_of));
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => {
            perf(args[2].parse().unwrap(), args[3].parse().unwrap());
            Ok(())
        }
        _ => panic!("expected cases or perf"),
    }
}
