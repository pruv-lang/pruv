#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(s: &str) -> String {
    let mut out = String::from("s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
fn list(xs: &[String]) -> String {
    let mut out = xs.len().to_string();
    for x in xs {
        write!(out, " {}", hex(x)).unwrap();
    }
    out
}
fn mcp_hex(value: &McpText) -> String {
    let mut out = String::from("u");
    let mut units = value.units.iter().peekable();
    for (offset, c) in value.text.char_indices() {
        if units.peek().is_some_and(|unit| unit.offset == offset) {
            assert_eq!(c, '�');
            let code = units.next().unwrap().code;
            assert!((0xd800..=0xdfff).contains(&code));
            write!(out, "{code:04x}").unwrap();
        } else {
            for n in c.encode_utf16(&mut [0; 2]) {
                write!(out, "{n:04x}").unwrap();
            }
        }
    }
    assert!(units.next().is_none());
    out
}
fn mcp_list(items: &[McpText]) -> String {
    let mut out = items.len().to_string();
    for t in items {
        write!(out, " {}", mcp_hex(t)).unwrap();
    }
    out
}
fn print_link(result: Link) {
    match result {
        Link::Reject(r) => println!(
            "{}",
            match r {
                Reason::TooLong => "too-long",
                Reason::BadUrl => "bad-url",
                Reason::BadScheme => "bad-scheme",
                Reason::UserInfo => "user-info",
                Reason::Port => "port",
                Reason::BadHost => "bad-host",
                Reason::DuplicateParam => "duplicate-param",
                Reason::BadPath => "bad-path",
                Reason::BadSession => "bad-session",
                Reason::BadEngine => "bad-engine",
                Reason::BadConfig => "bad-config",
            }
        ),
        Link::Session(id, n) => println!("session {} {}", hex(&id), hex(&n)),
        Link::New(f, p, e, n) => println!(
            "new {} {} {} {} {}",
            hex(&f.text),
            f.high,
            hex(&p),
            hex(&e),
            hex(&n)
        ),
        Link::Http(name, url, h, d, n) => println!(
            "http {} {} 0 0 {} {} {}",
            hex(&name),
            mcp_hex(&url),
            list(&h),
            d,
            hex(&n)
        ),
        Link::Stdio(name, cmd, a, e, d, n) => println!(
            "stdio {} {} {} {} 0 {} {}",
            hex(&name),
            mcp_hex(&cmd),
            mcp_list(&a),
            list(&e),
            d,
            hex(&n)
        ),
    }
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split_ascii_whitespace();
        let fixture = parts.next().unwrap();
        if smoke && fixture == "-" {
            continue;
        }
        let op = parts.next().unwrap();
        let raw = unhex(parts.next().unwrap());
        let count: usize = parts.next().unwrap().parse().unwrap();
        let engines: Vec<String> = parts.map(unhex).collect();
        assert_eq!(count, engines.len());
        if smoke {
            let start = Instant::now();
            for _ in 0..1000 {
                if op == "S" {
                    black_box(strip_unsafe_text(black_box(&raw)));
                } else {
                    black_box(parse_lair_link(black_box(&raw), black_box(&engines)));
                }
            }
            println!("{}", start.elapsed().as_nanos());
        } else {
            match op {
                "S" => println!("S {}", hex(&strip_unsafe_text(&raw))),
                "P" => println!("P {}", hex(&prompt_text(&raw))),
                "L" => print_link(parse_lair_link(&raw, &engines)),
                _ => panic!(),
            }
        }
    }
}
