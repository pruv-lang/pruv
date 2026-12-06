#[path = "hand/screenkeyflow.rs"]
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


type OnKey = fn(bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, i64,
                bool, bool, bool, bool, bool, bool, &str, &str) -> i64;

#[derive(Clone, Copy)]
struct Event<'a> {
    code: &'a str,
    key: &'a str,
    flags: u32,
    number: i64,
}

impl Event<'_> {
    fn flag(&self, bit: u32) -> bool {
        self.flags & (1 << bit) != 0
    }

    fn on_key(self, f: OnKey) -> i64 {
        f(self.flag(0), self.flag(1), self.flag(2), self.flag(3), self.flag(4),
          self.flag(5), self.flag(6), self.flag(7), self.flag(8), self.flag(9), self.number,
          self.flag(10), self.flag(11), self.flag(12), self.flag(13), self.flag(14),
          self.flag(15), self.code, self.key)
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

macro_rules! answer {
    ($port:ident, $kind:expr, $e:ident) => {
        match $kind {
            "I" => i64::from($port::input_ready($e.flag(0), $e.flag(1), $e.flag(2), $e.number)),
            "P" => i64::from($port::pointer_ready($e.flag(0), $e.flag(1), $e.flag(2), $e.number, $e.flag(3))),
            "H" => $port::host_code_index($e.code, $e.flag(0), $e.flag(1)),
            "M" => i64::from($port::holds_paste_modifier($e.code, $e.flag(0), $e.flag(1))),
            "R" => $port::release_plan($e.flag(0), $e.flag(1)),
            "V" => $port::paste_plan($e.flag(0), $e.flag(1), $e.flag(2)),
            "K" => $e.on_key($port::on_key),
            _ => panic!("unknown case kind"),
        }
    };
}

fn cases() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_ascii_whitespace();
        let kind = words.next().unwrap();
        let code = decode(words.next().unwrap());
        let key = decode(words.next().unwrap());
        let event = Event {
            code: &code, key: &key,
            flags: words.next().unwrap().parse().unwrap(),
            number: words.next().unwrap().parse().unwrap(),
        };
        assert!(words.next().is_none());
        writeln!(out, "{} {}", answer!(hand, kind, event), answer!(pruv, kind, event))?;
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
    let second = if cfg!(hand_only) { "hand (second lane)" } else { "Pruv" };
    println!("{name}: hand {h:.2} ns/call, {second} {p:.2} ns/call, ratio {:.2}x, allocations/call {ha:.3}/{pa:.3}", p / h);
}


fn perf(rounds: usize, calls: usize) {
    let base = 1 | 2 | 8 | 16 | 64 | 128;
    let mixed = [
        ("KeyA", "a", 1 | 4 | 8, 0),
        ("KeyA", "한", base, 0),
        ("KeyF", "f", base | (1 << 12), 0),
        ("KeyV", "v", base | (1 << 12), 0),
        ("ShiftLeft", "Shift", base, 0),
        ("ControlRight", "Control", base, 0),
        ("KeyA", "Process", base, 229),
        ("KeyA", "a", base | (1 << 11), 0),
        ("ArrowLeft", "ArrowLeft", base | 4 | (1 << 14), 0),
    ].map(|(code, key, flags, number)| Event { code, key, flags, number });
    let codes = ["KeyA", "MetaLeft", "MetaRight", "OSLeft", "OSRight", "ControlLeft",
                 "ControlRight", "ShiftLeft", "ArrowRight", "", "MetaLeftx", "AltRight", "Space"];
    let host: Vec<_> = (0..4096).map(|i| Event {
        code: codes[i % codes.len()], key: "", flags: (i % 4) as u32, number: 0,
    }).collect();
    let release = [0, 1, 2, 3].map(|flags| Event { code: "", key: "", flags, number: 0 });
    cell("on_key M", &mixed, rounds, calls,
        |e| answer!(hand, "K", e), |e| answer!(pruv, "K", e));
    cell("host_code_index L", &host, rounds, calls,
        |e| answer!(hand, "H", e), |e| answer!(pruv, "H", e));
    cell("release_plan tiny", &release, rounds, calls,
        |e| answer!(hand, "R", e), |e| answer!(pruv, "R", e));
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
