#![allow(dead_code, unused_imports, unused_parens, unused_variables, unused_mut)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[cfg(hand_only)]
use hand as sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

trait TextBytes {
    fn bytes(&self) -> &[u8];
}

impl TextBytes for String {
    fn bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

@TEXT_BYTES@

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn unhex_text(text: &str) -> String {
    String::from_utf8(unhex(text)).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 15) as usize] as char);
    }
    out
}

fn applies(changed: bool, old: &str, next: &str, bytes: [i64; 4]) -> bool {
    if !changed {
        return old == next;
    }
    let [old_from, old_to, insert_from, insert_to] = bytes.map(|n| n as usize);
    let Some(prefix) = old.get(..old_from) else { return false };
    let Some(suffix) = old.get(old_to..) else { return false };
    let Some(insert) = next.get(insert_from..insert_to) else { return false };
    let mut applied = String::with_capacity(next.len());
    applied.push_str(prefix);
    applied.push_str(insert);
    applied.push_str(suffix);
    old_from <= old_to && applied == next
}

macro_rules! run_case {
    ($lane:ident, $fields:expr) => {{
        let fields = $fields;
        match fields[0] {
            "W" => $lane::ai_window().to_string(),
            "N" => u8::from($lane::has_nul_head(&unhex(fields[1]))).to_string(),
            "M" => u8::from($lane::mixed_endings(&unhex_text(fields[1]))).to_string(),
            "E" => hex($lane::normalize_eol(&unhex_text(fields[1])).bytes()),
            "P" => $lane::page_stop(
                &unhex_text(fields[3]),
                fields[1].parse().unwrap(),
                fields[2].parse().unwrap(),
            )
            .to_string(),
            "C" => $lane::next_offset(fields[1].parse().unwrap(), fields[2].parse().unwrap())
                .map_or_else(|| "none".into(), |value| value.to_string()),
            "R" => {
                let old = unhex_text(fields[1]);
                let next = unhex_text(fields[2]);
                let result = $lane::replacement(&old, &next);
                let bytes = [
                    result.old_byte_from,
                    result.old_byte_to,
                    result.next_byte_from,
                    result.next_byte_to,
                ];
                format!(
                    "{} {} {} {} {} {} {} {} {} {}",
                    u8::from(result.changed),
                    result.from,
                    result.to,
                    result.insert_start,
                    result.insert_end,
                    bytes[0],
                    bytes[1],
                    bytes[2],
                    bytes[3],
                    u8::from(applies(result.changed, &old, &next, bytes))
                )
            }
            _ => panic!("unknown operation"),
        }
    }};
}

fn smoke(name: &str, rounds: usize, steps: [fn(&str, &str); 2], a: &str, b: &str) {
    const REPEATS: usize = 10;
    let mut total = [0.0; 2];
    for step in steps {
        step(black_box(a), black_box(b));
    }
    for round in 0..rounds {
        for offset in 0..2 {
            let side = (round + offset) % 2;
            let start = Instant::now();
            for _ in 0..REPEATS {
                steps[side](black_box(a), black_box(b));
            }
            total[side] += start.elapsed().as_secs_f64();
        }
    }
    let scale = 1e6 / (rounds * REPEATS) as f64;
    println!(
        "{name}: hand {:.2} us, Pruv {:.2} us, {:.2}x (smoke only)",
        total[0] * scale,
        total[1] * scale,
        total[1] / total[0]
    );
}

fn perf(rounds: usize) {
    const MIB: usize = 1 << 20;
    let old = "a".repeat(MIB);
    let mut next = old.clone();
    next.replace_range(MIB / 2..MIB / 2 + 1, "b");
    let crlf = "abcdefghijklmno\r\n".repeat(MIB / 17);
    let mut exact_crlf = crlf;
    exact_crlf.push_str(&"x".repeat(MIB - exact_crlf.len()));
    let mut mixed = exact_crlf.clone();
    mixed.replace_range(MIB - 1.., "\n");

    smoke("replacement L", rounds, [
        |a, b| { black_box(hand::replacement(a, b)); },
        |a, b| { black_box(sol::replacement(a, b)); },
    ], &old, &next);
    smoke("normalize_eol L", rounds, [
        |a, _| { black_box(hand::normalize_eol(a)); },
        |a, _| { black_box(sol::normalize_eol(a)); },
    ], &exact_crlf, "");
    smoke("mixed_endings L", rounds, [
        |a, _| { black_box(hand::mixed_endings(a)); },
        |a, _| { black_box(sol::mixed_endings(a)); },
    ], &mixed, "");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    if lane == "perf" {
        perf(args.next().unwrap().parse().unwrap());
        return;
    }
    assert!(lane == "hand" || lane == "pruv");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split('\t').collect();
        let result = if lane == "hand" {
            run_case!(hand, &fields)
        } else {
            run_case!(sol, &fields)
        };
        println!("{result}");
    }
}
