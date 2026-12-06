#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

#[cfg(all(pruv, not(target_os = "macos")))]
use std::{hint::black_box, time::{Duration, Instant}};

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

macro_rules! lane {
    ($module:ident, $input:expr) => {{
        let mut words = $input.split_whitespace();
        let op = words.next().unwrap();
        let mut n = || words.next().unwrap().parse::<i64>().unwrap();
        match op {
            "K" => show(&[$module::kind_sql_null(), $module::kind_parse_failure(),
                $module::kind_object(), $module::kind_array(), $module::kind_json_null(),
                $module::kind_scalar()]),
            "D" => $module::detail_kind(n()).to_string(),
            "U" => i64::from($module::undo_present(n())).to_string(),
            "R" => {
                let row = $module::run_fields(n(), n(), n(), n(), n(), n(), n(), n(), n() != 0);
                let c = row.counts;
                show(&[row.folders, c.imported, c.already, c.needs_action, c.failed,
                    c.planned, c.undone, c.undoable, i64::from(row.has_ended)])
            }
            "I" => $module::item_fields(n() != 0, n() != 0, n() != 0, n()).to_string(),
            "C" => show($module::chunk_plan(n()).as_slice()),
            "O" => $module::origin_fields(n() != 0, n() != 0, n() != 0, n() != 0,
                n() != 0, n() != 0, n() != 0).to_string(),
            "L" => {
                let ids: Vec<i64> = words.map(|w| w.parse().unwrap()).collect();
                show($module::latest_per_ref(&ids).as_slice())
            }
            _ => panic!("Unknown operation {op}"),
        }
    }};
}

#[cfg(all(pruv, not(target_os = "macos")))]
fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let start = Instant::now();
    for _ in 1..reps {
        drop(black_box(f()));
    }
    let last = black_box(f());
    (start.elapsed(), last)
}

#[cfg(all(pruv, not(target_os = "macos")))]
fn perf(rounds: usize) {
    macro_rules! cell {
        ($name:expr, $reps:expr, $hand:expr, $pruv:expr, $equal:expr) => {{
            for round in 0..rounds {
                let (hand, pruv) = if round % 2 == 0 {
                    let hand = measure($reps, || $hand);
                    (hand, measure($reps, || $pruv))
                } else {
                    let pruv = measure($reps, || $pruv);
                    (measure($reps, || $hand), pruv)
                };
                assert!(($equal)(hand.1, pruv.1));
                println!("{} round {} hand {:?} Pruv {:?} Pruv/hand {:.3}",
                    $name, round + 1, hand.0, pruv.0, pruv.0.as_secs_f64() / hand.0.as_secs_f64());
            }
        }};
    }

    for (name, size, reps) in [("latest M", 16_000, 40), ("latest L", 256_000, 8)] {
        let ids: Vec<i64> = (0..size).map(|i| (i % (size / 2)) * -104729).collect();
        cell!(name, reps, hand::latest_per_ref(black_box(ids.as_slice())),
            sol::latest_per_ref(black_box(ids.as_slice())),
            |a: Vec<i64>, b| a.as_slice() == vector_slice(&b));
    }
    cell!("chunk M", 1000, hand::chunk_plan(black_box(256_001)), sol::chunk_plan(black_box(256_001)),
        |a: Vec<i64>, b| a.as_slice() == vector_slice(&b));
    cell!("item tiny", 1_000_000,
        hand::item_fields(black_box(true), black_box(false), black_box(true), black_box(4)),
        sol::item_fields(black_box(true), black_box(false), black_box(true), black_box(4)),
        |a, b| a == b);
}

#[cfg(all(pruv, not(pruv_llvm), not(target_os = "macos")))]
fn vector_slice(value: &Vec<i64>) -> &[i64] { value.as_slice() }

#[cfg(all(pruv_llvm, not(target_os = "macos")))]
fn vector_slice(value: &sol::pruv_owned::PruvOwned<i64>) -> &[i64] { value.as_slice() }

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for input in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let hand = lane!(hand, input);
                #[cfg(pruv)]
                println!("{}|{}", hand, lane!(sol, input));
                #[cfg(not(pruv))]
                println!("{hand}");
            }
        }
        #[cfg(all(pruv, not(target_os = "macos")))]
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("Unknown mode"),
    }
}
