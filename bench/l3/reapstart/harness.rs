
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    String::from_utf8((0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn encode(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn span(found: bool, start: usize, end: usize, text: &str) -> String {
    if !found {
        assert_eq!((start, end), (0, 0));
        return encode("N");
    }
    format!("{} {}", encode("S"), encode(&text[start..end]))
}

fn flag(arg: &str) -> bool {
    match arg { "1" => true, "0" => false, _ => panic!("invalid flag {arg}") }
}

macro_rules! eval {
    ($name:ident, $lane:ident) => {
        fn $name(args: &[&str]) -> String {
            match args {
                ["reap", text] => {
                    match $lane::judge_reap(&decode(text)) {
                        $lane::Reap::Unconfirmed => "0".into(),
                        $lane::Reap::Indeterminate => "1".into(),
                    }
                }
                ["stat", text] => {
                    let text = decode(text);
                    let out = $lane::stat_start_tick(&text);
                    span(out.found, out.start, out.end, &text)
                }
                ["start", text, windows, failed] => {
                    let text = decode(text);
                    let out = $lane::start_id(&text, flag(windows), flag(failed));
                    span(out.found, out.start, out.end, &text)
                }
                ["hold", clean, code, error] => {
                    let out = $lane::hold_fields(flag(clean), flag(code), flag(error));
                    format!("{} {} {}", out.clean as u8, out.numeric_code as u8, out.helper_error as u8)
                }
                ["body", id, error, i18n, reaped] => {
                    let out = $lane::result_body(flag(id), flag(error), flag(i18n), flag(reaped));
                    format!("{} {} {}", out.write as u8, out.include_i18n as u8, out.clean as u8)
                }
                ["ladder", windows, initial, first, last, clean] => {
                    let out = $lane::ladder_plan(flag(windows), flag(initial), flag(first), flag(last), flag(clean));
                    format!("{} {} {} {} {} {} {} {} {}", out.close_stdin as u8, out.taskkill as u8,
                        out.term as u8, out.kill as u8, out.first_wait, out.first_poll, out.reap_wait,
                        out.reap_poll, out.clean as u8)
                }
                _ => panic!("invalid case {args:?}"),
            }
        }
    };
}

eval!(eval_hand, hand);
eval!(eval_pruv, pruv);

fn time_loop<T>(iterations: usize, mut run: impl FnMut(usize) -> T) {
    let before = Instant::now();
    for i in 0..iterations { black_box(run(black_box(i))); }
    println!("{}", before.elapsed().as_nanos());
}

macro_rules! perf {
    ($name:ident, $lane:ident) => {
        fn $name(cell: &str) {
            match cell {
                "stat-M" => {
                    let line = format!("42 ({} tail) S {}123 45", ")".repeat(4041), "0 ".repeat(18));
                    assert_eq!(line.len(), 4096);
                    time_loop(500_000, |_| $lane::stat_start_tick(black_box(&line)));
                }
                "body-L" => {
                    let tail = "x".repeat(1 << 20);
                    time_loop(8_000_000, |i| {
                        // The host keeps the tail borrowed while it selects optional fields.
                        let policy = $lane::result_body(i & 1 == 0, i & 2 == 0, i & 4 == 0, i & 8 == 0);
                        (policy, black_box(tail.as_str()))
                    });
                }
                "reap-tiny" => {
                    let lines = ["reaped true tree=clean unbound=0", "reaped true tree=unknown unbound=-4",
                        "reaped false tree=clean unbound=0", "reaped true tree=left unbound=0"];
                    time_loop(2_000_000, |i| $lane::judge_reap(black_box(lines[i % lines.len()])));
                }
                "ladder-tiny" => time_loop(8_000_000, |i| $lane::ladder_plan(
                    i & 1 == 0, i & 2 == 0, i & 4 == 0, i & 8 == 0, i & 16 == 0)),
                _ => panic!("invalid smoke cell {cell}"),
            }
        }
    };
}

perf!(perf_hand, hand);
perf!(perf_pruv, pruv);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        match args[1].as_str() {
            "hand" => perf_hand(&args[2]),
            "pruv" => perf_pruv(&args[2]),
            _ => panic!("invalid smoke lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let args: Vec<_> = line.split_ascii_whitespace().collect();
        println!("{}|{}", eval_hand(&args), eval_pruv(&args));
    }
}
