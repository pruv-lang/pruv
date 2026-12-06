#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn bit(&mut self) -> bool { self.int() == 1 }
    fn ints(&mut self, n: i64) -> Vec<i64> { (0..n).map(|_| self.int()).collect() }
    fn rest(&mut self) -> Vec<i64> { self.0.by_ref().map(|v| v.parse().unwrap()).collect() }
}

struct Placement {
    current_number: i64,
    terminal: bool,
    mode: i64,
    created: bool,
    grown: i64,
    added: i64,
    flags: Vec<i64>,
}

impl Placement {
    fn read(i: &mut Input) -> Self {
        let current_number = i.int();
        let terminal = i.bit();
        let mode = i.int();
        let created = i.bit();
        let grown = i.int();
        let added = i.int();
        let n = i.int();
        Self { current_number, terminal, mode, created, grown, added, flags: i.ints(n) }
    }
}

// The driver interprets returned action codes and supplies the next host fact.
macro_rules! lane {
    ($module:ident, $entry:ident, $perf:ident) => {
        mod $entry {
            use super::*;
            use super::$module::*;

            fn place(p: &Placement, quiet: bool, events: &mut Vec<i64>) -> (i64, i64, i64) {
                let mut panes = p.flags.len() as i64;
                let mut target = -1;
                let mut new_set = -1;
                let mut step = place_start(shown_here(&p.flags), quiet);
                if step == 16 { step = place_terminal(p.terminal, quiet); }
                if step == 16 {
                    target = first_empty(&p.flags, quiet);
                    step = place_empty(target >= 0, quiet);
                }
                if step == 16 { step = place_mode(p.mode, quiet); }
                match step {
                    12 => {
                        events.extend([35, i64::from(quiet)]);
                        if p.added >= 0 { panes += 2; }
                        step = place_grown(p.grown);
                        if step == 16 {
                            target = p.added;
                            step = place_added(target >= 0, quiet);
                        }
                    }
                    13 | 14 => {
                        events.push(if step == 13 { 33 } else { 34 });
                        step = place_created(p.created, quiet);
                        if step == 2 { new_set = 9; }
                    }
                    _ => {}
                }
                let result = match step {
                    10 => { events.extend([31, target]); 2 }
                    11 => { events.extend([32, target]); 2 }
                    15 => { events.extend([31, -1]); 1 }
                    _ => step,
                };
                (result, new_set, panes)
            }

            fn brief(id: i64, current: bool, number: i64, saved_name: i64, live: i64, saved: i64) -> [i64; 5] {
                [id, number, brief_field(current, 1, saved_name), i64::from(current), brief_field(current, live, saved)]
            }

            fn quiet_place(p: &Placement, events: &mut Vec<i64>) -> Vec<i64> {
                let (result, new_set, panes) = place(p, true, events);
                let created = new_set >= 0;
                if quiet_here(result == 2, created) { events.extend([38, -1]); }
                let id = quiet_brief(created, new_set, 0);
                let mut out = vec![result];
                out.extend(brief(id, id == 0, if id == 0 { p.current_number } else { 0 }, 0, panes, 0));
                out
            }

            pub fn run(line: &str) -> Vec<i64> {
                let mut i = Input(line.split_whitespace());
                let piece = i.0.next().unwrap();
                let mut events = Vec::new();
                let mut out = match piece {
                    "first" => { let q = i.bit(); vec![first_empty(&i.rest(), q)] }
                    "shown" => vec![i64::from(shown_here(&i.rest()))],
                    "sets" => { let n = i.int(); sets_showing(&i.ints(n), &i.rest()).as_slice().to_vec() }
                    "brief" => {
                        let id = i.int();
                        let current = i.bit();
                        let number = i.int();
                        let live_name = i.int();
                        let saved_name = i.int();
                        let live = i.int();
                        let saved = i.int();
                        vec![id, number, brief_field(current, live_name, saved_name), i64::from(current),
                            brief_field(current, live, saved)]
                    }
                    "place" | "open" | "quiet" => {
                        let q = i.bit();
                        let p = Placement::read(&mut i);
                        if piece == "quiet" {
                            quiet_place(&p, &mut events)
                        } else {
                            if piece == "open" && open_in_empty(q) { events.push(30); }
                            let (result, set, _) = place(&p, q, &mut events);
                            if piece == "place" { vec![result, set] }
                            else { vec![if (3..=5).contains(&result) { 0 } else { result }] }
                        }
                    }
                    "other" => {
                        let n = i.int();
                        let ids = i.ints(n);
                        let current = find_set(&ids, true) >= 0;
                        let id = ids.first().copied().unwrap_or(-1);
                        let already = i.bit();
                        let placed = i.int();
                        let placed_id = i.int();
                        let saved = i.int();
                        let p = Placement::read(&mut i);
                        match open_in_set(current, id >= 0) {
                            17 => quiet_place(&p, &mut events),
                            7 => vec![7, -1, 0, 0, 0, 0],
                            16 => {
                                let mut result = open_other(already, p.terminal);
                                let mut dst = id;
                                if result == 18 {
                                    events.extend([36, id, if p.mode == 0 { 3 } else { p.mode }]);
                                    result = open_other_done(placed == 0, p.mode, placed);
                                    dst = placed_id;
                                }
                                let mut out = vec![result];
                                if dst == id { out.extend(brief(dst, false, dst + 1, dst + 2, 0, saved)); }
                                else { out.extend(brief(dst, false, 0, 0, 0, 0)); }
                                out
                            }
                            unexpected => vec![unexpected],
                        }
                    }
                    "close" => {
                        let n = i.int();
                        let ids = i.ints(n);
                        let removed = i.int();
                        let index = find_set(&ids, false);
                        if close_in_set(index >= 0) {
                            events.extend([37, ids[index as usize]]);
                            vec![close_done(removed)]
                        } else { vec![7] }
                    }
                    "named" => {
                        let id = i.int();
                        let target = i.int();
                        let valid = i.bit();
                        let here = i.bit();
                        let elsewhere = i.bit();
                        let terminal = i.bit();
                        let current = i.bit();
                        let available = named_available(i.bit(), i.bit(), i.bit(), i.bit(), i.bit(), i.bit());
                        let placed = i.bit();
                        let number = i.int();
                        let live = i.int();
                        let saved = i.int();
                        let mut result = named_start(valid, here, elsewhere, terminal, current, available);
                        if result == 18 {
                            events.extend([39, id, target]);
                            result = named_done(placed);
                        }
                        if result == 11 {
                            events.extend([32, target, 38, target]);
                            result = 2;
                        }
                        let mut out = vec![result];
                        out.extend(brief(id, current, number, if number == 0 { 0 } else { id + 2 }, live, saved));
                        out
                    }
                    "reveal" => {
                        let id = i.int();
                        let current = i.bit();
                        let pane = i.int();
                        let terminal = i.bit();
                        let switched = i.bit();
                        let mut opened = true;
                        let mut target = -1;
                        match reveal_start(id >= 0, current, terminal) {
                            19 => { events.extend([40, id, pane]); opened = reveal_done(switched); }
                            16 => { target = first_empty(&i.rest(), false); }
                            10 => {}
                            code => panic!("unexpected reveal action {code}"),
                        }
                        if opened { events.extend([31, target]); }
                        vec![i64::from(opened)]
                    }
                    _ => panic!("unknown piece {piece}"),
                };
                out.extend(events);
                out
            }
        }
        fn $perf(cell: &str, flags: &[i64], ends: &[i64]) -> u128 {
            let start = Instant::now();
            if cell == "first_empty" {
                black_box($module::first_empty(black_box(flags), true));
            } else {
                black_box($module::sets_showing(black_box(ends), black_box(flags)));
            }
            start.elapsed().as_nanos()
        }
    };
}

