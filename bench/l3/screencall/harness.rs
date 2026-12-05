#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

#[cfg(not(hand_only))]
use std::{hint::black_box, time::Instant};

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let mut wire = Wire(line.split_whitespace());
            match wire.0.next().unwrap() {
                "call" => {
                    let has_call = wire.flag();
                    let call_id_is_string = wire.flag();
                    let call_id_empty = wire.flag();
                    let command_is_string = wire.flag();
                    let session_state = wire.number();
                    let args_present = wire.flag();
                    let object_code = wire.number();
                    let json_bytes = wire.number();
                    let remaining_finite = wire.flag();
                    let remaining_at_least_zero = wire.flag();
                    let deadline_finite = wire.flag();
                    let deadline_at_least_zero = wire.flag();
                    let window_hidden_true = wire.flag();
                    let count = wire.number();
                    let kinds: Vec<_> = (0..count).map(|_| wire.number()).collect();
                    println!("{}", $lane::call_mask(
                        has_call, call_id_is_string, call_id_empty, command_is_string,
                        session_state, args_present, object_code, &kinds, json_bytes,
                        remaining_finite, remaining_at_least_zero, deadline_finite,
                        deadline_at_least_zero, window_hidden_true,
                    ));
                }
                "sections" => {
                    let sections = $lane::section_codes(
                        wire.flag(), wire.flag(), wire.flag(), wire.flag(), wire.flag(),
                    );
                    println!("{:?}", sections.as_slice());
                }
                op => panic!("unknown operation {op}"),
            }
            assert!(wire.0.next().is_none());
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let kinds: Vec<i64> = (0..100_000).map(|i| i % 3).collect();
    macro_rules! scan {
        ($lane:ident) => {{
            let mut accepted = 0;
            for _ in 0..128 {
                let (object, values, bytes) = black_box((1, kinds.as_slice(), 4096));
                accepted += black_box($lane::args_ok(object, values, bytes)) as usize;
            }
            accepted
        }};
    }
    macro_rules! sections {
        ($lane:ident) => {{
            let mut total = 0;
            for i in 0..100_000 {
                let flags = black_box(i % 32);
                let sections = $lane::section_codes(
                    flags & 1 != 0, flags & 2 != 0, flags & 4 != 0,
                    flags & 8 != 0, flags & 16 != 0,
                );
                total += black_box(sections.as_slice()).len();
            }
            total
        }};
    }
    let cells: [(&str, [&dyn Fn() -> usize; 2]); 2] = [
        ("args_ok L", [&|| scan!(hand), &|| scan!(pruv)]),
        ("section_codes M", [&|| sections!(hand), &|| sections!(pruv)]),
    ];
    for (name, lanes) in cells {
        let expected = lanes[0]();
        assert_eq!(lanes[1](), expected, "{name} warmup");
        let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        for round in 0..rounds {
            for offset in 0..2 {
                let lane = (round + offset) % 2;
                let start = Instant::now();
                let check = black_box(lanes[lane]());
                times[lane].push(start.elapsed().as_nanos());
                assert_eq!(check, expected, "{name} checksum");
            }
        }
        let [hand, pruv] = times.map(|mut series| {
            series.sort_unstable();
            series[rounds / 2]
        });
        println!("{name}: median pruv/hand {:.3}", pruv as f64 / hand.max(1) as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" => cases!(hand, std::fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, std::fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: hand|pruv <cases> | perf <rounds>"),
    }
}
