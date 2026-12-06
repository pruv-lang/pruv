#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::time::Instant;

fn boolean(words: &[i64], index: usize) -> bool {
    match words[index] { 0 => false, 1 => true, _ => panic!("invalid boolean") }
}

macro_rules! facts {
    ($lane:ident, $v:expr) => {{
        let v = $v;
        $lane::KeyFacts {
            shift: boolean(v, 0), ctrl: boolean(v, 1), meta: boolean(v, 2), alt: boolean(v, 3),
            ready: boolean(v, 4), focus_in_menu: boolean(v, 5), in_sub: boolean(v, 6),
            has_current: boolean(v, 7), current_has_sub: boolean(v, 8), has_sub_owner: boolean(v, 9),
        }
    }};
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $v:expr) => {{
        let v = $v;
        let b = |i| boolean(v, i);
        match $op {
            "G" => format!("{:?}", $lane::kept_groups(v).as_slice()).replace(' ', ""),
            "Y" => i64::from($lane::any_group(v)).to_string(),
            "A" => $lane::activate_code(b(0), b(1), b(2), b(3)).to_string(),
            "R" => i64::from($lane::reopen_blocked(b(0), v[1])).to_string(),
            "S" => i64::from($lane::selection_extra_applies(b(0), b(1), b(2), b(3), b(4), b(5))).to_string(),
            "F" => {
                let f = $lane::open_flags(b(0), b(1), b(2), b(3), b(4));
                format!("{} {} {}", i64::from(f.anchored), i64::from(f.origin_is_hit), i64::from(f.refocus))
            }
            "O" => $lane::open_decision(b(0), b(1), b(2), b(3), b(4), b(5), b(6)).to_string(),
            "K" => {
                let a = $lane::menu_key(v[0], facts!($lane, &v[3..]), v[1], v[2]);
                format!("{} {}", a.action, a.target)
            }
            "T" => $lane::typeahead(&v[2..], v[0], v[1]).to_string(),
            "C" => $lane::context_event_gate(b(0), b(1), b(2), b(3), b(4), v[5], b(6),
                                             b(7), v[8], v[9], v[10], b(11), b(12)).to_string(),
            _ => panic!("unknown case"),
        }
    }};
}

fn case(line: &str) {
    let mut words = line.split_whitespace();
    let op = words.next().unwrap();
    let values: Vec<i64> = words.map(|word| word.parse().unwrap()).collect();
    print!("{}", dispatch!(hand, op, &values[..]));
    #[cfg(not(hand_only))]
    print!("|{}", dispatch!(sol, op, &values[..]));
    println!();
}

#[cfg(not(hand_only))]
fn measure<T>(reps: usize, mut call: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..reps { black_box(call()); }
    start.elapsed().as_secs_f64() * 1e9 / reps as f64
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, cell: &str) {
    let mut firsts = vec![i64::from(b'x'); 1024];
    firsts[1019] = i64::from(b'z');
    let bits = [0, 0, 0, 0, 1, 1, 0, 1, 0, 0];
    macro_rules! lane {
        ($impl:ident) => {{
            match cell {
                "tiny" => measure(200_000, || {
                    $impl::menu_key(black_box(2), black_box(facts!($impl, &bits)), black_box(7), black_box(8))
                }),
                "M" => measure(4000, || {
                    $impl::typeahead(black_box(&firsts), black_box(-1), black_box(i64::from(b'z')))
                }),
                _ => panic!("unknown cell"),
            }
        }};
    }
    for round in 0..rounds {
        let (hand_ns, pruv_ns) = if round % 2 == 0 { (lane!(hand), lane!(sol)) } else {
            let pruv_ns = lane!(sol);
            (lane!(hand), pruv_ns)
        };
        println!("{hand_ns} {pruv_ns}");
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() { case(line); }
        }
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("unknown mode"),
    }
}
