#![allow(dead_code)]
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
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

// Test-only packets: one case per line, numbers separated by spaces.
struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn pos(&mut self) -> usize { usize::try_from(self.int()).unwrap() }
    fn bit(&mut self) -> bool { self.int() == 1 }
    fn ints(&mut self) -> Vec<i64> { let n = self.pos(); (0..n).map(|_| self.int()).collect() }
}

macro_rules! lane {
    ($lane:ident, $module:ident) => {
        mod $lane {
            use super::*;
            use super::$module::*;

            struct Placement {
                number: usize,
                terminal: bool,
                setting: Option<EmptyPaneOpen>,
                created: bool,
                grown: Grown,
                added: bool,
                panes: Vec<Pane>,
            }

            fn panes(i: &mut Input) -> Vec<Pane> {
                i.ints().into_iter().map(|b| Pane {
                    terminal: b & 1 != 0,
                    showing_new: b & 2 != 0,
                    focused: b & 4 != 0,
                    typed: b & 8 != 0,
                    budget: b & 16 != 0,
                    shows: b & 32 != 0,
                }).collect()
            }

            fn setting(code: i64) -> Option<EmptyPaneOpen> {
                match code {
                    0 => None,
                    1 => Some(EmptyPaneOpen::Sidebar),
                    2 => Some(EmptyPaneOpen::NewSet),
                    _ => Some(EmptyPaneOpen::Grow),
                }
            }

            fn placement(i: &mut Input) -> Placement {
                let number = i.pos();
                let terminal = i.bit();
                let setting = setting(i.int());
                let created = i.bit();
                let grown = match i.int() { 0 => Grown::Room, 1 => Grown::Ok, _ => Grown::Max };
                let added = i.bit();
                Placement { number, terminal, setting, created, grown, added, panes: panes(i) }
            }

            fn code(step: Step) -> i64 {
                match step {
                    Step::Focused => 1,
                    Step::Opened => 2,
                    Step::Kept(KeptReason::Setting) => 3,
                    Step::Kept(KeptReason::Room) => 4,
                    Step::Kept(KeptReason::Terminal) => 5,
                    Step::Full => 6,
                    Step::Changed => 8,
                    Step::Elsewhere => 9,
                    _ => panic!("not a final step"),
                }
            }

            // Kept without its reason, as `PlaceResult` reports it.
            fn plain(step: Step) -> i64 {
                match step { Step::Kept(_) => 0, s => code(s) }
            }

            // Pane ids in the test host: the index for a pane that was there, 90 for the first grown pane.
            fn id(at: Option<usize>) -> i64 {
                at.map_or(-1, |i| i as i64)
            }

            // The host side of placeInEmptyPane: run the action each step asks for, then ask again.
            fn place(p: &Placement, quiet: bool, drop_grow: bool, events: &mut Vec<i64>) -> (Step, Option<usize>, usize) {
                let mut count = p.panes.len();
                let mut target = -1;
                let mut new_set = None;
                let mut step = place_start(shown_here(&p.panes), quiet);
                if step == Step::LookUp { step = place_terminal(p.terminal, quiet); }
                if step == Step::LookUp {
                    let empty = first_empty(&p.panes, quiet, drop_grow);
                    target = id(empty);
                    step = place_empty(empty, quiet);
                }
                if step == Step::LookUp { step = place_mode(drop_grow, empty_pane_setting(p.setting), count, quiet); }
                match step {
                    Step::Grow => {
                        events.extend([35, i64::from(quiet), i64::from(!drop_grow)]);
                        let added = if p.added { Some(count) } else { None };
                        if p.added { count += 2; }
                        step = place_grown(p.grown);
                        if step == Step::LookUp {
                            target = if p.added { 90 } else { -1 };
                            step = place_added(added, quiet);
                        }
                    }
                    Step::CreateSet | Step::CreateAndSwitch => {
                        events.push(if step == Step::CreateSet { 33 } else { 34 });
                        step = place_created(p.created, quiet);
                        if step == Step::Opened { new_set = Some(9); }
                    }
                    _ => {}
                }
                let result = match step {
                    Step::Open => { events.extend([31, target, i64::from(target < 0)]); Step::Opened }
                    Step::PlaceQuietly => { events.extend([32, target]); Step::Opened }
                    Step::FocusExisting => { events.extend([31, -1, 1]); Step::Focused }
                    s => s,
                };
                (result, new_set, count)
            }

            fn brief(id: usize, current: bool, number: usize, saved_name: usize, live: usize, saved: usize) -> [i64; 5] {
                [id as i64, number as i64, brief_field(current, 1, saved_name) as i64, i64::from(current),
                    brief_field(current, live, saved) as i64]
            }

            fn quiet_place(p: &Placement, events: &mut Vec<i64>) -> Vec<i64> {
                let (result, new_set, count) = place(p, true, false, events);
                if quiet_here(result == Step::Opened, new_set.is_some()) { events.extend([38, -1]); }
                let id = quiet_brief(new_set, 0);
                let current = id == 0;
                let mut out = vec![code(result)];
                out.extend(brief(id, current, if current { p.number } else { 0 }, 0, count, 0));
                out
            }

            pub fn run(line: &str) -> Vec<i64> {
                let mut i = Input(line.split_whitespace());
                let piece = i.0.next().unwrap();
                let mut events = Vec::new();
                let mut out = match piece {
                    "first" => {
                        let quiet = i.bit();
                        let protect = i.bit();
                        vec![id(first_empty(&panes(&mut i), quiet, protect))]
                    }
                    "shown" => vec![i64::from(shown_here(&panes(&mut i)))],
                    "sets" => {
                        let ends: Vec<usize> = i.ints().into_iter().map(|v| v as usize).collect();
                        let leaves: Vec<bool> = i.ints().into_iter().map(|v| v == 1).collect();
                        sets_showing(&ends, &leaves).iter().flat_map(|p| [p.set as i64, p.pane as i64]).collect()
                    }
                    "brief" => {
                        let id = i.pos();
                        let current = i.bit();
                        let number = i.pos();
                        let live_name = i.pos();
                        let saved_name = i.pos();
                        let live = i.pos();
                        let saved = i.pos();
                        vec![id as i64, number as i64, brief_field(current, live_name, saved_name) as i64,
                            i64::from(current), brief_field(current, live, saved) as i64]
                    }
                    "place" | "open" => {
                        let quiet = i.bit();
                        let p = placement(&mut i);
                        if piece == "open" && open_in_empty(quiet) { events.push(30); }
                        let (result, set, _) = place(&p, quiet, false, &mut events);
                        if piece == "place" { vec![code(result), id(set)] } else { vec![plain(result)] }
                    }
                    "quiet" => quiet_place(&placement(&mut i), &mut events),
                    "other" => {
                        let ids = i.ints();
                        let flags: Vec<bool> = ids.iter().map(|v| *v == 0).collect();
                        let already = i.bit();
                        let placed = match i.int() {
                            0 => PlaceResult::Kept,
                            1 => PlaceResult::Focused,
                            2 => PlaceResult::Opened,
                            _ => PlaceResult::Full,
                        };
                        let placed_id = i.pos();
                        let saved = i.pos();
                        let p = placement(&mut i);
                        match open_in_set(find_set(&flags, true).is_some(), !ids.is_empty()) {
                            SetStep::Here => quiet_place(&p, &mut events),
                            SetStep::NoSet => vec![7, -1, 0, 0, 0, 0],
                            SetStep::Other => {
                                let anchor = ids[0] as usize;
                                let mut dst = anchor;
                                let mut step = open_other(already, p.terminal);
                                if step == Step::PlaceInSet {
                                    let mode = empty_pane_setting(p.setting);
                                    let mode_code = match mode {
                                        EmptyPaneOpen::Sidebar => 1,
                                        EmptyPaneOpen::NewSet => 2,
                                        EmptyPaneOpen::Grow => 3,
                                    };
                                    events.extend([36, anchor as i64, mode_code]);
                                    step = open_other_done(placed, mode);
                                    dst = placed_id;
                                }
                                let mut out = vec![code(step)];
                                if dst == anchor { out.extend(brief(dst, false, dst + 1, dst + 2, 0, saved)); }
                                else { out.extend(brief(dst, false, 0, 0, 0, 0)); }
                                out
                            }
                        }
                    }
                    "close" => {
                        let ids = i.ints();
                        let flags: Vec<bool> = ids.iter().map(|v| *v == 0).collect();
                        let removed = match i.int() { 0 => Removed::Missing, 1 => Removed::Ok, _ => Removed::Last };
                        match find_set(&flags, false) {
                            Some(at) => {
                                events.extend([37, ids[at]]);
                                vec![match close_done(removed) {
                                    CloseResult::Ok => 20,
                                    CloseResult::Last => 21,
                                    CloseResult::None => 7,
                                }]
                            }
                            None => vec![7],
                        }
                    }
                    "named" => {
                        let set_id = i.pos();
                        let target = i.int();
                        let valid = i.bit();
                        let here = i.bit();
                        let elsewhere = i.bit();
                        let terminal = i.bit();
                        let current = i.bit();
                        let at = usize::try_from(i.int()).ok();
                        let placed = i.bit();
                        let number = i.pos();
                        let live = i.pos();
                        let saved = i.pos();
                        let available = named_available(&panes(&mut i), at);
                        let mut step = named_start(&NamedFacts { valid, here, elsewhere, terminal, current, available });
                        if step == Step::PlaceInSet {
                            events.extend([39, set_id as i64, target]);
                            step = named_done(placed);
                        }
                        if step == Step::PlaceQuietly {
                            events.extend([32, target, 38, target]);
                            step = Step::Opened;
                        }
                        let mut out = vec![code(step)];
                        out.extend(brief(set_id, current, number, if number == 0 { 0 } else { set_id + 2 }, live, saved));
                        out
                    }
                    "drop" => {
                        let set_id = i.int();
                        let current = i.bit();
                        let has_layout = i.bit();
                        let placed = i.int();
                        let leaves: Vec<SavedLeaf> = i.ints().into_iter()
                            .map(|b| SavedLeaf { chat: b & 1 != 0, terminal: b & 2 != 0 })
                            .collect();
                        let p = placement(&mut i);
                        vec![match drop_start(current, has_layout, leaf_shown(&leaves)) {
                            DropStep::Here => plain(place(&p, false, true, &mut events).0),
                            DropStep::Kept => 0,
                            DropStep::Focused => 1,
                            DropStep::PlaceInSet => {
                                events.extend([36, set_id, 3]);
                                placed
                            }
                        }]
                    }
                    "reveal" => {
                        let set_id = i.int();
                        let current = i.bit();
                        let pane = i.int();
                        let terminal = i.bit();
                        let switched = i.bit();
                        let list = panes(&mut i);
                        let place_current = if set_id >= 0 { Some(current) } else { None };
                        let opened = match reveal_start(place_current, terminal) {
                            Step::Open => { events.extend([31, -1, 1]); true }
                            Step::SwitchSets => {
                                events.extend([40, set_id, pane]);
                                if switched { events.extend([31, -1, 1]); }
                                switched
                            }
                            Step::LookUp => {
                                let target = id(first_empty(&list, false, false));
                                events.extend([31, target, i64::from(target < 0)]);
                                true
                            }
                            _ => panic!("unexpected reveal step"),
                        };
                        vec![i64::from(opened)]
                    }
                    _ => panic!("unknown piece {piece}"),
                };
                out.extend(events);
                out
            }

            pub struct Work { panes: Vec<Pane>, ends: Vec<usize>, leaves: Vec<bool> }

            // first_empty: only the last of n panes is empty. sets_showing: n leaves in sets of 8, every 4th set matches.
            pub fn work(cell: &str, n: usize) -> Work {
                let mut w = Work { panes: Vec::new(), ends: Vec::new(), leaves: Vec::new() };
                if cell == "first_empty" {
                    w.panes = (0..n).map(|k| Pane {
                        terminal: false, showing_new: k + 1 == n, focused: false, typed: false, budget: false, shows: false,
                    }).collect();
                } else {
                    w.ends = (8..=n).step_by(8).collect();
                    w.leaves = vec![false; n];
                    for end in w.ends.iter().step_by(4) { w.leaves[*end - 1] = true; }
                }
                w
            }

            pub fn call(cell: &str, w: &Work) -> usize {
                if cell == "first_empty" {
                    black_box(first_empty(black_box(&w.panes), true, false)).unwrap_or(usize::MAX)
                } else {
                    let places = black_box(sets_showing(black_box(&w.ends), black_box(&w.leaves)));
                    places.iter().fold(places.len(), |a, p| a.wrapping_mul(31).wrapping_add(p.set * 17 + p.pane))
                }
            }

            // Returns (ns, allocations inside the call, checksum). The checksum loop is outside the clock.
            pub fn time(cell: &str, w: &Work) -> (u128, u64, usize) {
                if cell == "first_empty" {
                    let a0 = ALLOCS.load(Ordering::Relaxed);
                    let start = Instant::now();
                    let found = black_box(first_empty(black_box(&w.panes), true, false));
                    let ns = start.elapsed().as_nanos();
                    (ns, ALLOCS.load(Ordering::Relaxed) - a0, found.unwrap_or(usize::MAX))
                } else {
                    let a0 = ALLOCS.load(Ordering::Relaxed);
                    let start = Instant::now();
                    let places = black_box(sets_showing(black_box(&w.ends), black_box(&w.leaves)));
                    let ns = start.elapsed().as_nanos();
                    let allocs = ALLOCS.load(Ordering::Relaxed) - a0;
                    (ns, allocs, places.iter().fold(places.len(), |a, p| a.wrapping_mul(31).wrapping_add(p.set * 17 + p.pane)))
                }
            }
        }
    };
}

