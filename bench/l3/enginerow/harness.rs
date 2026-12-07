#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;


// Lane modules. Both re-export the lane's entry module. The LLVM entry takes and returns its own
// records (sol::pruv_elements::*: repr(C), no Copy/Debug, menu_state by reference) and takes the batch as a
// PruvOwned, so the llvm lane maps the names onto those types; `items` builds the batch argument.
mod hm {
    pub use super::hand::*;
    pub fn items<C: FromIterator<Item>>(iter: impl Iterator<Item = Item>) -> C { iter.collect() }
}
#[cfg(not(enginerow_llvm))]
mod solm {
    pub use super::sol::*;
    pub fn items<C: FromIterator<Item>>(iter: impl Iterator<Item = Item>) -> C { iter.collect() }
}
#[cfg(enginerow_llvm)]
mod solm {
    pub use super::sol::pruv_elements::{CopyKind, Item, ItemState, MenuFacts, MenuState, UpdateBy};
    pub use super::sol::*;
    use super::sol::pruv_owned::PruvOwned;
    pub fn items(iter: impl Iterator<Item = Item>) -> PruvOwned<Item> {
        // Exact-size sources (the perf range) push straight into the buffer; the rest go through a Vec to get a capacity.
        match iter.size_hint() {
            (low, Some(high)) if low == high => {
                let mut owned = PruvOwned::with_capacity(high);
                for item in iter { owned.push(item); }
                owned
            }
            _ => {
                let items: Vec<Item> = iter.collect();
                let mut owned = PruvOwned::with_capacity(items.len());
                for item in items { owned.push(item); }
                owned
            }
        }
    }
    #[inline(always)]
    pub fn menu_state(facts: MenuFacts) -> MenuState { super::sol::menu_state(&facts) }
}

fn copy_kind_name(kind: usize) -> &'static str { ["NoCommand", "Guide", "App", "Manual"][kind] }

fn bits<const N: usize>(flags: [bool; N]) -> String {
    flags.map(|flag| u8::from(flag).to_string()).join(",")
}

macro_rules! compare_facts {
    ($m:ident, $latest:expr, $tag:expr, $newer:expr) => {
        $m::CompareFacts {
            has_latest: $latest,
            tag: match $tag {
                "-" => None,
                "newer" => Some($m::Compare::Newer),
                "same" => Some($m::Compare::Same),
                "older" => Some($m::Compare::Older),
                "unknown" => Some($m::Compare::Unknown),
                tag => panic!("unknown compare tag {tag}"),
            },
            newer: $newer,
        }
    };
}

macro_rules! switch_facts {
    ($m:ident, $values:expr) => {{
        let [on, tools_open, busy, backend_unavailable, only_engine_on] = $values;
        $m::SwitchFacts { on, tools_open, busy, backend_unavailable, only_engine_on }
    }};
}

macro_rules! menu_facts {
    ($m:ident, $by:expr, $values:expr) => {{
        let [install, tools_open, open_batch, update_open, table_command_present,
             table_command_nonempty, update_command_nonempty, missing, manual_command_nonempty] = $values;
        $m::MenuFacts {
            by: match $by {
                "guide" => $m::UpdateBy::Guide,
                "app" => $m::UpdateBy::App,
                "other" => $m::UpdateBy::Other,
                by => panic!("unknown update source {by}"),
            },
            install, tools_open, open_batch, update_open, table_command_present,
            table_command_nonempty, update_command_nonempty, missing, manual_command_nonempty,
        }
    }};
}

macro_rules! summary_counts {
    ($m:ident, $items:expr) => {{
        let s = $m::batch_summary($items);
        [s.updated, s.latest, s.failed, s.cancelled, s.unverified]
    }};
}

macro_rules! summary {
    ($m:ident, $states:expr) => {{
        let items = $m::items($states.map(|state| $m::Item {
            state: match state {
                "updated" => $m::ItemState::Updated,
                "latest" => $m::ItemState::Latest,
                "failed" => $m::ItemState::Failed,
                "cancelled" => $m::ItemState::Cancelled,
                "unverified" => $m::ItemState::Unverified,
                _ => $m::ItemState::Other,
            },
        }));
        summary_counts!($m, items)
    }};
}

fn flag(value: &str) -> bool {
    match value {
        "1" => true,
        "0" => false,
        _ => panic!("invalid boolean {value}"),
    }
}

