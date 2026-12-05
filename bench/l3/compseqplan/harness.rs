#![allow(dead_code, unused_imports)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn items(word: &str) -> impl Iterator<Item = &str> {
    word.split(',').filter(|part| *part != "_")
}

fn ints(word: &str) -> Vec<i64> {
    items(word).map(|part| part.parse().unwrap()).collect()
}

fn texts(word: &str) -> Vec<String> {
    items(word)
        .map(|part| {
            let hex = part.strip_prefix('x').unwrap();
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            String::from_utf8(bytes).unwrap()
        })
        .collect()
}

fn join(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn case(line: &str) {
    let fields: Vec<_> = line.split(' ').collect();
    let (hand_result, sol_result) = match fields[0] {
        "migrate" => {
            let ok: Vec<_> = ints(fields[1]).into_iter().map(|value| value != 0).collect();
            let ids = texts(fields[2]);
            let prints = texts(fields[3]);
            #[cfg(llvm_backend)]
            let sol_ok = sol::pruv_owned::PruvOwned::from_slice(&ok);
            #[cfg(not(llvm_backend))]
            let sol_ok = &ok;
            (hand::migrate_plan(&ok, &ids, &prints), sol::migrate_plan(&sol_ok, &ids, &prints))
        }
        "read" => {
            let ids = texts(fields[1]);
            let seqs = ints(fields[2]);
            (hand::read_group(&ids, &seqs), sol::read_group(&ids, &seqs))
        }
        "write" => {
            let ids = texts(fields[1]);
            let prints = texts(fields[2]);
            let known_ids = texts(fields[3]);
            let known_prints = texts(fields[4]);
            let max = fields[5].parse().unwrap();
            (
                hand::write_plan(&ids, &prints, &known_ids, &known_prints, max),
                sol::write_plan(&ids, &prints, &known_ids, &known_prints, max),
            )
        }
        _ => panic!("unknown entry"),
    };
    println!("{}|{}", join(&hand_result), join(sol_result.as_slice()));
}

fn measure(rounds: usize, cell: &str, hand: impl Fn(), pruv: impl Fn()) {
    let lanes: [(&str, &dyn Fn()); 2] = [("hand", &hand), ("pruv", &pruv)];
    for (_, run) in lanes {
        run();
    }
    for round in 0..rounds {
        for offset in 0..2 {
            let (lane, run) = lanes[(round + offset) % 2];
            let start = Instant::now();
            run();
            println!("time {lane} {cell} {}", start.elapsed().as_nanos());
        }
    }
}

fn perf(rounds: usize, width: usize) {
    const KNOWN: usize = 10_000;
    const MIGRATE: usize = 100_000;
    let known_ids: Vec<_> = (0..KNOWN).map(|i| i.to_string()).collect();
    let known_prints: Vec<_> = (0..KNOWN).map(|i| format!("{i:0width$}")).collect();

    for cell in ["drop_append", "insert_middle", "swap"] {
        let mut ids = known_ids.clone();
        let mut prints = known_prints.clone();
        let extra = "new".to_owned();
        let extra_print = "x".repeat(width);
        match cell {
            "drop_append" => {
                ids.remove(0);
                prints.remove(0);
                ids.push(extra);
                prints.push(extra_print);
            }
            "insert_middle" => {
                ids.insert(KNOWN / 2, extra);
                prints.insert(KNOWN / 2, extra_print);
            }
            "swap" => {
                ids.swap(KNOWN / 2 - 1, KNOWN / 2);
                prints.swap(KNOWN / 2 - 1, KNOWN / 2);
            }
            _ => unreachable!(),
        }
        let max = (KNOWN - 1) as i64;
        measure(rounds, cell, || {
            black_box(hand::write_plan(black_box(&ids), &prints, &known_ids, &known_prints, max));
        }, || {
            black_box(sol::write_plan(black_box(&ids), &prints, &known_ids, &known_prints, max));
        });
    }

    let ok = vec![true; MIGRATE];
    let ids: Vec<_> = (0..MIGRATE).map(|i| (i % (MIGRATE / 2)).to_string()).collect();
    let texts: Vec<_> = ids.iter().map(|id| format!("{{\"id\":\"{id}\",\"v\":\"{}\"}}", "x".repeat(width))).collect();
    #[cfg(llvm_backend)]
    let sol_ok = sol::pruv_owned::PruvOwned::from_slice(&ok);
    #[cfg(not(llvm_backend))]
    let sol_ok = &ok;
    measure(rounds, "migrate", || {
        black_box(hand::migrate_plan(black_box(&ok), &ids, &texts));
    }, || {
        black_box(sol::migrate_plan(black_box(&sol_ok), &ids, &texts));
    });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                case(&line.unwrap());
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
