#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::hint::black_box;
use std::time::{Duration, Instant};

trait Output<T> {
    fn values(&self) -> &[T];
}
impl<T> Output<T> for Vec<T> {
    fn values(&self) -> &[T] { self }
}
@OUTIMPL@

#[derive(Default)]
struct Case {
    ids: Vec<String>,
    retry_of: Vec<String>,
    has_retry: Vec<bool>,
    followup_of: Vec<String>,
    has_followup: Vec<bool>,
    attempts: Vec<i64>,
    reference: String,
    earlier: String,
    has_earlier: bool,
    item: i64,
    mode: i64,
    status: i64,
    applying: bool,
    cleared: bool,
    has_changed: bool,
    has_outcome: bool,
    superseded: bool,
    reap_failed: Vec<bool>,
    has_place: Vec<bool>,
    has_count: bool,
    count: i64,
    release: String,
    process: i64,
    outcome: i64,
    applied: String,
    candidate_ids: Vec<String>,
}

fn text(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    String::from_utf8((0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn list<T>(word: &str, decode: impl FnMut(&str) -> T) -> Vec<T> {
    if word == "~" { return Vec::new(); }
    word.split(',').map(decode).collect()
}

fn number(word: &str) -> i64 { word.parse().unwrap() }
fn flag(word: &str) -> bool { word == "1" }

fn parse(line: &str) -> Case {
    let mut words = line.split_whitespace();
    let mut take = || words.next().unwrap();
    let case = Case {
        ids: list(take(), text), retry_of: list(take(), text), has_retry: list(take(), flag),
        followup_of: list(take(), text), has_followup: list(take(), flag), attempts: list(take(), number),
        reference: text(take()), earlier: text(take()), has_earlier: flag(take()), item: number(take()),
        mode: number(take()), status: number(take()), applying: flag(take()), cleared: flag(take()),
        has_changed: flag(take()), has_outcome: flag(take()), superseded: flag(take()),
        reap_failed: list(take(), flag), has_place: list(take(), flag),
        has_count: flag(take()), count: number(take()), release: text(take()), process: number(take()),
        outcome: number(take()), applied: text(take()), candidate_ids: list(take(), text),
    };
    assert!(words.next().is_none());
    case
}

macro_rules! evaluate {
    ($solution:ident, $case:expr) => {{
        let c = $case;
        let mut out = vec![$solution::first_attempt(), $solution::followup_limit(), $solution::short_id_chars(), $solution::resolve(&c.ids, &c.reference)];
        out.extend_from_slice($solution::retry_lineage(&c.ids, &c.retry_of, &c.has_retry, &c.attempts, &c.earlier, c.has_earlier).values());
        out.extend($solution::superseded(&c.ids, &c.retry_of, &c.has_retry, &c.followup_of, &c.has_followup, &c.attempts).values().iter().map(|&b| i64::from(b)));
        if c.item < 0 {
            out.extend([-1, 0]);
        } else {
            out.extend([$solution::latest(&c.ids, &c.retry_of, &c.has_retry, &c.followup_of, &c.has_followup, &c.attempts, c.item), $solution::next_attempt(&c.ids, &c.retry_of, &c.has_retry, &c.attempts, c.item)]);
        }
        out.push(i64::from($solution::kept_reap_failed(&c.reap_failed, &c.has_place)));
        out.push($solution::refusal(c.mode, c.superseded, c.status, c.applying, c.cleared, c.has_changed, c.has_outcome, &c.reap_failed, &c.has_place, c.count));
        if c.item < 0 {
            out.extend([0, -1]);
        } else {
            out.extend_from_slice($solution::refusal_at(&c.ids, &c.retry_of, &c.has_retry, &c.followup_of, &c.has_followup, &c.attempts, c.item, c.mode, c.status, c.applying, c.cleared, c.has_changed, c.has_outcome, &c.reap_failed, &c.has_place, c.count).values());
        }
        out.extend([$solution::followup_count_next(c.has_count, c.count), i64::from($solution::unknown_cleared(c.mode, &c.release, c.process))]);
        out.extend_from_slice($solution::base_candidate(c.mode, c.outcome, &c.applied, &c.candidate_ids).values());
        out.extend([$solution::retry_unknown_refusal(c.mode, &c.release, c.process), i64::from($solution::retry_reap_refusal(c.mode, &c.reap_failed, &c.has_place)), $solution::remaining_followups(c.mode, c.has_count, c.count)]);
        out.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
    }};
}

fn fixture(n: usize, chain: bool) -> Case {
    let mut c = Case::default();
    for i in 0..n {
        c.ids.push(format!("id{i:08}"));
        c.retry_of.push(if chain { String::new() } else { format!("origin{:08}", i % 10_000) });
        c.has_retry.push(!chain);
        c.followup_of.push(if chain && i > 0 { c.ids[i - 1].clone() } else { String::new() });
        c.has_followup.push(chain && i > 0);
        c.attempts.push(if chain { 1 } else { (i / 10_000 + 1) as i64 });
    }
    c
}

macro_rules! measure {
    ($solution:ident, $case:expr, $cell:expr) => {{
        let c = black_box($case);
        let start = Instant::now();
        match $cell {
            0 => { black_box($solution::superseded(&c.ids, &c.retry_of, &c.has_retry, &c.followup_of, &c.has_followup, &c.attempts)); }
            1 => { black_box($solution::latest(&c.ids, &c.retry_of, &c.has_retry, &c.followup_of, &c.has_followup, &c.attempts, c.item)); }
            2 => {
                for i in 0..1_000_000 {
                    let mode = black_box(i % 5);
                    let status = black_box(i % 7);
                    black_box($solution::refusal(mode, c.superseded, status, c.applying, c.cleared,
                        c.has_changed, c.has_outcome, &c.reap_failed, &c.has_place, c.count));
                }
            }
            _ => unreachable!(),
        }
        start.elapsed()
    }};
}

fn report(name: &str, round: usize, lane: &str, time: Duration) {
    println!("smoke {name} round {round} {lane} {:.3} ms", time.as_secs_f64() * 1000.0);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                let case = parse(line);
                println!("{}\t{}", evaluate!(hand, &case), evaluate!(sol, &case));
            }
        }
        "perf" => {
            let large = fixture(100_000, false);
            let chain = fixture(2_000, true);
            let live = Case {status: 1, reap_failed: vec![false, true], has_place: vec![false, true],
                candidate_ids: vec!["candidate".into()], ..Case::default()};
            for round in 0..args[2].parse::<usize>().unwrap() {
                for (cell, (name, case)) in [("superseded L", &large), ("latest L", &chain), ("refusal M", &live)].into_iter().enumerate() {
                    if round % 2 == 0 {
                        report(name, round + 1, "hand", measure!(hand, case, cell));
                        report(name, round + 1, "Pruv", measure!(sol, case, cell));
                    } else {
                        report(name, round + 1, "Pruv", measure!(sol, case, cell));
                        report(name, round + 1, "hand", measure!(hand, case, cell));
                    }
                }
            }
        }
        _ => unreachable!(),
    }
}
