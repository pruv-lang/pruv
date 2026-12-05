#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

#[cfg(pruv)]
use std::{hint::black_box, time::Instant};

fn decode(word: &str) -> String {
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

macro_rules! call {
    ($lane:expr, $entry:ident($($arg:expr),*)) => {
        match $lane {
            Lane::Hand => hand::$entry($($arg),*),
            #[cfg(pruv)]
            Lane::Pruv => sol::$entry($($arg),*),
        }
    };
}

fn with_child_rows<T>(
    lane: Lane,
    ids: &Vec<String>,
    temporary: &[bool],
    parent: &str,
    consume: impl FnOnce(&[i64]) -> T,
) -> T {
    match lane {
        Lane::Hand => consume(hand::child_rows(ids, temporary, parent).as_slice()),
        #[cfg(pruv)]
        Lane::Pruv => consume(sol::child_rows(ids, temporary, parent).as_slice()),
    }
}

fn case(line: &str, lane: Lane) -> String {
    let w: Vec<_> = line.split_whitespace().collect();
    let num = |i: usize| w[i].parse::<i64>().unwrap();
    let b = |i| num(i) != 0;
    match w[0] {
        "C" | "A" | "W" => {
            let id = decode(w[1]);
            let n = num(2) as usize;
            let ids: Vec<_> = w[3..3 + n].iter().map(|word| decode(word)).collect();
            match w[0] {
                "C" => {
                    let temporary: Vec<_> = (3 + n..w.len()).map(b).collect();
                    with_child_rows(lane, &ids, &temporary, &id, |rows| {
                        let rows: Vec<_> = rows.iter().map(i64::to_string).collect();
                        format!("[{}]", rows.join(","))
                    })
                }
                "A" => {
                    let kinds: Vec<_> = (3 + n..w.len()).map(num).collect();
                    call!(lane, attention_mask(&ids, &kinds, &id)).to_string()
                }
                _ => call!(lane, worktree_pick(&ids, &id)).to_string(),
            }
        }
        "R" => u8::from(call!(lane, sub_running(num(1), b(2)))).to_string(),
        "M" => u8::from(call!(lane, mergeable(num(1), b(2), num(3)))).to_string(),
        "S" => call!(lane, chip_state(num(1), b(2), b(3), b(4), b(5), b(6), b(7),
            num(8), num(9), num(10), num(11), num(12))).to_string(),
        _ => panic!("Unknown case {line}"),
    }
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let ids: Vec<_> = (0..200).map(|i| format!("id-{}", i % 43)).collect();
    let temporary: Vec<_> = (0..200).map(|i| i % 3 == 0).collect();
    let queries: Vec<_> = (0..60).map(|i| format!("id-{i}")).collect();
    for cell in ["chip_state", "child_rows", "worktree_pick"] {
        let sample = |lane| {
            let start = Instant::now();
            let mut sum = 0;
            for i in 0..12_000 {
                let i = black_box(i);
                let query = black_box(queries[i % queries.len()].as_str());
                let value = match cell {
                    "chip_state" => call!(lane, chip_state((i % 8) as i64, i % 3 == 0,
                        i % 11 == 0, i % 7 == 0, i % 5 == 0, i % 2 == 0, i % 3 == 1,
                        (i % 16) as i64, 0, 0, 0, (i % 2) as i64)),
                    "child_rows" => with_child_rows(lane, black_box(&ids), black_box(&temporary), query,
                        |rows| rows.iter().sum()),
                    _ => call!(lane, worktree_pick(black_box(&ids), query)),
                };
                sum += black_box(value);
            }
            (start.elapsed().as_nanos(), sum)
        };
        assert_eq!(sample(Lane::Hand).1, sample(Lane::Pruv).1);
        let (mut hand, mut pruv) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (sample(Lane::Hand), sample(Lane::Pruv))
            } else {
                let p = sample(Lane::Pruv);
                (sample(Lane::Hand), p)
            };
            assert_eq!(h.1, p.1);
            hand.push(h.0);
            pruv.push(p.0);
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        println!("{cell}: hand {} ns, Pruv {} ns per 12000 calls", hand[rounds / 2], pruv[rounds / 2]);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = case(line, Lane::Hand);
        #[cfg(pruv)]
        println!("{hand}|{}", case(line, Lane::Pruv));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