lane!(hand_lane, hand);
lane!(pruv_lane, pruv);

fn show(v: Vec<i64>) -> String {
    v.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        // perf <cell> <n> <rounds>
        Some("perf") => {
            let (cell, n, rounds): (&str, usize, usize) = (&args[2], args[3].parse().unwrap(), args[4].parse().unwrap());
            let h = hand_lane::work(cell, n);
            let p = pruv_lane::work(cell, n);
            assert_eq!(hand_lane::call(cell, &h), pruv_lane::call(cell, &p));
            let (mut times, mut allocs) = ([Vec::new(), Vec::new()], [0u64; 2]);
            for round in 0..rounds {
                for k in if round % 2 == 0 { [0, 1] } else { [1, 0] } {
                    let (ns, a, _) = if k == 0 { hand_lane::time(cell, &h) } else { pruv_lane::time(cell, &p) };
                    times[k].push(ns);
                    allocs[k] = a;
                }
            }
            for t in &mut times { t.sort_unstable(); }
            println!("{} {} {} {}", times[0][rounds / 2], times[1][rounds / 2], allocs[0], allocs[1]);
        }
        // mem <hand|pruv> <cell> <n>: one lane alone, for peak heap and max RSS
        Some("mem") => {
            let (lane, cell, n): (&str, &str, usize) = (&args[2], &args[3], args[4].parse().unwrap());
            let check = if lane == "hand" {
                let w = hand_lane::work(cell, n);
                hand_lane::call(cell, &w)
            } else {
                let w = pruv_lane::work(cell, n);
                pruv_lane::call(cell, &w)
            };
            let peak = PEAK.load(Ordering::Relaxed);
            println!("{peak} {check}");
        }
        _ => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                println!("{}|{}", show(hand_lane::run(&line)), show(pruv_lane::run(&line)));
            }
        }
    }
}
