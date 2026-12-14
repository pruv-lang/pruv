#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/full.rs"]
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

#[cfg(hand)]
struct Op {
    kind: i64,
    key: String,
    reason: Option<String>,
    value: i64,
}

#[cfg(hand)]
struct Row {
    kind: i64,
    key: String,
    value: i64,
}

#[cfg(hand)]
fn judge(ops: &Vec<Op>) -> Vec<Row> {
    let row = |kind, value| Row {
        kind,
        key: String::new(),
        value,
    };
    let mut s = new_state();
    let mut rows: Vec<Row> = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let r = match op.kind {
            0 => row(0, is_large_folder(&mut s, &op.key, op.value) as i64),
            1 => row(
                1,
                note_large_folder(&mut s, &op.key, &op.reason, op.value) as i64,
            ),
            2 => row(2, begin_probe(&mut s, &op.key, i as i64) as i64),
            3 => row(3, pending_probe(&s, &op.key).unwrap_or(-1)),
            4 => {
                let j = op.value as usize;
                done_probe(&mut s, &ops[j].key, rows[j].value == 1);
                row(4, -1)
            }
            5 => match take_large_notice(&mut s, &op.key, op.value != 0) {
                Some(key) => Row {
                    kind: 5,
                    key,
                    value: 0,
                },
                None => row(5, -1),
            },
            _ => unreachable!(),
        };
        rows.push(r);
    }
    rows.push(row(6, MAX_FILE_BYTES));
    rows.push(row(7, CROSS_EDIT_LIMIT));
    rows.push(row(8, LARGE_FOLDER_RECHECK_MS));
    rows.push(row(9, s.large_at.len() as i64));
    for key in &s.folders {
        rows.push(Row {
            kind: 10,
            key: key.clone(),
            value: s.large_at[key],
        });
    }
    rows.push(row(11, s.noticed.len() as i64));
    for key in &s.sessions {
        rows.push(Row {
            kind: 12,
            key: key.clone(),
            value: s.noticed.contains(key) as i64,
        });
    }
    rows.push(row(13, s.probing.len() as i64));
    for (i, op) in ops.iter().enumerate() {
        if op.kind == 2 && pending_probe(&s, &op.key) == Some(i as i64) {
            rows.push(Row {
                kind: 14,
                key: op.key.clone(),
                value: i as i64,
            });
        }
    }
    rows
}

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    let mut lines = io::stdin().lock().lines().map(Result::unwrap);
    while let Some(count) = lines.next() {
        let ops = (0..count.parse::<usize>().unwrap())
            .map(|_| {
                let line = lines.next().unwrap();
                let mut parts = line.split_whitespace();
                let kind = parts.next().unwrap().parse().unwrap();
                let key = unhex(parts.next().unwrap());
                let reason = match parts.next().unwrap() {
                    "-" => None,
                    s => Some(unhex(s)),
                };
                let value = parts.next().unwrap().parse().unwrap();
                assert!(parts.next().is_none());
                Op {
                    kind,
                    key,
                    reason,
                    value,
                }
            })
            .collect::<Vec<_>>();
        if smoke {
            for _ in 0..3 {
                black_box(judge(black_box(&ops)));
            }
            let start = Instant::now();
            for _ in 0..20 {
                black_box(judge(black_box(&ops)));
            }
            println!("{}", start.elapsed().as_nanos());
            continue;
        }
        let mut out = String::new();
        for r in judge(&ops) {
            write!(out, "{}:{}:", r.kind, r.value).unwrap();
            for b in r.key.bytes() {
                write!(out, "{b:02x}").unwrap();
            }
            out.push('|');
        }
        println!("{out}");
    }
}
