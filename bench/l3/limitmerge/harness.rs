#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{fs, hint::black_box, time::Instant};

fn decode(s: &str) -> String {
    if s == "-" { return String::new(); }
    let bytes = (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(s: &str) -> String {
    if s.is_empty() { return "-".into(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn list<T>(s: &str, parse: fn(&str) -> T) -> Vec<T> {
    if s == "_" { return Vec::new(); }
    s.split(',').map(parse).collect()
}

fn ints(v: &[i64]) -> String {
    if v.is_empty() { return "_".into(); }
    v.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

struct Args<'a>(std::str::Split<'a, char>);
impl Args<'_> {
    fn next(&mut self) -> &str { self.0.next().unwrap() }
    fn string(&mut self) -> String { decode(self.next()) }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.next() == "1" }
    fn strings(&mut self) -> Vec<String> { list(self.next(), decode) }
    fn ints(&mut self) -> Vec<i64> { list(self.next(), |x| x.parse().unwrap()) }
    fn flags(&mut self) -> Vec<bool> { list(self.next(), |x| x == "1") }
    fn opt_int(&mut self) -> Option<i64> {
        let present = self.flag();
        let m = self.int();
        present.then_some(m)
    }
}

macro_rules! call {
    ($lane:ident, $entry:expr, $a:ident) => {{
        match $entry {
            "window_cap" => $lane::window_cap().to_string(),
            "ready_code" => $lane::ready_code().to_string(),
            "usage_limit_code" => $lane::usage_limit_code().to_string(),
            "safe_count_max" => $lane::safe_count_max().to_string(),
            "request_only_count" => $lane::request_only_count().to_string(),
            "request_only_id" => encode($lane::request_only_id($a.int()).as_ref()),
            "evidence_alive" => i64::from($lane::evidence_alive(&$a.string(), $a.opt_int(), $a.int())).to_string(),
            "merged_len" => $lane::merged_len($a.int(), $a.int()).to_string(),
            "merge_keep" => ints($lane::merge_keep(&$a.strings(), &$a.strings(), &$a.strings(),
                &$a.strings(), &$a.flags(), &$a.ints(), &$a.strings(), $a.flag(), $a.int()).as_slice()),
            "has_request_only" => i64::from($lane::has_request_only(&$a.strings())).to_string(),
            "without_request_only" => ints($lane::without_request_only(&$a.strings()).as_slice()),
            "released" => i64::from($lane::released($a.int(), $a.flag(), $a.flag(), $a.flag())).to_string(),
            "queried_state" => $lane::queried_state($a.int(), $a.flag(), &$a.strings(), &$a.strings(),
                &$a.strings(), &$a.strings(), &$a.flags(), &$a.ints(), &$a.strings(), $a.int()).to_string(),
            "has_live_limit_evidence" => i64::from($lane::has_live_limit_evidence(
                &$a.strings(), &$a.flags(), &$a.flags(), &$a.ints(), &$a.strings(), $a.int())).to_string(),
            "state_with_evidence" => $lane::state_with_evidence($a.int(), &$a.strings(), &$a.flags(),
                &$a.flags(), &$a.ints(), &$a.strings(), &$a.strings(), &$a.flags(), &$a.flags(),
                &$a.ints(), &$a.strings(), $a.int()).to_string(),
            "reset_count_ok" => i64::from($lane::reset_count_ok($a.flag(), $a.int())).to_string(),
            "usable_credit" => i64::from($lane::usable_credit(&$a.string(), &$a.string(), $a.flag(), $a.int())).to_string(),
            "reset_credits_earliest" => $lane::reset_credits_earliest(&$a.strings(), &$a.strings(),
                &$a.flags(), &$a.ints()).to_string(),
            e => panic!("unknown entry {e}"),
        }
    }};
}

macro_rules! merge_cell {
    ($lane:ident, $in_ids:ident, $in_scopes:ident, $ids:ident, $scopes:ident, $flags:ident, $minutes:ident, $dates:ident) => {{
        for _ in 0..100_000 {
            let (in_ids, in_scopes, ids, scopes, flags, minutes, dates) = black_box(
                (&$in_ids, &$in_scopes, &$ids, &$scopes, &$flags, &$minutes, &$dates));
            // 11 incoming windows leave room for one kept window, so the compare loops run.
            black_box($lane::merge_keep(in_ids, in_scopes, ids, scopes, flags, minutes, dates, false, 0));
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "cases" {
        for line in fs::read_to_string(&args[2]).unwrap().lines() {
            let mut fields = line.split('\t');
            let entry = fields.next().unwrap();
            fields.next();
            fields.next();
            let mut a = Args(fields.clone());
            let mut b = Args(fields);
            println!("{}\t{}", call!(hand, entry, a), call!(sol, entry, b));
        }
        return;
    }

    assert_eq!(args[1], "perf");
    let rounds = args[2].parse().unwrap();
    match args[3].as_str() {
        "M" => {
            let ids = vec!["grok-free".to_owned(); 12];
            let scopes: Vec<_> = (0..12).map(|i| i.to_string()).collect();
            let in_ids = ids[..11].to_vec();
            let in_scopes = scopes[..11].to_vec();
            let flags = vec![true; 12];
            let minutes = vec![1; 12];
            let dates = vec!["1970-01-01T00:00:00.000Z".to_owned(); 12];
            measure("merge_keep", rounds,
                || merge_cell!(hand, in_ids, in_scopes, ids, scopes, flags, minutes, dates),
                || merge_cell!(sol, in_ids, in_scopes, ids, scopes, flags, minutes, dates));
        }
        "L" => {
            let statuses: Vec<_> = (0..100_000).map(|i| if i % 3 == 0 { "used" } else { "available" }.to_owned()).collect();
            let types = vec!["codexRateLimits".to_owned(); 100_000];
            let flags = vec![true; 100_000];
            let ats: Vec<_> = (1..=100_000).rev().collect();
            measure("reset_credits_earliest", rounds,
                || { let (s,t,f,a) = black_box((&statuses,&types,&flags,&ats)); black_box(hand::reset_credits_earliest(s,t,f,a)); },
                || { let (s,t,f,a) = black_box((&statuses,&types,&flags,&ats)); black_box(sol::reset_credits_earliest(s,t,f,a)); });
        }
        cell => panic!("unknown cell {cell}"),
    }
}

fn measure(name: &str, rounds: usize, hand: impl Fn(), pruv: impl Fn()) {
    fn time(run: &impl Fn()) -> u128 {
        let start = Instant::now();
        run();
        start.elapsed().as_nanos()
    }
    let (mut a, mut b) = (Vec::with_capacity(rounds), Vec::with_capacity(rounds));
    for round in 0..rounds {
        if round % 2 == 0 {
            a.push(time(&hand));
            b.push(time(&pruv));
        } else {
            b.push(time(&pruv));
            a.push(time(&hand));
        }
    }
    a.sort_unstable();
    b.sort_unstable();
    println!("{name}\t{}\t{}", a[rounds / 2], b[rounds / 2]);
}
