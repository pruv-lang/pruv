#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead, Write as _};
use std::time::Instant;

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn hex(s: &str) -> Vec<u8> {
    if s == "_" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn recipe(s: &str, data: &mut Vec<u8>) {
    if s == "_" {
        return;
    }
    for token in s.split(',') {
        let (atom, repeat) = token.split_once('*').unwrap();
        let bytes = hex(atom);
        for _ in 0..repeat.parse::<usize>().unwrap() {
            data.extend_from_slice(&bytes);
        }
    }
}

fn number(s: &str) -> i64 { s.parse().unwrap() }
fn flag(s: &str) -> bool { number(s) != 0 }

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn read_output(values: &[i64], seqs: &[i64], ends: &[i64], data: &[u8]) -> String {
    assert!(values.len() >= 3 && values.len() % 4 == 3);
    let mut out = show(values);
    out.push(':');
    for (k, row) in values[..values.len() - 3].chunks_exact(4).enumerate() {
        if k > 0 { out.push(','); }
        let i = seqs.binary_search(&row[0]).unwrap();
        let start = if i == 0 { 0 } else { ends[i - 1] };
        let taken = row[2];
        if taken == 0 {
            out.push('_');
        } else {
            let lo = start + row[1];
            let hi = lo + taken;
            assert!(lo >= start && hi <= ends[i]);
            let text = String::from_utf8_lossy(&data[lo as usize..hi as usize]);
            for byte in text.bytes() {
                write!(out, "{byte:02x}").unwrap();
            }
        }
    }
    out
}

macro_rules! result_pair {
    ($f:ident($($arg:expr),*)) => {{
        (show(hand::$f($($arg),*).ints()), show(sol::$f($($arg),*).ints()))
    }};
}

macro_rules! flags {
    ($lane:ident, $state:expr, $created:expr, $updated:expr, $ended:expr, $error:expr, $model:expr) => {
        show(&[$lane::source_state($state), $lane::row_flags($created, $updated),
               $lane::source_flags($ended, $error), $lane::model_flag($model)])
    };
}

fn judge_case(line: &str) -> (String, String) {
    let t: Vec<_> = line.split_whitespace().collect();
    match t[0] {
        "K" => (
            show(&[hand::sources_page(), hand::conversations_page(), hand::read_byte_budget()]),
            show(&[sol::sources_page(), sol::conversations_page(), sol::read_byte_budget()]),
        ),
        "C" => {
            let mut data = Vec::new();
            recipe(t[4], &mut data);
            result_pair!(cut_piece(&data, number(t[1]), number(t[2]), number(t[3])))
        }
        "R" => {
            let mut data = Vec::new();
            let mut seqs = Vec::new();
            let mut ends = Vec::new();
            for row in t[3..].chunks_exact(2) {
                seqs.push(number(row[0]));
                recipe(row[1], &mut data);
                ends.push(data.len() as i64);
            }
            let offset = number(t[1]);
            let from = number(t[2]);
            let hand_rows = hand::read_rows_new(&seqs, &data, &ends);
            let pruv_rows = sol::read_rows_new(&seqs, &data, &ends);
            let hand = hand::plan_read(&hand_rows, offset, from);
            let pruv = sol::plan_read(&pruv_rows, offset, from);
            (read_output(hand.ints(), &seqs, &ends, &data),
             read_output(pruv.ints(), &seqs, &ends, &data))
        }
        "P" => result_pair!(page_tail(number(t[1]), number(t[2]), number(t[3]))),
        "N" => {
            let has: Vec<_> = t[1..8].iter().map(|s| flag(s)).collect();
            let vals: Vec<_> = t[8..].iter().map(|s| number(s)).collect();
            result_pair!(parse_counts(&has, &vals))
        }
        "O" => {
            let mask: Vec<_> = t[1..].iter().map(|s| flag(s)).collect();
            result_pair!(origin_keep(&mask))
        }
        "F" => {
            let state = String::from_utf8(hex(t[1])).unwrap();
            let error = String::from_utf8(hex(t[5])).unwrap();
            let model = String::from_utf8(hex(t[6])).unwrap();
            let (created, updated, ended) = (flag(t[2]), flag(t[3]), flag(t[4]));
            (flags!(hand, &state, created, updated, ended, &error, &model),
             flags!(sol, &state, created, updated, ended, &error, &model))
        }
        other => panic!("Unknown case {other}"),
    }
}

const EDGE: i64 = 200;

fn read_budget_used(remaining: i64) -> i64 {
    hand::read_byte_budget() - remaining
}

fn mix(check: u64, values: &[i64]) -> u64 {
    values.iter().fold(check ^ values.len() as u64, |hash, v| {
        hash.wrapping_mul(1099511628211) ^ *v as u64
    })
}

fn time(rounds: usize, cell: &str, lane: &str, mut run: impl FnMut() -> u64) -> u64 {
    let mut samples = Vec::with_capacity(rounds);
    let mut check = None;
    for _ in 0..rounds {
        let start = Instant::now();
        let result = black_box(run());
        samples.push(start.elapsed().as_nanos());
        assert_eq!(*check.get_or_insert(result), result);
    }
    samples.sort_unstable();
    let check = check.unwrap();
    println!("{cell} {lane} {} {check}", samples[rounds / 2]);
    check
}

macro_rules! perf_lane {
    ($lane:ident, $rounds:expr, $seqs:expr, $data:expr, $ends:expr,
     $cut_calls:expr, $pieces:expr, $budget:expr, $page_calls:expr) => {{
        let read = time($rounds, "plan_read", stringify!($lane), || {
            let rows = $lane::read_rows_new(black_box(&$seqs[..]),
                black_box(&$data[..]), black_box(&$ends[..]));
            // Page through the whole conversation, one call per page.
            let (mut check, mut offset, mut from) = (0, 0, 0);
            loop {
                let plan = $lane::plan_read(black_box(&rows), black_box(offset), black_box(from));
                let out = plan.ints();
                check = mix(check, out);
                let n = out.len();
                if out[n - 1] == 0 {
                    break check;
                }
                (offset, from) = (out[n - 3], out[n - 2]);
            }
        });
        let cut = time($rounds, "cut_piece", stringify!($lane), || {
            let mut check = 0;
            for i in 0..$cut_calls {
                let piece: &[u8] = &$pieces[i % 2];
                check = mix(check, $lane::cut_piece(black_box(piece), black_box($budget + 1),
                    black_box($budget), black_box(read_budget_used($budget))).ints());
            }
            check
        });
        let page = time($rounds, "page_tail", stringify!($lane), || {
            let mut check = 0;
            for i in 0..$page_calls {
                check = mix(check, $lane::page_tail(black_box(i as i64 - 50), black_box(100),
                                                   black_box($page_calls as i64)).ints());
            }
            check
        });
        [read, cut, page]
    }};
}

fn perf(rounds: usize, rows: usize, cut_calls: usize, page_calls: usize) {
    let mut data = Vec::new();
    let mut seqs = Vec::new();
    let mut ends = Vec::new();
    for i in 0..rows {
        seqs.push(i as i64 * 2);
        for _ in 0..(43 + i % 5) {
            data.extend_from_slice("Archive text 한글 🙂\n".as_bytes());
        }
        ends.push(data.len() as i64);
    }
    // The budget edge: only EDGE bytes are left of the read budget.
    let budget = EDGE;
    let plain = vec![b'a'; (budget + 1) as usize];
    let mut with_newline = plain.clone();
    with_newline[budget as usize / 2] = b'\n';
    let pieces = [plain, with_newline];
    let hand = perf_lane!(hand, rounds, &seqs, &data, &ends, cut_calls, pieces, budget, page_calls);
    let pruv = perf_lane!(sol, rounds, &seqs, &data, &ends, cut_calls, pieces, budget, page_calls);
    assert_eq!(hand, pruv, "Perf checksums differ");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let mut stdout = io::BufWriter::new(io::stdout().lock());
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = judge_case(&line.unwrap());
                writeln!(stdout, "{hand}|{pruv}").unwrap();
            }
            stdout.flush().unwrap();
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(),
                       args[4].parse().unwrap(), args[5].parse().unwrap()),
        mode => panic!("Unknown mode {mode}"),
    }
}
