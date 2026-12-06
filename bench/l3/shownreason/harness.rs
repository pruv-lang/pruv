#[path = "hand/shownreason.rs"]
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

trait Text {
    fn bytes(&self) -> &[u8];
}

impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(llvm)]
impl Text for pruv::pruv_owned::PruvOwned<u8> {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}

type Open = fn(bool, i64, &[bool], &[bool], &[bool], &[bool], &[bool]) -> i64;
type Shown = fn(bool, bool, bool, bool) -> i64;
type Why = fn(usize, bool, bool, bool, bool, bool, bool, bool, &[bool], &[bool]) -> i64;
type Line<S> = fn(&str, &str, &str, &str, &str, bool, &str, &str, &str, &str, &str,
    bool, &str, &str, &str, &str, bool, &str, i64, &str) -> S;

struct Api<S> {
    open: Open,
    shown: Shown,
    why: Why,
    short: Why,
    line: Line<S>,
}

macro_rules! api {
    ($module:ident) => {
        Api {
            open: $module::open_wait_ms,
            shown: $module::shown_code,
            why: $module::hidden_why,
            short: $module::shown_short_code,
            line: $module::tab_list_line,
        }
    };
}

fn unhex(value: &str) -> String {
    assert_eq!(value.len() % 2, 0);
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn flag(value: &str) -> bool {
    match value {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {value}"),
    }
}

fn flags(values: &str) -> Vec<bool> {
    values.bytes().map(|value| match value {
        b'0' => false,
        b'1' => true,
        _ => panic!("invalid flag byte {value}"),
    }).collect()
}

fn cases<S: Text>(api: Api<S>) {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<&str> = line.split('\t').collect();
        let result = match fields.as_slice() {
            ["open", remote, elapsed, same, closed, seen, leased, shown] => {
                (api.open)(flag(remote), elapsed.parse().unwrap(), &flags(same), &flags(closed),
                    &flags(seen), &flags(leased), &flags(shown)).to_string()
            }
            ["shown", closed, seen, visible, window] => {
                (api.shown)(flag(closed), flag(seen), flag(visible), flag(window)).to_string()
            }
            ["why", at, closed, shown, visible, seen, window, throws, minimized, tabs, closed_tabs] => {
                let tabs = flags(tabs);
                let closed_tabs = flags(closed_tabs);
                let run = |f: Why| f(at.parse().unwrap(), flag(closed), flag(shown), flag(visible),
                    flag(seen), flag(window), flag(throws), flag(minimized), &tabs, &closed_tabs);
                format!("{}:{}", run(api.why), run(api.short))
            }
            ["line", id, url, title, untitled, blank, has_owner, owner, session, agent, user,
                shown, has_perm, perm_label, perm_id, perm_origin, kinds, has_blocked, blocked_label,
                blocked_id, blocked_origin] => {
                let text = (api.line)(&unhex(id), &unhex(url), &unhex(title), &unhex(untitled),
                    &unhex(blank), flag(has_owner), &unhex(owner), &unhex(session), &unhex(agent),
                    &unhex(user), &unhex(shown), flag(has_perm), &unhex(perm_label), &unhex(perm_id),
                    &unhex(perm_origin), &unhex(kinds), flag(has_blocked), &unhex(blocked_label),
                    blocked_id.parse().unwrap(), &unhex(blocked_origin));
                hex(text.bytes())
            }
            _ => panic!("invalid case: {line}"),
        };
        println!("{result}");
    }
}

fn measure(iterations: u64, mut run: impl FnMut() -> u64) {
    let start_allocs = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(black_box(run()));
    }
    let elapsed = start.elapsed();
    let allocations = ALLOCS.load(Relaxed) - start_allocs;
    println!("{} {} {checksum}", elapsed.as_nanos() as f64 / iterations as f64,
        allocations as f64 / iterations as f64);
}

fn perf<S: Text>(api: Api<S>, cell: &str, iterations: u64) {
    match cell {
        "open_wait_ms-M" | "open_wait_ms-L" => {
            let count = if cell.ends_with("-M") { 64 } else { 8192 };
            let same = vec![true; count];
            let clear = vec![false; count];
            let mut shown = clear.clone();
            shown[count - 1] = true;
            measure(iterations, || {
                (api.open)(black_box(true), black_box(7001), black_box(&same), black_box(&clear),
                    black_box(&clear), black_box(&clear), black_box(&shown)) as u64
            });
        }
        "hidden_why-M" => {
            let mut shown = vec![false; 64];
            shown[63] = true;
            let closed = vec![false; 64];
            measure(iterations, || {
                (api.why)(black_box(0), false, false, false, false, false, false, false,
                    black_box(&shown), black_box(&closed)) as u64
            });
        }
        "tab_list_line-M" => measure(iterations, || {
            let result = (api.line)(black_box("tab-1"), black_box("https://example.test/é"),
                "A tab", "(untitled)", "(blank)", true, "agent", "agent", "agent tab", "shared tab",
                "panel shown", true, "permission", "p-1", "https://example.test", "camera, microphone",
                true, "blocked", black_box(-31), "https://example.org");
            let bytes = black_box(result.bytes());
            bytes.len() as u64 + u64::from(bytes[bytes.len() / 2])
        }),
        _ => panic!("unknown timing cell {cell}"),
    }
}

fn run<S: Text>(api: Api<S>, args: &[String]) {
    match args {
        [] => cases(api),
        [cell, iterations] => perf(api, cell, iterations.parse().unwrap()),
        _ => panic!("expected lane [cell iterations]"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        "hand" => run(api!(hand), &args[1..]),
        #[cfg(not(hand_only))]
        "pruv" => run(api!(pruv), &args[1..]),
        _ => panic!("unknown lane"),
    }
}
