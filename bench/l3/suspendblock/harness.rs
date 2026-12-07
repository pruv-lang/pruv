#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// A fact set as the test packet carries it: 41 numbers in struct field order (bool 0 / 1, counts as is).
type Packet = [u64; 41];

macro_rules! facts {
    ($t:path, $p:expr) => {{
        let p: &Packet = $p;
        $t {
        closed: p[0] == 1,
        suspended: p[1] == 1,
        contents_gone: p[2] == 1,
        shown: p[3] == 1,
        visible: p[4] == 1,
        last_shown: p[5] == 1,
        starting: p[6] == 1,
        reviving: p[7] == 1,
        opening: p[8] == 1,
        not_web_url: p[9] == 1,
        calls: p[10] as u32,
        active: p[11] as u32,
        running: p[12] as u32,
        has_run: p[13] == 1,
        has_guard: p[14] == 1,
        human: p[15] == 1,
        takeover: p[16] == 1,
        user_turn: p[17] == 1,
        handoff: p[18] == 1,
        dialog: p[19] == 1,
        dialog_callback: p[20] == 1,
        certificate: p[21] == 1,
        picking: p[22] == 1,
        pick_busy: p[23] == 1,
        pick_timer: p[24] == 1,
        board_area: p[25] == 1,
        remote_lease: p[26] == 1,
        parked: p[27] == 1,
        parking: p[28] == 1,
        capturing: p[29] as u32,
        downloads: p[30] as u32,
        loading: p[31] == 1,
        contents_loading: p[32] == 1,
        audible: p[33] == 1,
        contents_audible: p[34] == 1,
        media: p[35] == 1,
        dispatching: p[36] as u32,
        focused: p[37] == 1,
        has_typed: p[38] == 1,
        typed_doc: p[39] as u32,
        doc: p[40] as u32
        }
    }};
}

fn hand_text(r: Option<hand::SuspendBlock>) -> String {
    r.map_or_else(|| "-".to_owned(), |v| format!("{v:?}"))
}

fn sol_text(r: Option<sol::SuspendBlock>) -> String {
    r.map_or_else(|| "-".to_owned(), |v| format!("{v:?}"))
}

fn check_line(line: &str) -> (String, String) {
    let mut p: Packet = [0; 41];
    for (slot, field) in p.iter_mut().zip(line.split('\t')) {
        *slot = field.parse().unwrap();
    }
    (
        hand_text(hand::suspend_block(facts!(hand::TabFacts, &p))),
        sol_text(sol::suspend_block(facts!(sol::TabFacts, &p))),
    )
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

// Perf packets: 256 fact sets. The first block is spread over every reason, so each check position is walked.
fn mixed_packets() -> Vec<Packet> {
    // index of the fact that makes each reason (struct field order), None = all clear
    let reasons: [Option<usize>; 10] = [Some(0), Some(3), Some(6), Some(10), Some(15), Some(26), Some(27), Some(31), Some(36), None];
    (0..256)
        .map(|i| {
            let mut p: Packet = [0; 41];
            if let Some(slot) = reasons[i % 10] {
                p[slot] = 1;
            }
            // a later, lower-priority fact is also set on half of the sets, so the early return matters
            if i % 2 == 1 {
                p[36] = 1;
            }
            p
        })
        .collect()
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    let packets = mixed_packets();
    let hands: Vec<_> = packets.iter().map(|p| facts!(hand::TabFacts, p)).collect();
    let sols: Vec<_> = packets.iter().map(|p| facts!(sol::TabFacts, p)).collect();
    let gone = {
        let mut p: Packet = [0; 41];
        p[0] = 1;
        p
    };
    let hand_gone = facts!(hand::TabFacts, &gone);
    let sol_gone = facts!(sol::TabFacts, &gone);
    match (cell, lane) {
        ("suspend_block", "hand") => measure(rounds, 1_000_000, |i| {
            hand::suspend_block(black_box(hands[i & 255])).map_or(0, |v| v as u64 + 1)
        }),
        ("suspend_block", "pruv") => measure(rounds, 1_000_000, |i| {
            sol::suspend_block(black_box(sols[i & 255])).map_or(0, |v| v as u64 + 1)
        }),
        ("gone_tiny", "hand") => measure(rounds, 1_000_000, |_| {
            hand::suspend_block(black_box(hand_gone)).map_or(0, |v| v as u64 + 1)
        }),
        ("gone_tiny", "pruv") => measure(rounds, 1_000_000, |_| {
            sol::suspend_block(black_box(sol_gone)).map_or(0, |v| v as u64 + 1)
        }),
        _ => panic!("unknown perf cell/lane {cell}/{lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
