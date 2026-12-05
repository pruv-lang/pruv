#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(text: &str) -> String {
    let text = text.strip_prefix('x').unwrap();
    let bytes = (0..text.len()).step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in bytes { write!(&mut out, "{byte:02x}").unwrap(); }
    out
}

fn items(word: &str) -> impl Iterator<Item = &str> {
    word.split(',').filter(|part| *part != "_")
}

fn indices(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

// Vec<bool> and Vec<i64> params are PruvOwned on the rs/llvm Pruv entry, plain Vecs elsewhere.
macro_rules! list {
    (hand, $value:expr) => { $value };
    (pruv, $value:expr) => {{
        let value = $value;
        #[cfg(llvm_backend)]
        let value = pruv::pruv_owned::PruvOwned::from_slice(&value);
        value
    }};
}

// An owned String result is PruvOwned<u8> on the rs/llvm Pruv entry.
macro_rules! owned_text {
    (hand, $value:expr) => { encode($value.as_bytes()) };
    (pruv, $value:expr) => {{
        let value = $value;
        #[cfg(llvm_backend)]
        let bytes = value.as_slice();
        #[cfg(not(llvm_backend))]
        let bytes = value.as_bytes();
        encode(bytes)
    }};
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let args = $args;
        let n = |i: usize| args[i].parse::<i64>().unwrap();
        let b = |i: usize| n(i) != 0;
        let s = |i: usize| decode(args[i]);
        let ns = |i: usize| items(args[i]).map(|part| part.parse::<i64>().unwrap()).collect::<Vec<_>>();
        let bs = |i: usize| items(args[i]).map(|part| part == "1").collect::<Vec<_>>();
        let ss = |i: usize| items(args[i]).map(decode).collect::<Vec<_>>();
        match $op {
            "progress" => $lane::progress_i18n_code(b(0)).to_string(),
            "notes" => {
                let notes = bs(2);
                let has_detail = bs(3);
                let details = ss(4);
                let titles = ss(5);
                let notes_in = list!($lane, notes.clone());
                let detail_in = list!($lane, has_detail.clone());
                let mut before = n(6);
                let mut parsed = Vec::new();
                let chosen = loop {
                    let index = $lane::next_note(b(0), b(1), &notes_in, &detail_in, &details, &titles, before);
                    if index < 0 { break -1; }
                    assert!(index < before);
                    parsed.push(index);
                    let i = index as usize;
                    let source = if has_detail[i] { &details[i] } else { &titles[i] };
                    if source.contains("LAIR_REPORT") || source.contains("LAIR_SUGGEST") || source.contains("LAIR_MEMORY") {
                        break index;
                    }
                    before = index;
                };
                format!("{chosen}/{}", indices(&parsed))
            }
            "overflow" => $lane::overflow_code(b(0), &s(1)).to_string(),
            "settle" => format!("{},{},{}", $lane::status_code(b(0), b(1)),
                $lane::error_i18n_code(b(2)), $lane::cause_code(b(3), b(4), b(5), b(6), &s(7))),
            "chain" => $lane::origin_chain(&ss(0), &ss(1), n(2)).to_string(),
            "steer" => i64::from($lane::human_steer(&list!($lane, ns(0)), &list!($lane, bs(1)), &list!($lane, bs(2)))).to_string(),
            "origin" => $lane::origin_code(b(0), b(1), b(2), b(3), b(4), b(5)).to_string(),
            "notice" => format!("{},{},{}", $lane::notice_kind(n(0)),
                $lane::notice_flags(n(0), b(1), b(2)),
                if n(0) == 0 { $lane::result_body_code(b(3)) } else if n(0) == 1 || n(0) == 2 { -1 }
                else { $lane::failed_i18n_code(b(4), b(5), b(6)) }),
            "hold" => {
                let code = $lane::hold_after(n(0), b(1));
                format!("{code},{},{}", encode($lane::hold_text(code).as_bytes()), encode($lane::hold_key(code).as_bytes()))
            }
            "reasons" => format!("{},{}", encode($lane::recovery_hold_reason().as_bytes()),
                encode($lane::recovery_failed_hold_reason().as_bytes())),
            "after" => i64::from($lane::queued_only_after_end(n(0), &s(1), &list!($lane, ns(2)), &list!($lane, bs(3)), &ss(4))).to_string(),
            "release" => indices($lane::release_hold(&list!($lane, ns(0)), &ss(1), &s(2), &list!($lane, ns(3)), &ss(4)).as_slice()),
            "recover" => indices($lane::hold_for_recovery(&list!($lane, ns(0)), &list!($lane, bs(1)), &ss(2), &list!($lane, ns(3)), &ss(4)).as_slice()),
            "cancel" => $lane::cancel_recovery(b(0), &ss(1), &s(2)).to_string(),
            "refusal" => $lane::refusal_code(b(0), b(1), b(2), b(3)).to_string(),
            "batch" => indices($lane::batch(&list!($lane, ns(0)), &list!($lane, bs(1)), &list!($lane, bs(2)), &list!($lane, ns(3)), &list!($lane, bs(4)), &list!($lane, ns(5)), &list!($lane, ns(6)), &list!($lane, ns(7)), b(8)).as_slice()),
            "spec" => {
                let delivery = bs(0);
                let ai = $lane::ai_written_all(&list!($lane, delivery.clone()), &list!($lane, bs(1)));
                let flags = $lane::spec_flags(b(2), b(3), ai, b(4), b(5), b(6), b(7), b(8), b(9));
                format!("{},{},{},{},{}", $lane::head_item(&list!($lane, delivery.clone())), i64::from(ai), flags,
                    indices($lane::attach_dedup(&ss(10)).as_slice()), owned_text!($lane, $lane::text_join(&ss(11))))
            }
            "supersede" => indices($lane::supersede(&ss(0), &list!($lane, bs(1)), &s(2)).as_slice()),
            op => panic!("unknown operation: {op}"),
        }
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let args = words.collect::<Vec<_>>();
        println!("{}|{}", dispatch!(hand, op, &args), dispatch!(pruv, op, &args));
    }
}

