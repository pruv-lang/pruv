#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn input(line: &str) -> (bool, bool, u8) {
    let mut words = line.split_whitespace();
    let flag = |word| match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid connection flag"),
    };
    let connecting = flag(words.next().unwrap());
    let connected = flag(words.next().unwrap());
    let failure = words.next().unwrap().parse().unwrap();
    assert!(words.next().is_none());
    (connecting, connected, failure)
}

macro_rules! failure {
    ($lane:ident, $tag:expr) => {
        match $tag {
            0 => $lane::Failure::NoFailure,
            1 => $lane::Failure::Invite,
            2 => $lane::Failure::Refused,
            3 => $lane::Failure::Approval,
            4 => $lane::Failure::Local,
            5 => $lane::Failure::Reach,
            _ => panic!("invalid failure tag"),
        }
    };
}

fn state(tag: u8) -> &'static str {
    match tag {
        0 => "wait",
        1 => "done",
        2 => "active",
        3 => "blocked",
        4 => "fail",
        _ => panic!("invalid step state tag"),
    }
}

macro_rules! verdict {
    ($result:ident) => {
        if $result.present {
            format!(
                "present {} {} {} {} {}",
                state($result.invite),
                state($result.accept),
                state($result.device),
                state($result.service),
                state($result.reach),
            )
        } else {
            "absent".to_owned()
        }
    };
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let (connecting, connected, tag) = input(&line.unwrap());
        let a = hand::states_of(connecting, connected, failure!(hand, tag));
        let b = sol::states_of(connecting, connected, failure!(sol, tag));
        println!("{}\t{}", verdict!(a), verdict!(b));
    }
}

macro_rules! sample {
    ($lane:ident, $passes:expr) => {{
        let inputs: Vec<_> = io::stdin()
            .lock()
            .lines()
            .map(|line| {
                let (connecting, connected, tag) = input(&line.unwrap());
                (connecting, connected, failure!($lane, tag))
            })
            .collect();
        let call = black_box($lane::states_of as fn(bool, bool, $lane::Failure) -> $lane::Verdict);
        let before = memory::snapshot();
        let now = Instant::now();
        for _ in 0..$passes {
            for &(connecting, connected, reason) in &inputs {
                black_box(call(black_box(connecting), black_box(connected), black_box(reason)));
            }
        }
        memory::report(now, before);
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        None => cases(),
        Some("hand") => sample!(hand, args[2].parse::<usize>().unwrap()),
        Some("port") => sample!(sol, args[2].parse::<usize>().unwrap()),
        _ => panic!("invalid benchmark lane"),
    }
}

// Count allocator calls and additional peak live bytes in the timed region.
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    struct Counting;
    static ALLOCS: AtomicU64 = AtomicU64::new(0);
    static LIVE: AtomicU64 = AtomicU64::new(0);
    static PEAK: AtomicU64 = AtomicU64::new(0);

    fn grow(bytes: usize) {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
        PEAK.fetch_max(live, Relaxed);
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let result = System.alloc(layout);
            if !result.is_null() {
                grow(layout.size());
            }
            result
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            System.dealloc(ptr, layout);
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let result = System.realloc(ptr, layout, size);
            if !result.is_null() {
                LIVE.fetch_sub(layout.size() as u64, Relaxed);
                grow(size);
            }
            result
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    pub fn snapshot() -> (u64, u64) {
        let live = LIVE.load(Relaxed);
        PEAK.store(live, Relaxed);
        (ALLOCS.load(Relaxed), live)
    }

    pub fn report(start: Instant, (allocations, live): (u64, u64)) {
        println!(
            "{} {} {}",
            start.elapsed().as_nanos(),
            ALLOCS.load(Relaxed) - allocations,
            PEAK.load(Relaxed) - live,
        );
    }
}
