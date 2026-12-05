#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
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
        System.dealloc(ptr, layout);
    }
}
#[global_allocator]
static ALLOCATOR: Counter = Counter;

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl Input<'_> {
    fn integer(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }

    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }


    fn flag(&mut self) -> bool { self.integer() != 0 }
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! calls {
    ($name:ident ( $($arg:expr),* $(,)? )) => {{
        let h = hand::$name($($arg),*);
        let p = pruv::$name($($arg),*);
        (h, p)
    }};
}
macro_rules! scalar {
    ($name:ident ( $($arg:expr),* $(,)? )) => {{
        let (h, p) = calls!($name($($arg),*));
        ((h as i64).to_string(), (p as i64).to_string())
    }};
}

macro_rules! columns {
    ($name:ident ( $($arg:expr),* $(,)? )) => {{
        let (h, p) = calls!($name($($arg),*));
        (format!("[{}]", show(h.as_slice())), format!("[{}]", show(p.as_slice())))
    }};
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

macro_rules! strings {
    ($name:ident ($($arg:expr),*)) => {{
        let (h, p) = calls!($name($($arg),*));
        #[cfg(pruv_llvm)]
        let bytes = p.as_slice();
        #[cfg(not(pruv_llvm))]
        let bytes = p.as_bytes();
        assert!(std::str::from_utf8(bytes).is_ok(), "generated text is invalid UTF-8");
        (hex(h.as_bytes()), hex(bytes))
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let (h, p) = match input.0.next().unwrap() {
            "group_code" => {
                let kind = input.string();
                scalar!(group_code(&kind))
            }
            "clip_chars" => {
                let text = input.string();
                strings!(clip_chars(&text))
            }
            "reply_line" => {
                let text = input.string();
                strings!(reply_line(&text))
            }
            "error_line" => {
                let text = input.string();
                strings!(error_line(&text))
            }
            "done_key_fits" => {
                let (host, session, suffix) = (input.string(), input.string(), input.integer());
                scalar!(done_key_fits(&host, &session, suffix))
            }
            "done_key" => {
                let (host, session, suffix, digest) =
                    (input.string(), input.string(), input.integer(), input.string());
                strings!(done_key(&host, &session, suffix, &digest))
            }
            "passes_prefs" => {
                let kind = input.string();
                let (approval, question, issues, minor, mode, participated) =
                    (input.flag(), input.flag(), input.flag(), input.flag(), input.integer(), input.flag());
                scalar!(passes_prefs(&kind, approval, question, issues, minor, mode, participated))
            }
            "body_key_code" => {
                let (kind, prefs) = (input.string(), input.flag());
                scalar!(body_key_code(&kind, prefs))
            }
            "push_plan" => {
                let (kind, prefs, content, channels) =
                    (input.string(), input.flag(), input.integer(), input.flag());
                let (session, line, event, outcome) =
                    (input.flag(), input.flag(), input.flag(), input.flag());
                columns!(push_plan(&kind, prefs, content, channels, session, line, event, outcome))
            }
            "push_title" => {
                let (title, prefs, include, content) =
                    (input.string(), input.flag(), input.flag(), input.integer());
                strings!(push_title(&title, prefs, include, content))
            }
            "progress_fields" => {
                let (steps, step) = (input.flag(), input.string());
                scalar!(progress_fields(steps, &step))
            }
            name => panic!("unknown entry {name}"),
        };
        println!("{h}\t{p}");
    }
}

fn measure<T>(calls: usize, mut call: impl FnMut() -> T) -> (f64, f64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 0..calls { black_box(call()); }
    let nanos = start.elapsed().as_secs_f64() * 1e9 / calls as f64;
    (nanos, (ALLOCS.load(Relaxed) - before) as f64 / calls as f64)
}

fn perf<T, U>(label: &str, rounds: usize, calls: usize, mut hand: impl FnMut() -> T,
              mut pruv: impl FnMut() -> U) {
    black_box(hand());
    black_box(pruv());
    let mut ratios = Vec::new();
    for round in 0..rounds {
        let (h, p);
        if round % 2 == 0 {
            h = measure(calls, &mut hand);
            p = measure(calls, &mut pruv);
        } else {
            p = measure(calls, &mut pruv);
            h = measure(calls, &mut hand);
        }
        ratios.push(p.0 / h.0);
        println!("{label} round {} hand {:.1} ns {:.2} allocs, Pruv {:.1} ns {:.2} allocs, ratio {:.3}",
                 round + 1, h.0, h.1, p.0, p.1, p.0 / h.0);
    }
    ratios.sort_by(f64::total_cmp);
    println!("{label} median Pruv/hand {:.3}", ratios[ratios.len() / 2]);
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => cases(),
        Some("perf") => {
            let rounds = args.next().unwrap().parse().unwrap();
            let fence = "  ```rs\r\n**code**\n~~~\n";
            let visible = " > ## 3. [한글 preview](url)  A__B\u{3000}😀";
            for (label, repeats, calls) in [("reply_line M", 30, 10000), ("reply_line L", 3000, 300)] {
                let text = fence.repeat(repeats) + visible;
                perf(label, rounds, calls, || hand::reply_line(black_box(&text)),
                     || pruv::reply_line(black_box(&text)));
            }
            let text = " \u{feff}".repeat(400) + &"한😀a".repeat(120) + " ".repeat(200).as_str();
            perf("clip_chars M", rounds, 10000, || hand::clip_chars(black_box(&text)),
                 || pruv::clip_chars(black_box(&text)));
            perf("push_plan M", rounds, 100000,
                 || hand::push_plan(black_box("result"), true, 2, true, true, true, true, false),
                 || pruv::push_plan(black_box("result"), true, 2, true, true, true, true, false));
        }
        _ => panic!("expected cases or perf"),
    }
}
