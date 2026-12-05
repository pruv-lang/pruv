#[allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[allow(dead_code)]
#[path = "@SOL@"]
mod solution;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::{FromStr, SplitWhitespace};
use std::time::Instant;

struct Input<'a>(SplitWhitespace<'a>);

impl Input<'_> {
    fn word(&mut self) -> &str {
        self.0.next().expect("missing input field")
    }

    fn get<T: FromStr>(&mut self) -> T {
        self.word().parse().ok().expect("invalid input field")
    }

    fn text(&mut self) -> String {
        let hex = self.word().as_bytes();
        if hex == b"-" {
            return String::new();
        }
        assert_eq!(hex.len() % 2, 0);
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn exercise<T, R: Copy>(rounds: usize, args: R, mut call: impl FnMut(R) -> T) -> T {
    if rounds == 0 {
        return call(args);
    }
    let start = Instant::now();
    for _ in 1..rounds {
        black_box(call(black_box(args)));
    }
    let result = black_box(call(black_box(args)));
    eprintln!("{}", start.elapsed().as_secs_f64() * 1e9 / rounds as f64);
    result
}

#[cfg(llvm_backend)]
fn solution_text(bytes: solution::pruv_owned::PruvOwned<u8>) -> String {
    std::str::from_utf8(bytes.as_slice()).unwrap().to_owned()
}

#[cfg(not(llvm_backend))]
fn solution_text(value: String) -> String {
    value
}

macro_rules! lane {
    ($m:ident, $input:ident, $op:ident, $rounds:ident, $text:expr) => {{
        let input = &mut $input;
        match $op {
            "constants" => format!("{} {} {} {} {}", $m::version(), $m::save_ms(),
                                  $m::scope_limit(), $m::total_limit(), $m::url_limit()),
            "is_state" => i64::from($m::is_state(input.get())).to_string(),
            "is_count" => i64::from($m::is_count(input.get(), input.get())).to_string(),
            "read_entry" => {
                let required = (input.get(), input.get(), input.get(), input.get(), input.get());
                let origin = input.get();
                let has_url = input.get();
                let url = input.text();
                let optional = (input.get(), input.get(), input.get(), input.get(), input.get());
                exercise($rounds, (required, origin, has_url, url.as_str(), optional),
                    |((state, id, name, received, started), origin, has_url, url,
                      (path, total, ended, session, tab))| {
                        $m::read_entry(state, id, name, received, started, origin, has_url,
                                       url, path, total, ended, session, tab)
                    }).to_string()
            }
            "enforce_limits" => {
                let limits = (input.get(), input.get(), input.get());
                let len: usize = input.get();
                let mut scopes = Vec::with_capacity(len);
                let mut ids = Vec::with_capacity(len);
                let mut live = Vec::with_capacity(len);
                let mut started = Vec::with_capacity(len);
                for _ in 0..len {
                    scopes.push(input.get());
                    ids.push(input.get());
                    live.push(input.get());
                    started.push(input.get());
                }
                exercise($rounds, (scopes.as_slice(), ids.as_slice(), live.as_slice(),
                                   started.as_slice(), limits),
                    |(scopes, ids, live, started, (target, per_scope, total_max))| {
                        $m::enforce_limits(scopes, ids, live, started, target, per_scope, total_max)
                    }).as_slice().iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
            }
            "total_of" => $m::total_of(input.get()).to_string(),
            "refresh_state" => $m::refresh_state(input.get(), input.get()).to_string(),
            "refresh_notice" => $m::refresh_notice(input.get(), input.get(), input.get(),
                input.get(), input.get(), input.get()).to_string(),
            "finish_state" => $m::finish_state(input.get()).to_string(),
            "finish_received" => $m::finish_received(input.get(), input.get(), input.get()).to_string(),
            "control_code" => $m::control_code(input.get(), input.get(), input.get(),
                input.get(), input.get(), input.get(), input.get(), input.get(), input.get(),
                input.get(), input.get()).to_string(),
            "download_action_allowed" => i64::from($m::download_action_allowed(input.get(),
                input.get(), input.get(), input.get(), input.get())).to_string(),
            "row_buttons" => {
                let args = (input.get(), input.get(), input.get(), input.get(), input.get(), input.get());
                exercise($rounds, args, |(state, live, resume, missing, web, receive)| {
                    $m::row_buttons(state, live, resume, missing, web, receive)
                }).to_string()
            }
            "finished" => i64::from($m::finished(input.get())).to_string(),
            "bytes_text" => {
                let bytes = input.word().parse::<i64>().ok()
                    .filter(|bytes| (0..=9_007_199_254_740_991).contains(bytes))
                    .unwrap_or(-1);
                ($text)(exercise($rounds, bytes, $m::bytes_text))
            }
            "state_label" => $m::state_label(input.get(), input.get(), input.get(),
                input.get(), input.get()).to_string(),
            "percent" => $m::percent(input.get(), input.get()).to_string(),
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn run(line: &str, pruv: bool, rounds: usize) -> String {
    let mut input = Input(line.split_whitespace());
    let op = input.0.next().expect("missing operation");
    let result = if pruv {
        lane!(solution, input, op, rounds, solution_text)
    } else {
        lane!(hand, input, op, rounds, std::convert::identity)
    };
    assert!(input.0.next().is_none(), "trailing input for {op}");
    result
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        if args.len() == 3 {
            println!("{}", run(&line, args[1] == "pruv", args[2].parse().unwrap()));
        } else {
            println!("{}|{}", run(&line, false, 0), run(&line, true, 0));
        }
    }
}
