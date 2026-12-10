// Test harness for hand/smallin.rs and root.pruv. The text packet (one reader call per line) and the numeric verdict
// exist only here: each lane turns the packet into the typed params and its typed result back into the number.
#[path = "hand/smallin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

/// 0 absent, 1 number (then integer flag and value), 2 not a number.
macro_rules! number {
    ($lane:ident, $wire:ident) => {{
        let tag = $wire.int();
        let integer = $wire.flag();
        let value = $wire.int();
        match tag {
            0 => $lane::NumberField::Absent,
            1 => $lane::NumberField::Number(value, integer),
            _ => $lane::NumberField::Other,
        }
    }};
}

macro_rules! code {
    ($result:expr, $($fail:path => $code:literal),+) => {
        match $result {
            Ok(()) => 0,
            $(Err($fail) => $code,)+
        }
    };
}

macro_rules! parent_code {
    ($lane:ident, $r:expr) => {{
        use $lane::ParentFail as F;
        code!($r, F::Kind => 1, F::Object => 2, F::SessionId => 3, F::ParentSessionId => 4, F::TurnId => 5)
    }};
}
macro_rules! allow_code {
    ($lane:ident, $r:expr) => {{
        use $lane::AllowFail as F;
        code!($r, F::Kind => 1, F::Object => 2, F::SessionId => 3, F::Offset => 4, F::AllowId => 5)
    }};
}
macro_rules! clip_code {
    ($lane:ident, $r:expr) => {{
        use $lane::ClipFail as F;
        code!($r, F::Kind => 1, F::Object => 2, F::SessionId => 3, F::ClipId => 4, F::AttachmentId => 5, F::Included => 6)
    }};
}
macro_rules! cli_code {
    ($lane:ident, $r:expr) => {{
        use $lane::CliFail as F;
        code!($r, F::Object => 2, F::NotNumber => 3, F::NotInteger => 4, F::BelowMin => 5, F::AboveMax => 6)
    }};
}
macro_rules! settings_code {
    ($lane:ident, $r:expr) => {{
        use $lane::SettingsFail as F;
        code!($r, F::Kind => 1, F::Object => 2, F::Changes => 3, F::Entry => 4, F::KeyType => 5, F::KeyLength => 6,
              F::Value => 7, F::ListLength => 8, F::Confirmed => 9)
    }};
}
macro_rules! budget_code {
    ($lane:ident, $r:expr) => {{
        use $lane::BudgetFail as F;
        code!($r, F::Object => 2, F::SessionId => 3, F::BudgetId => 4, F::Choice => 5, F::Size => 6)
    }};
}
macro_rules! approval_code {
    ($lane:ident, $r:expr) => {{
        use $lane::ApprovalFail as F;
        code!($r, F::Object => 2, F::SessionId => 3, F::Approval => 4)
    }};
}

