#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::{hint::black_box, time::Instant};

trait Text {
    fn bytes(&self) -> &[u8];
}

impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

@OUTIMPL@

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() == 1 }
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Vec<String> {
        let count = self.number();
        (0..count).map(|_| self.string()).collect()
    }
}

fn hex(value: &impl Text) -> String {
    value.bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let mut w = Wire(line.split_whitespace());
            match w.0.next().unwrap() {
                "parse" => {
                    let name = $lane::normalise_event_name(&w.string());
                    let session = $lane::session_choice(&w.string(), &w.string(), &w.string());
                    let prompt = $lane::prompt_choice(&w.string(), &w.string());
                    let normalized = std::str::from_utf8(name.bytes()).unwrap();
                    if normalized.is_empty() {
                        println!("[\"\",0,0,0]");
                    } else {
                        println!("[{:?},{session},{prompt},{}]", hex(&name), $lane::event_code(normalized));
                    }
                }
                "apply" => {
                    let code = w.number();
                    let session = w.string();
                    let prompt = w.string();
                    let permission = w.flag();
                    let now = w.string();
                    let update = $lane::apply_event(code, &session, &prompt, permission, &now,
                        w.flag(), &w.string(), w.number(), w.number(), w.flag(), &w.string(),
                        w.flag(), &w.string());
                    let line = if update.set_last { hex(&$lane::prompt_line(&prompt)) } else { String::new() };
                    println!("[{},{},{},{},{},{},{},{},{:?}]", update.changed, update.set_cli,
                        update.started, update.state, update.state_at_set, update.set_last,
                        update.done_set, update.first_prompt, line);
                }
                "filter" => {
                    let (qt, query, st, source, kt, kind) =
                        (w.number(), w.string(), w.number(), w.string(), w.number(), w.string());
                    let status = $lane::filter_code(qt, &query, st, &source, kt, &kind,
                        w.number(), w.number(), w.number());
                    let is_string = w.flag();
                    let since = w.string();
                    if status == 0 {
                        println!("[0,{:?},{}]", hex(&$lane::trimmed_query(&query)),
                            $lane::since_kept(is_string, &since));
                    } else {
                        println!("[{status}]");
                    }
                }
                "key" => println!("{:?}", hex(&$lane::copy_key(&w.string(), &w.string()))),
                "targets" | "unequal" => {
                    let indexes = $lane::unused_targets(&w.strings(), &w.strings(), &w.strings());
                    println!("{:?}", indexes.as_slice());
                }
                op => panic!("unknown operation {op}"),
            }
            assert!(w.0.next().is_none());
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let sessions: Vec<_> = (0..500).map(|i| format!("ABCDEF00-1234-4321-FFFF-{i:012x}")).collect();
    let attachments = vec!["ABCDEF00-1234-4321-FFFF-0123456789ab".to_owned(); 500];
    let names = vec!["test file.txt".to_owned(); 500];
    let prompt = " \t \n".repeat((1 << 18) - 1024) + &"😀".repeat(1024);
    macro_rules! measure {
        ($lane:ident, $cell:expr, $round:expr, $count:expr, $result:expr) => {{
            let start = Instant::now();
            for _ in 0..$count { black_box($result); }
            println!("{} {} round {}: {:.1} ns/call", $cell, stringify!($lane), $round + 1,
                start.elapsed().as_nanos() as f64 / $count as f64);
        }};
    }
    macro_rules! cells {
        ($lane:ident, $round:expr) => {
            measure!($lane, "targets", $round, 2000, $lane::unused_targets(
                black_box(&sessions), black_box(&attachments), black_box(&names)));
            measure!($lane, "prompt", $round, 16, $lane::prompt_line(black_box(&prompt)));
            measure!($lane, "normalize", $round, 100_000,
                $lane::normalise_event_name(black_box("  User-Prompt_submit\t")));
        };
    }
    for round in 0..rounds {
        if round % 2 == 0 { cells!(hand, round); cells!(pruv, round); }
        else { cells!(pruv, round); cells!(hand, round); }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let source = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(source.parse().unwrap());
        return;
    }
    let input = std::fs::read_to_string(source).unwrap();
    match lane.as_str() {
        "hand" => cases!(hand, input),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, input),
        _ => panic!("unknown lane {lane}"),
    }
}