lane!(hand, hand_lane, hand_time);
lane!(pruv, pruv_lane, pruv_time);

fn show(v: Vec<i64>) -> String {
    v.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|s| s == "perf") {
        let cell = &args[2];
        let n: usize = args[3].parse().unwrap();
        let rounds: usize = args[4].parse().unwrap();
        let mut flags = vec![0; n];
        let ends: Vec<i64> = (8..=n).step_by(8).map(|end| end as i64).collect();
        if cell == "first_empty" { flags[n - 1] = 1; }
        else { for end in ends.iter().step_by(4) { flags[*end as usize - 1] = 1; } }
        let mut hand = Vec::new();
        let mut pruv = Vec::new();
        black_box(hand_time(cell, &flags, &ends));
        black_box(pruv_time(cell, &flags, &ends));
        for round in 0..rounds {
            if round % 2 == 0 {
                hand.push(hand_time(cell, &flags, &ends));
                pruv.push(pruv_time(cell, &flags, &ends));
            } else {
                pruv.push(pruv_time(cell, &flags, &ends));
                hand.push(hand_time(cell, &flags, &ends));
            }
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        println!("{} {}", hand[rounds / 2], pruv[rounds / 2]);
    } else {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            println!("{}|{}", show(hand_lane::run(&line)), show(pruv_lane::run(&line)));
        }
    }
}
