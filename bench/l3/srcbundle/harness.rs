#![allow(dead_code)]
#[path = "@SOL@"]
mod pruv;
#[path = "@HAND@"]
mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn n(field: &str) -> i64 { field.parse().unwrap() }
fn b(field: &str) -> bool { field == "1" }
fn s(field: &str) -> String {
    let bytes = (0..field.len()).step_by(2)
        .map(|i| u8::from_str_radix(&field[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn items<T>(field: &str, parse: fn(&str) -> T) -> Vec<T> {
    let (count, payload) = field.split_once(':').unwrap();
    let count: usize = count.parse().unwrap();
    let items: Vec<_> = payload.split(',').take(count).map(parse).collect();
    assert_eq!(items.len(), count);
    items
}
fn ns(field: &str) -> Vec<i64> { items(field, n) }
fn bs(field: &str) -> Vec<bool> { items(field, b) }
fn ss(field: &str) -> Vec<String> { items(field, s) }

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut fields = $line.split('|');
        match fields.next().unwrap() {
            "source_wait_ms" => format!("{:?}", $lane::source_wait_ms()),
            "source_prepare_ms" => format!("{:?}", $lane::source_prepare_ms()),
            "project_share_max" => format!("{:?}", $lane::project_share_max()),
            "project_max_hits" => format!("{:?}", $lane::project_max_hits()),
            "chunk_head_chars" => format!("{:?}", $lane::chunk_head_chars()),
            "project_min_score_tenths" => format!("{:?}", $lane::project_min_score_tenths()),
            "keep_keys" => format!("{:?}", $lane::keep_keys(n(fields.next().unwrap()), b(fields.next().unwrap()), n(fields.next().unwrap()))),
            "keyed" => format!("{:?}", $lane::keyed(&bs(fields.next().unwrap()))),
            "partial_note" => format!("{:?}", $lane::partial_note(b(fields.next().unwrap()))),
            "summary_head" => format!("{:?}", $lane::summary_head(n(fields.next().unwrap()), n(fields.next().unwrap()), n(fields.next().unwrap()))),
            "fit_detail" => format!("{:?}", $lane::fit_detail(&ns(fields.next().unwrap()), &bs(fields.next().unwrap()))),
            "u16_units" => format!("{:?}", $lane::u16_units(&s(fields.next().unwrap()))),
            "raw_cut" => format!("{:?}", $lane::raw_cut(&s(fields.next().unwrap()))),
            "first_line_end" => format!("{:?}", $lane::first_line_end(&s(fields.next().unwrap()))),
            "summary_flags" => format!("{:?}", $lane::summary_flags(b(fields.next().unwrap()), n(fields.next().unwrap()))),
            "number_sources" => format!("{:?}", $lane::number_sources(&ss(fields.next().unwrap()), &ns(fields.next().unwrap()), &ns(fields.next().unwrap()), &ss(fields.next().unwrap())).as_slice()),
            "request_status" => format!("{:?}", $lane::request_status(n(fields.next().unwrap()), b(fields.next().unwrap()), b(fields.next().unwrap()), b(fields.next().unwrap()), n(fields.next().unwrap()))),
            "projects_on" => format!("{:?}", $lane::projects_on(b(fields.next().unwrap()), b(fields.next().unwrap()), b(fields.next().unwrap()))),
            "project_health" => format!("{:?}", $lane::project_health(b(fields.next().unwrap()), b(fields.next().unwrap()), n(fields.next().unwrap()), b(fields.next().unwrap()), b(fields.next().unwrap()), b(fields.next().unwrap()))),
            "split_budget" => format!("{:?}", $lane::split_budget(n(fields.next().unwrap()), n(fields.next().unwrap()), b(fields.next().unwrap())).as_slice()),
            "search_budget" => format!("{:?}", $lane::search_budget(n(fields.next().unwrap()))),
            "wants_full" => format!("{:?}", $lane::wants_full(&ns(fields.next().unwrap()), n(fields.next().unwrap()), b(fields.next().unwrap()))),
            "needs_front_fill" => format!("{:?}", $lane::needs_front_fill(n(fields.next().unwrap()), n(fields.next().unwrap()), n(fields.next().unwrap()))),
            "front_fill" => format!("{:?}", $lane::front_fill(&ns(fields.next().unwrap()), &ns(fields.next().unwrap()), n(fields.next().unwrap())).as_slice()),
            "project_search" => format!("{:?}", $lane::project_search(n(fields.next().unwrap()), n(fields.next().unwrap()), b(fields.next().unwrap()))),
            "trim_step" => format!("{:?}", $lane::trim_step(&ns(fields.next().unwrap()))),
            "total_chunks" => format!("{:?}", $lane::total_chunks(&ns(fields.next().unwrap()))),
            "count_origin" => format!("{:?}", $lane::count_origin(&ns(fields.next().unwrap()), n(fields.next().unwrap()))),
            "summary_empty" => format!("{:?}", $lane::summary_empty(n(fields.next().unwrap()), n(fields.next().unwrap()))),
            "note_take" => format!("{:?}", $lane::note_take(&ns(fields.next().unwrap())).as_slice()),
            "no_room" => format!("{:?}", $lane::no_room(n(fields.next().unwrap()), n(fields.next().unwrap()))),
            "unit_cost" => format!("{:?}", $lane::unit_cost(n(fields.next().unwrap()))),
            "detail_cost" => format!("{:?}", $lane::detail_cost(n(fields.next().unwrap()), n(fields.next().unwrap()))),
            "origin_match" => format!("{:?}", $lane::origin_match(n(fields.next().unwrap()), n(fields.next().unwrap()))),
            op => panic!("unknown entry {op}"),
        }
    }};
}

fn measure(repetitions: usize, mut operation: impl FnMut()) -> u128 {
    let start = Instant::now();
    for _ in 0..repetitions { operation(); }
    start.elapsed().as_nanos()
}

fn timed(name: &str, rounds: usize, repetitions: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
    let mut hand_ns = Vec::new();
    let mut pruv_ns = Vec::new();
    hand();
    pruv();
    for round in 0..rounds {
        if round % 2 == 0 {
            hand_ns.push(measure(repetitions, &mut hand));
            pruv_ns.push(measure(repetitions, &mut pruv));
        } else {
            pruv_ns.push(measure(repetitions, &mut pruv));
            hand_ns.push(measure(repetitions, &mut hand));
        }
    }
    hand_ns.sort_unstable();
    pruv_ns.sort_unstable();
    println!("{} {} {}", name, hand_ns[rounds / 2], pruv_ns[rounds / 2]);
}

fn smoke(rounds: usize, selected: &str) {
    if selected == "all" || selected == "front_fill" {
        let chunk_chars = vec![500; 100_000];
        let ends: Vec<_> = (1..=1000).map(|i| i * 100).collect();
        let cap = 50_000_000;
        timed("front_fill", rounds, 10,
            || { black_box(hand::front_fill(black_box(&chunk_chars), black_box(&ends), black_box(cap))); },
            || { black_box(pruv::front_fill(black_box(&chunk_chars), black_box(&ends), black_box(cap))); });
    }

    if selected == "all" || selected == "fit_detail" {
        let units = [400, 280, 600, 301, 342, 800, 790, 510, 459, 200, 100];
        let keys = [true, false, false, true, true, false, false, true, true, true, false];
        timed("fit_detail", rounds, 1_000_000,
            || { black_box(hand::fit_detail(black_box(&units), black_box(&keys))); },
            || { black_box(pruv::fit_detail(black_box(&units), black_box(&keys))); });
    }

    if selected == "all" || selected == "number_sources" {
        let keys: Vec<_> = (0..100_000).map(|i| format!("request:attachment-{i}:v1")).collect();
        let prior = keys[..50_000].to_vec();
        let prior_ns: Vec<_> = (1..=50_000).collect();
        timed("number_sources", rounds, 1,
            || { black_box(hand::number_sources(black_box(&prior), black_box(&prior_ns), &[], black_box(&keys))); },
            || { black_box(pruv::number_sources(black_box(&prior), black_box(&prior_ns), &[], black_box(&keys))); });
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "perf") {
        smoke(args[2].parse().unwrap(), &args[3]);
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", case!(hand, line), case!(pruv, line));
    }
}