fn check_line(line: &str) -> (String, String) {
    let mut fields = line.split('\t');
    let op = fields.next().unwrap();
    macro_rules! both {
        ($call:ident) => { ($call!(hm), $call!(solm)) };
    }
    match op {
        "compare_of" => {
            let [latest, tag, newer] = fields.collect::<Vec<_>>().try_into().unwrap();
            macro_rules! call {
                ($m:ident) => {
                    format!("{:?}", $m::compare_of(compare_facts!($m, flag(latest), tag, flag(newer))))
                };
            }
            both!(call)
        }
        "path_needed" => {
            let [missing, setting, unusable] = fields.map(flag).collect::<Vec<_>>().try_into().unwrap();
            (bits([hand::path_needed(missing, setting, unusable)]),
                bits([sol::path_needed(missing, setting, unusable)]))
        }
        "switch_state" => {
            let values = fields.map(flag).collect::<Vec<_>>().try_into().unwrap();
            macro_rules! call {
                ($m:ident) => {{
                    let s = $m::switch_state(switch_facts!($m, values));
                    bits([s.on, s.can_toggle])
                }};
            }
            both!(call)
        }
        "auto_state" => {
            let [by_app, on, open, included] = fields.collect::<Vec<_>>().try_into().unwrap();
            macro_rules! call {
                ($m:ident) => {{
                    let included = match included {
                        "-" => $m::IncludedFlag::Absent,
                        "1" => $m::IncludedFlag::True,
                        "0" => $m::IncludedFlag::False,
                        _ => panic!("invalid inclusion flag"),
                    };
                    let s = $m::auto_state(flag(by_app), flag(on), flag(open), included);
                    bits([s.show, s.included])
                }};
            }
            both!(call)
        }
        "menu_state" => {
            let by = fields.next().unwrap();
            let values = fields.map(flag).collect::<Vec<_>>().try_into().unwrap();
            macro_rules! call {
                ($m:ident) => {{
                    let s = $m::menu_state(menu_facts!($m, by, values));
                    format!("{},{}", bits([s.can_recheck, s.can_update]), copy_kind_name(s.copy_kind as usize))
                }};
            }
            both!(call)
        }
        "batch_summary" => {
            let render = |counts: [u32; 5]| counts.map(|n| n.to_string()).join(",");
            let hand = render(summary!(hm, fields.clone()));
            #[cfg(pruv_batch)]
            let pruv = render(summary!(solm, fields));
            #[cfg(not(pruv_batch))]
            let pruv = "-".to_owned();
            (hand, pruv)
        }
        _ => panic!("unknown entry {op}"),
    }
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

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0usize;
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

fn input_bits<const N: usize>(i: usize) -> [bool; N] {
    std::array::from_fn(|bit| (i >> bit) & 1 != 0)
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    const MILLION: usize = 1_000_000;
    macro_rules! scalar {
        ($m:ident) => {
            match cell {
                "compare_of" => measure(rounds, MILLION, |i| {
                    let tag = ["-", "newer", "same", "older", "unknown"][i % 5];
                    $m::compare_of(compare_facts!($m, i & 1 != 0, tag, i & 2 != 0)) as usize
                }),
                "path_needed" => measure(rounds, MILLION, |i| {
                    let [missing, setting, unusable] = input_bits(i);
                    usize::from($m::path_needed(missing, setting, unusable))
                }),
                "switch_state" => measure(rounds, MILLION, |i| {
                    let s = $m::switch_state(switch_facts!($m, input_bits(i)));
                    usize::from(s.on) + 2 * usize::from(s.can_toggle)
                }),
                "menu_state" => measure(rounds, MILLION, |i| {
                    let by = ["guide", "app", "other"][i % 3];
                    let s = $m::menu_state(menu_facts!($m, by, input_bits(i)));
                    usize::from(s.can_recheck) + 2 * usize::from(s.can_update) + 4 * s.copy_kind as usize
                }),
                _ => panic!("unknown perf cell {cell}"),
            }
        };
    }
    macro_rules! batch {
        ($m:ident) => {
            measure(rounds, 100_000, |i| {
                use $m::ItemState::*;
                let items = $m::items((0..i % 33).map(|offset| $m::Item {
                    state: match (i + offset) % 6 {
                        0 => Updated, 1 => Latest, 2 => Failed, 3 => Cancelled, 4 => Unverified, _ => Other,
                    },
                }));
                let counts = summary_counts!($m, items);
                counts.into_iter().enumerate().map(|(slot, n)| (slot + 1) * n as usize).sum()
            })
        };
    }
    match (cell, lane) {
        ("batch_summary", "hand") => batch!(hm),
        #[cfg(pruv_batch)]
        ("batch_summary", "pruv") => batch!(solm),
        (_, "hand") => scalar!(hm),
        (_, "pruv") => scalar!(solm),
        _ => panic!("unknown lane {lane}"),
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
