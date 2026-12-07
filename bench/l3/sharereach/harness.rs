#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout) }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn hex(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> String {
    let bytes = (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! evaluate {
    ($lane:ident, $line_type:path, $bytes:ident, $fields:expr) => {{
        let fields = $fields;
        let flag = |i: usize| fields[i] == "1";
        match fields[0] {
            "allowed" => $lane::share_allowed(flag(1), flag(2), flag(3), flag(4), flag(5)).to_string(),
            "private" => $lane::private_host(&unhex(fields[1])).to_string(),
            "host" => hex($lane::host_name(&unhex(fields[1])).$bytes()),
            "reach" => {
                use $lane::WebReach::*;
                match $lane::web_reach(flag(1), flag(2), &unhex(fields[3])) {
                    Tailnet => "tailnet", Outside => "outside", OutsidePrivate => "private", Closed => "closed",
                }.into()
            }
            "left" => {
                use $lane::Left::*;
                match $lane::remaining(fields[1].parse().unwrap()) {
                    Expired => "expired".into(), Days(n) => format!("days:{n}"),
                    Hours(n) => format!("hours:{n}"), Minutes(n) => format!("minutes:{n}"),
                }
            }
            "line" => {
                use $line_type as Line;
                use Line::*;
                match $lane::first_line(&unhex(fields[2]), fields[1].parse().unwrap()) {
                    Empty => "empty".into(), Whole(s) => format!("whole:{}", hex(s.$bytes())),
                    Clipped(s) => format!("clipped:{}", hex(s.$bytes())),
                }
            }
            "ext" => hex($lane::ext_of(&unhex(fields[1])).$bytes()),
            "refused" => $lane::refused(&unhex(fields[1])).to_string(),
            _ => panic!("unknown case"),
        }
    }};
}

fn measure<T>(lane: &str, n: usize, rounds: usize, mut call: impl FnMut(usize) -> T) {
    let mut times = Vec::with_capacity(rounds);
    let mut allocs = 0;
    for i in 0..rounds {
        let before = ALLOCS.load(Ordering::Relaxed);
        let start = Instant::now();
        black_box(call(i));
        times.push(start.elapsed().as_nanos());
        allocs += ALLOCS.load(Ordering::Relaxed) - before;
    }
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","n":{n},"median_ns":{},"allocs_per_round":{}}}"#,
        times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "cases" {
        for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let hand = evaluate!(hand, hand::FirstLine, as_bytes, &fields);
            #[cfg(not(llvm))]
            let pruv = evaluate!(sol, sol::FirstLine, as_bytes, &fields);
            #[cfg(llvm)]
            let pruv = evaluate!(sol, sol::pruv_elements::FirstLine, as_slice, &fields);
            println!("{hand}|{pruv}");
        }
    } else {
        assert_eq!(args[1], "perf");
        let rounds = args[2].parse().unwrap();
        let n: usize = args[3].parse().unwrap();
        assert!(rounds > 0 && n <= 65536);
        let hosts = ["127.0.0.1".into(), "8.8.8.8".into(), "a".repeat(n.min(58)) + ".local", String::new()];
        let hosts = hosts.map(|host| {
            let size = n.min(host.len());
            host[..size].to_owned()
        });
        let text = if n >= 12 { " \n".repeat((n - 12) / 2) + "hello world\n" } else { "x".repeat(n) };
        let paths = ["a.ZIP".into(), "a.jpg".into(), "a.rs".into(), "p".repeat(n.min(60)) + ".svg"];
        let paths = paths.map(|path| {
            let size = n.min(path.len());
            path[..size].to_owned()
        });
        let times = [-1, 1, 3_600_000, 172_800_001];
        macro_rules! perf {
            ($module:ident, $label:literal) => {
                measure(concat!("private_host_", $label), n.min(64), rounds, |i| $module::private_host(black_box(&hosts[i % 4])));
                measure(concat!("first_line_", $label), n, rounds, |_| $module::first_line(black_box(&text), black_box(8)));
                measure(concat!("refused_", $label), n.min(64), rounds, |i| $module::refused(black_box(&paths[i % 4])));
                measure(concat!("remaining_", $label), times.len(), rounds, |i| $module::remaining(black_box(times[i % 4])));
            }
        }
        if args.get(4).is_none_or(|lane| lane == "hand") { perf!(hand, "hand"); }
        if args.get(4).is_none_or(|lane| lane == "pruv") { perf!(sol, "pruv"); }
    }
}