fn time(round: usize, lane: &str, cell: &str, run: impl FnOnce()) {
    let start = Instant::now();
    run();
    println!("{round} {lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize, size: usize) {
    let chain_size = 10_000;
    let ids: Vec<_> = (0..chain_size).map(|i| format!("turn-{i}")).collect();
    let next: Vec<_> = (0..chain_size).map(|i| if i == 0 { String::new() } else { ids[i - 1].clone() }).collect();
    let attachments: Vec<_> = (0..size).map(|i| format!("file-{}", i % (size / 2).max(1))).collect();
    let zeros = vec![0; size];
    let no = vec![false; size];
    let delivery: Vec<_> = (0..size).map(|i| i % 2 == 0).collect();

    macro_rules! measure {
        ($lane:ident, $round:expr) => {{
            let zeros = list!($lane, zeros.clone());
            let no = list!($lane, no.clone());
            let delivery = list!($lane, delivery.clone());
            time($round, stringify!($lane), "origin_chain", || {
                assert_eq!(black_box($lane::origin_chain(black_box(&ids), black_box(&next), chain_size as i64 - 1)), 0);
            });
            time($round, stringify!($lane), "batch", || {
                let out = black_box($lane::batch(black_box(&zeros), black_box(&delivery), &no, &zeros,
                    &no, &zeros, &zeros, &zeros, true));
                assert_eq!(out.as_slice().len(), size);
            });
            time($round, stringify!($lane), "attach_dedup", || {
                let out = black_box($lane::attach_dedup(black_box(&attachments)));
                assert_eq!(out.as_slice().len(), (size / 2).max(1));
            });
        }};
    }

    for round in 0..rounds {
        if round % 2 == 0 {
            measure!(hand, round);
            measure!(pruv, round);
        } else {
            measure!(pruv, round);
            measure!(hand, round);
        }
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        mode => panic!("unknown mode: {mode}"),
    }
}
