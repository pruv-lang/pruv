#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Fields<'a>(std::str::Split<'a, char>);

impl Fields<'_> {
    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn string(&mut self) -> String {
        let hex = self.0.next().unwrap();
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn list<T>(&mut self, get: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.int()).map(|_| get(self)).collect()
    }
}

macro_rules! call {
    ($lane:ident, $op:expr, $wire:expr) => {{
        let mut f = Fields($wire.clone());
        let code = match $op {
            "uuid" => i64::from($lane::session_id_ok(&f.string())),
            "ids" => i64::from($lane::history_ids_ok(&f.list(Fields::string))),
            "strings" => $lane::strings_code(f.int(), &f.list(Fields::int)),
            "codeInput" => $lane::code_input_code(
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
            ),
            "fill" => $lane::profile_fill_code(f.int(), f.int(), f.int(), &f.list(Fields::int)),
            "profileInput" => $lane::profile_input_code(
                f.int(),
                &f.list(Fields::int),
                &f.list(Fields::string),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
            ),
            "importInput" => $lane::import_input_code(
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
            ),
            "historyQueryOf" => $lane::history_query_code(
                f.int(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                f.int(),
                f.int(),
                f.int(),
                f.int(),
                &f.string(),
            ),
            "historyTargetOf" => $lane::history_target_code(
                f.int(),
                f.int(),
                &f.list(Fields::string),
                &f.string(),
                &f.string(),
            ),
            "bookmarkActionOf" => $lane::bookmark_action_code(
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
                f.int(),
                &f.string(),
            ),
            _ => panic!("unknown operation"),
        };
        assert!(f.0.next().is_none(), "unused fields for {}", $op);
        code
    }};
}

fn smoke(rounds: usize) {
    let ids = vec!["0123456789".to_owned(); 10_000];
    let uuid = "01234567-abcd-9876-ABCD-0123456789ef";
    fn sample(calls: usize, run: &impl Fn() -> i64) -> (u128, i64) {
        let start = Instant::now();
        let mut checksum = 0;
        for _ in 0..calls {
            checksum += black_box(run());
        }
        (start.elapsed().as_nanos(), checksum)
    }

    fn cell(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> i64, pruv: impl Fn() -> i64) {
        let mut hand_ns = Vec::new();
        let mut pruv_ns = Vec::new();
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (sample(calls, &hand), sample(calls, &pruv))
            } else {
                let p = sample(calls, &pruv);
                (sample(calls, &hand), p)
            };
            assert_eq!(h.1, p.1);
            hand_ns.push(h.0);
            pruv_ns.push(p.0);
        }
        hand_ns.sort_unstable();
        pruv_ns.sort_unstable();
        let h = hand_ns[rounds / 2];
        let p = pruv_ns[rounds / 2];
        println!("{name} calls={calls} hand={h}ns pruv={p}ns ratio={:.3}", p as f64 / h.max(1) as f64);
    }

    cell("history_ids_ok L", rounds, 200,
        || i64::from(hand::history_ids_ok(black_box(&ids))),
        || i64::from(sol::history_ids_ok(black_box(&ids))));
    cell("session_id_ok M", rounds, 100_000,
        || i64::from(hand::session_id_ok(black_box(uuid))),
        || i64::from(sol::session_id_ok(black_box(uuid))));
    cell("code_input_code S", rounds, 1_000,
        || hand::code_input_code(black_box("text"), 1, black_box("sample"), 0, "", 0, "", 0, "", 0, ""),
        || sol::code_input_code(black_box("text"), 1, black_box("sample"), 0, "", 0, "", 0, "", 0, ""));
}

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("perf") {
        smoke(args.next().unwrap().parse().unwrap());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut wire = line.split('\t');
        let op = wire.next().unwrap();
        println!("{}\t{}", call!(hand, op, wire), call!(sol, op, wire));
    }
}
