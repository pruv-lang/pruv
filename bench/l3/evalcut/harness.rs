#[path = "hand/evalcut.rs"]
mod hand;

#[cfg(not(hand_only))]
mod sol {
    include!("@SOL@");
}

use std::fs;
#[cfg(not(hand_only))]
use std::{hint::black_box, time::Instant};

fn case_text(hex: &str) -> String {
    if hex == "-" {
        return String::new();
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn number(words: &mut std::str::SplitWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

macro_rules! dispatch {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_whitespace();
        match words.next().unwrap() {
            "host" => {
                let limit = number(&mut words);
                $lane::cut_bytes_len(&case_text(words.next().unwrap()), limit)
            }
            "page" => {
                let limit = number(&mut words);
                $lane::page_cut_len(&case_text(words.next().unwrap()), limit)
            }
            "bytes" => $lane::text_bytes(&case_text(words.next().unwrap())),
            "ellipsis" => $lane::needs_ellipsis(number(&mut words), number(&mut words)),
            "room" => $lane::pack_room(number(&mut words), number(&mut words), number(&mut words)),
            "first" => $lane::pack_first_room(),
            "value" => $lane::eval_value_bytes(),
            "error" => $lane::eval_error_bytes(),
            kind => panic!("unknown case: {kind}"),
        }
    }};
}

#[cfg(not(hand_only))]
fn smoke(cell: &str, rounds: usize, calls: usize, hand: impl Fn(), pruv: impl Fn()) {
    hand();
    pruv();
    let mut samples = [Vec::new(), Vec::new()];
    let lanes: [&dyn Fn(); 2] = [&hand, &pruv];
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let start = Instant::now();
            for _ in 0..calls {
                lanes[lane]();
            }
            samples[lane].push(start.elapsed().as_nanos());
        }
    }
    for sample in &mut samples {
        sample.sort_unstable();
    }
    let [hand, pruv] = samples.map(|sample| sample[rounds / 2]);
    println!(
        "smoke, loaded {cell}: hand {hand} ns, Pruv {pruv} ns, {:.3}x",
        pruv as f64 / hand as f64
    );
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let long = "é漢😀x".repeat(10240);
    assert_eq!(long.len(), 102400);
    macro_rules! cut_lane {
        ($lane:ident) => {{
            // Feed a cut in the middle of the 4-byte character on every call.
            black_box($lane::cut_bytes_len(black_box(&long), black_box(102397)));
        }};
    }
    assert_eq!(hand::cut_bytes_len(&long, 102397), sol::cut_bytes_len(&long, 102397));
    smoke("cut_bytes_len L", rounds, 50000, || cut_lane!(hand), || cut_lane!(sol));

    let tuples: Vec<_> = (0..512i64)
        .map(|i| (i % 12, (i * 97) % 6081, 6145 + (i * 43) % 6800))
        .collect();
    for &(round, room, size) in &tuples {
        assert_eq!(hand::pack_room(round, room, size), sol::pack_room(round, room, size));
    }
    macro_rules! room_lane {
        ($lane:ident) => {{
            for &(round, room, size) in black_box(&tuples) {
                black_box($lane::pack_room(round, room, size));
            }
        }};
    }
    smoke("pack_room M", rounds, 500, || room_lane!(hand), || room_lane!(sol));

    macro_rules! constant_cell {
        ($entry:ident) => {
            smoke(stringify!($entry), rounds, 250000,
                || { black_box(hand::$entry()); },
                || { black_box(sol::$entry()); });
        };
    }
    constant_cell!(eval_value_bytes);
    constant_cell!(eval_error_bytes);
    constant_cell!(pack_first_room);
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args[0] == "perf" {
        #[cfg(not(hand_only))]
        {
            perf(args[1].parse().unwrap());
            return;
        }
        #[cfg(hand_only)]
        panic!("perf needs both lanes");
    }
    for line in fs::read_to_string(&args[1]).unwrap().lines() {
        let answer = match args[0].as_str() {
            "hand" => dispatch!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => dispatch!(sol, line),
            lane => panic!("unknown lane: {lane}"),
        };
        println!("{answer}");
    }
}