macro_rules! decide {
    ($lane:ident, $wire:ident) => {{
        let group = $wire.int();
        let op = $wire.string();
        let object = $wire.flag();
        match group {
            0 => {
                let (session, other) = ($wire.string(), $wire.string());
                parent_code!($lane, $lane::session_parent($lane::parent_kind_of(&op), object, &session, &other))
            }
            1 => {
                let (session, allow) = ($wire.string(), $wire.string());
                let offset = number!($lane, $wire);
                allow_code!($lane, $lane::command_allows($lane::allow_kind_of(&op), object, &session, &allow, offset))
            }
            2 => {
                let (session, target) = ($wire.string(), $wire.string());
                let included = match $wire.int() {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                };
                clip_code!($lane, $lane::attachment_clips($lane::clip_kind_of(&op), object, &session, &target, included))
            }
            3 => {
                let limit = number!($lane, $wire);
                cli_code!($lane, $lane::cli(object, limit))
            }
            4 => {
                let array = $wire.flag();
                let confirmed = $wire.flag();
                let count = $wire.int();
                let changes: Vec<$lane::ChangeEntry> = (0..count).map(|_| {
                    let shape = if $wire.flag() { $lane::EntryShape::Object } else { $lane::EntryShape::NotObject };
                    let has_key = $wire.flag();
                    let key = $wire.string();
                    let has_value = $wire.flag();
                    $lane::ChangeEntry { shape, key: if has_key { Some(key) } else { None }, has_value }
                }).collect();
                settings_code!($lane, $lane::settings_compare($lane::settings_kind_of(&op), object, array, &changes, confirmed))
            }
            5 => {
                let (session, budget, choice) = ($wire.string(), $wire.string(), $wire.string());
                let size = match $wire.int() {
                    0 => $lane::SizeField::Absent,
                    1 => $lane::SizeField::Size($lane::BudgetSize::One),
                    2 => $lane::SizeField::Size($lane::BudgetSize::Two),
                    3 => $lane::SizeField::Size($lane::BudgetSize::Four),
                    4 => $lane::SizeField::Size($lane::BudgetSize::Eight),
                    5 => $lane::SizeField::Size($lane::BudgetSize::Unlimited),
                    _ => $lane::SizeField::Other,
                };
                budget_code!($lane, $lane::budget(object, &session, &budget, &choice, size))
            }
            6 => {
                let session = $wire.string();
                let tag = $wire.int();
                let text = $wire.string();
                let approval = match tag {
                    0 => $lane::ApprovalField::Null,
                    1 => $lane::ApprovalField::Text(text),
                    _ => $lane::ApprovalField::Other,
                };
                approval_code!($lane, $lane::session_approval(object, &session, &approval))
            }
            _ => panic!("unknown group {group}"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    #[cfg(not(hand_only))]
    if args[1] == "mem" {
        mem(&args[2], &args[3]);
        return;
    }
    let content = std::fs::read_to_string(&args[2]).unwrap();
    for line in content.lines() {
        let mut wire = Wire(line.split_whitespace());
        let verdict: i64 = if args[1] == "hand" {
            decide!(hand, wire)
        } else {
            #[cfg(not(hand_only))]
            {
                decide!(pruv, wire)
            }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_none());
        println!("{verdict}");
    }
}

const CELLS: [&str; 5] = ["settings-M", "settings-L", "cli tiny", "budget tiny", "parent tiny"];

/// Calls per round of each cell.
fn count_of(cell: &str) -> usize {
    match cell {
        "settings-M" => 100_000,
        "settings-L" => 30_000,
        _ => 2_000_000,
    }
}

// One timed loop of one lane over one cell. Inputs are built before the clock and the counters are read.
// Returns (seconds, allocations in the loop, peak heap bytes above the loop's start).
macro_rules! lane_run {
    ($name:ident, $lane:ident) => {
        #[cfg(not(hand_only))]
        fn $name(cell: &str, count: usize) -> (f64, u64, u64) {
            use std::{hint::black_box, time::Instant};
            fn time(count: usize, mut f: impl FnMut(usize) -> i64) -> (f64, u64, u64) {
                let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
                PEAK.store(live, Ordering::Relaxed);
                let start = Instant::now();
                let mut sum = 0;
                for i in 0..count {
                    sum += black_box(f(black_box(i)));
                }
                black_box(sum);
                let seconds = start.elapsed().as_secs_f64();
                (seconds, ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live)
            }
            let id = "abcdef00-1234-abcd-5678-0123456789ab".to_string();
            let changes = |n: usize, repeat: usize| -> Vec<$lane::ChangeEntry> {
                (0..n).map(|i| $lane::ChangeEntry {
                    shape: $lane::EntryShape::Object,
                    key: Some(format!("{i:02}{}", "한😀".repeat(repeat))),
                    has_value: true,
                }).collect()
            };
            match cell {
                "settings-M" | "settings-L" => {
                    // 32 keys of 62 units / 64 keys of 98 units (the longest keys that pass).
                    let changes = if cell == "settings-M" { changes(32, 20) } else { changes(64, 32) };
                    time(count, |_| {
                        settings_code!($lane, $lane::settings_compare(black_box(Some($lane::SettingsKind::Write)),
                            black_box(true), black_box(true), black_box(&changes), black_box(true)))
                    })
                }
                "cli tiny" => time(count, |i| {
                    let limit = $lane::NumberField::Number(1 + (i % 201) as i64, true);
                    cli_code!($lane, $lane::cli(black_box(true), black_box(limit)))
                }),
                "budget tiny" => time(count, |i| {
                    let choice = ["extend", "end", "no"][i % 3];
                    let size = $lane::SizeField::Size($lane::BudgetSize::Four);
                    budget_code!($lane, $lane::budget(black_box(true), black_box(&id), black_box(&id),
                        black_box(choice), black_box(size)))
                }),
                "parent tiny" => time(count, |i| {
                    let kind = [$lane::ParentKind::SetParent, $lane::ParentKind::Children,
                                $lane::ParentKind::LocalHandoffDraft][i % 3];
                    parent_code!($lane, $lane::session_parent(black_box(Some(kind)), black_box(true),
                        black_box(&id), black_box(&id)))
                }),
                _ => panic!("unknown cell"),
            }
        }
    };
}
lane_run!(run_hand, hand);
lane_run!(run_pruv, pruv);

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    for cell in CELLS {
        let count = count_of(cell);
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                let h = run_hand(cell, count);
                (h, run_pruv(cell, count))
            } else {
                let p = run_pruv(cell, count);
                (run_hand(cell, count), p)
            };
            println!("{cell}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}", h.0, p.0, h.1, p.1, h.2, p.2);
        }
    }
}

/// One lane of one cell alone in its process, so run.py can read the process max RSS.
#[cfg(not(hand_only))]
fn mem(cell: &str, lane: &str) {
    let r = if lane == "hand" { run_hand(cell, count_of(cell)) } else { run_pruv(cell, count_of(cell)) };
    println!("{}\t{}", r.1, r.2);
}
