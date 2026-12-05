#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::hint::black_box;
use std::time::Instant;

#[derive(Default)]
struct Case {
    kind_ok: bool,
    id_is_str: bool,
    id: String,
    op: i64,
    d_is_str: bool,
    d: String,
    file_is_str: bool,
    file: String,
    cwd_is_str: bool,
    cwd: String,
    args_is_array: bool,
    args: Vec<String>,
    args_all_str: bool,
    env_is_object: bool,
    env_count: i64,
    env_all_str: bool,
    cols_is_int: bool,
    cols: i64,
    rows_is_int: bool,
    rows: i64,
    command_op: i64,
    event_type: i64,
    has_reason: bool,
    reason: String,
}

fn text(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(word: &str) -> bool { word == "1" }
fn number(word: &str) -> i64 { word.parse().unwrap() }

fn parse(line: &str) -> Case {
    let mut words = line.split_whitespace();
    let mut take = || words.next().unwrap();
    let c = Case {
        kind_ok: flag(take()), id_is_str: flag(take()), id: text(take()), op: number(take()),
        d_is_str: flag(take()), d: text(take()), file_is_str: flag(take()), file: text(take()),
        cwd_is_str: flag(take()), cwd: text(take()), args_is_array: flag(take()),
        args: match take() {
            "~" => Vec::new(),
            list => list.split(',').map(text).collect(),
        },
        args_all_str: flag(take()), env_is_object: flag(take()), env_count: number(take()),
        env_all_str: flag(take()), cols_is_int: flag(take()), cols: number(take()),
        rows_is_int: flag(take()), rows: number(take()), command_op: number(take()),
        event_type: number(take()), has_reason: flag(take()), reason: text(take()),
    };
    assert!(words.next().is_none());
    c
}

macro_rules! verdict {
    ($port:ident, $c:ident) => {
        $port::request_verdict($c.kind_ok, $c.id_is_str, &$c.id, $c.op, $c.d_is_str, &$c.d,
            $c.file_is_str, &$c.file, $c.cwd_is_str, &$c.cwd, $c.args_is_array, &$c.args,
            $c.args_all_str, $c.env_is_object, $c.env_count, $c.env_all_str,
            $c.cols_is_int, $c.cols, $c.rows_is_int, $c.rows)
    };
}

macro_rules! evaluate {
    ($port:ident, $c:ident) => {
        format!("{},{},{},{},{}", i64::from($port::id_ok(&$c.id)), verdict!($port, $c),
            $port::command_code($c.command_op), $port::event_code($c.event_type),
            i64::from($port::keeps_reason($c.has_reason, &$c.reason)))
    };
}

fn start(args: Vec<String>) -> Case {
    Case { kind_ok: true, id_is_str: true, id: "h-abcdefgh".into(), op: 3,
        file_is_str: true, file: "sh".into(), cwd_is_str: true, cwd: "/".into(),
        args_is_array: true, args, args_all_str: true, env_is_object: true, env_all_str: true,
        cols_is_int: true, cols: 80, rows_is_int: true, rows: 24, ..Case::default() }
}

macro_rules! measure {
    ($port:ident, $lane:literal, $name:ident, $round:ident, $case:ident, $calls:ident) => {{
        let start = Instant::now();
        for _ in 0..$calls {
            let c = black_box($case);
            black_box(verdict!($port, c));
        }
        println!("smoke {} round {} {} {:.3} ms ({} calls)", $name, $round, $lane,
            start.elapsed().as_secs_f64() * 1000.0, $calls);
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                let c = parse(line);
                println!("{}\t{}", evaluate!(hand, c), evaluate!(sol, c));
            }
        }
        "perf" => {
            let medium = start(vec!["-c".into(), "exit".into(), "é🚀".into()]);
            let write = Case { op: 2, d_is_str: true, d: "a".repeat(65536), ..start(vec![]) };
            let large = start(vec!["a".repeat(4096); 64]);
            for round in 1..=args[2].parse::<usize>().unwrap() {
                for (name, case, calls) in [("start M", &medium, 1_000_000),
                    ("write L", &write, 100_000), ("start L", &large, 100_000)] {
                    if round % 2 == 1 {
                        measure!(hand, "hand", name, round, case, calls);
                        measure!(sol, "Pruv", name, round, case, calls);
                    } else {
                        measure!(sol, "Pruv", name, round, case, calls);
                        measure!(hand, "hand", name, round, case, calls);
                    }
                }
            }
        }
        _ => unreachable!(),
    }
}
