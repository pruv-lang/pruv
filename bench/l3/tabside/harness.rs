#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_owned();
    }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

#[cfg(llvm_backend)]
fn encode_pruv(value: pruv::pruv_owned::PruvOwned<u8>) -> String {
    encode(value.as_slice())
}

#[cfg(not(llvm_backend))]
fn encode_pruv(value: String) -> String {
    encode(value.as_bytes())
}

macro_rules! prefix {
    (hand, $id:expr) => { encode(hand::host_tab_id($id).as_bytes()) };
    (pruv, $id:expr) => { encode_pruv(pruv::host_tab_id($id)) };
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let args: &[&str] = $args;
        let b = |i: usize| match args[i] {
            "0" => false,
            "1" => true,
            flag => panic!("invalid flag: {flag}"),
        };
        let flag = |value: bool| u8::from(value).to_string();
        let id = |i: usize| decode(args[i]);
        match $op {
            "host_tab_id" | "mark" | "mark_login" => prefix!($lane, &id(0)),
            "is_host_tab_id" => flag($lane::is_host_tab_id(&id(0))),
            "host_ops" => flag($lane::host_ops(b(0), b(1), b(2), b(3))),
            "host_tab_ops" => flag($lane::host_tab_ops(&id(0), b(1), b(2), b(3))),
            "mixed_bridge" => flag($lane::mixed_bridge(b(0), b(1), b(2))),
            "library_side_host" => flag($lane::library_side_host(b(0), b(1), b(2))),
            "tab_side_host" => flag($lane::tab_side_host(b(0), b(1))),
            "move_side" | "set_library_side" | "hold_host_library" => {
                let result = $lane::move_side(b(0), b(1), b(2), b(3), b(4));
                format!("{},{}", flag(result.library), flag(result.tab))
            }
            "attach_code" => $lane::attach_code(b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)).to_string(),
            "source_offset" => {
                let id = id(1);
                let offset = $lane::source_offset(b(0), &id);
                let suffix = id.get(offset..).map(|text| encode(text.as_bytes()));
                format!("{offset},{}", suffix.as_deref().unwrap_or("invalid"))
            }
            "relay_code" => $lane::relay_code(b(0), b(1), &id(2)).to_string(),
            "clear_side" => flag($lane::clear_side(b(0), &id(1), b(2), b(3))),
            op => panic!("unknown operation: {op}"),
        }
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let args: Vec<_> = words.collect();
        println!("{}|{}", dispatch!(hand, op, &args), dispatch!(pruv, op, &args));
    }
}

fn time(lane: &str, cell: &str, call: impl FnOnce()) {
    let start = Instant::now();
    call();
    println!("perf {lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize, size: usize) {
    let ids: Vec<_> = (0..size).map(|i| {
        let prefix = if i % 2 == 0 { "host:" } else { "guest" };
        format!("{prefix}{}", "x".repeat(3 + (i / 2) % 33))
    }).collect();
    macro_rules! lane {
        ($module:ident) => {{
            time(stringify!($module), "host_tab_id", || {
                for id in &ids {
                    black_box($module::host_tab_id(black_box(id.as_str())));
                }
            });
            time(stringify!($module), "is_host_tab_id", || {
                for id in &ids {
                    black_box($module::is_host_tab_id(black_box(id.as_str())));
                }
            });
        }};
    }
    for round in 0..rounds {
        if round % 2 == 0 {
            lane!(hand);
            lane!(pruv);
        } else {
            lane!(pruv);
            lane!(hand);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        mode => panic!("unknown mode: {mode}"),
    }
}
