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
#[cfg(hand)]
use sol::summarize as sample;
use sol::*;
#[cfg(not(hand))]
use sol::{
    pruv_m_t_2_4_gate_11_EffectActor as EffectActor, pruv_m_t_2_4_gate_3_Via as Via,
    pruv_m_t_2_4_gate_4_Args as Args, pruv_m_t_2_4_gate_5_Value as Value,
    pruv_m_t_2_4_gate_6_Append as Append, pruv_m_t_2_4_gate_6_Detail as Detail,
    pruv_m_t_2_4_gate_6_Effect as Effect, pruv_m_t_2_4_gate_6_Intent as Intent,
    pruv_m_t_2_4_gate_6_Scalar as Scalar, pruv_m_t_2_4_gate_6_Update as Update,
    pruv_m_t_2_4_gate_7_Outcome as Outcome, pruv_m_t_2_4_gate_8_Recorder as Recorder,
};
use std::{
    fmt::Write,
    hint::black_box,
    io::{self, BufRead},
    str::SplitWhitespace,
    time::Instant,
};

fn decode(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}
fn optional(token: &str) -> Option<String> {
    (token != "-").then(|| decode(token))
}
fn value(t: &str) -> Value {
    match t {
        "-" => Value::Other,
        "b0" => Value::Flag(false),
        "b1" => Value::Flag(true),
        _ if t.starts_with('n') => {
            Value::Number(f64::from_bits(u64::from_str_radix(&t[1..], 16).unwrap()))
        }
        _ => Value::Text(decode(t)),
    }
}
fn outcome(t: &str) -> Outcome {
    match t {
        "done" => Outcome::Done,
        "failed" => Outcome::Failed,
        "unknown" => Outcome::Unknown,
        _ => panic!(),
    }
}
fn name(x: &Outcome) -> &'static str {
    match x {
        Outcome::Done => "done",
        Outcome::Failed => "failed",
        Outcome::Unknown => "unknown",
    }
}
fn effect(it: &mut SplitWhitespace) -> Effect {
    let mut next = || it.next().unwrap();
    let actor = match next() {
        "person" => EffectActor::Person(
            match next() {
                "window" => Via::Window,
                "remote" => Via::Remote,
                _ => panic!(),
            },
            optional(next()),
        ),
        "ai" => EffectActor::Ai(decode(next()), optional(next()), optional(next())),
        "task" => EffectActor::Task(decode(next()), optional(next())),
        _ => panic!(),
    };
    Effect {
        actor,
        action: decode(next()),
        target: decode(next()),
        outcome: outcome(next()),
        effect_key: optional(next()),
        args: Args {
            on: value(next()),
            seconds: value(next()),
            timeout_seconds: value(next()),
            exit_code: value(next()),
            idle_seconds: value(next()),
            retry_max: value(next()),
            retry_delay_seconds: value(next()),
            ai_daily_max: value(next()),
            depth: value(next()),
            max_depth: value(next()),
            max_per_root: value(next()),
            max_per_hour: value(next()),
            root_depth: value(next()),
            action: value(next()),
            repeat_kind: value(next()),
            limit: value(next()),
            has_precheck: value(next()),
        },
    }
}

fn hex(out: &mut String, bytes: &[u8]) {
    for b in bytes {
        write!(out, "{b:02x}").unwrap();
    }
}
fn text(out: &mut String, s: &str) {
    out.push_str(" s");
    hex(out, s.as_bytes());
}
fn opt(out: &mut String, s: &Option<String>) {
    if let Some(t) = s {
        text(out, t)
    } else {
        out.push_str(" -")
    }
}
fn actor(out: &mut String, a: &EffectActor) {
    match a {
        EffectActor::Person(via, device) => {
            out.push_str(match via {
                Via::Window => " person window",
                Via::Remote => " person remote",
            });
            opt(out, device);
        }
        EffectActor::Ai(session, engine, turn) => {
            out.push_str(" ai");
            text(out, session);
            opt(out, engine);
            opt(out, turn);
        }
        EffectActor::Task(schedule, run) => {
            out.push_str(" task");
            text(out, schedule);
            opt(out, run);
        }
    }
}
fn detail(out: &mut String, d: &Detail) {
    for x in [
        &d.on,
        &d.seconds,
        &d.timeout_seconds,
        &d.exit_code,
        &d.idle_seconds,
        &d.retry_max,
        &d.retry_delay_seconds,
        &d.ai_daily_max,
        &d.depth,
        &d.max_depth,
        &d.max_per_root,
        &d.max_per_hour,
        &d.root_depth,
    ] {
        match x {
            Scalar::Omit => out.push_str(" -"),
            Scalar::Flag(b) => out.push_str(if *b { " b1" } else { " b0" }),
            Scalar::Number(n) => write!(out, " n{:016x}", n.to_bits()).unwrap(),
        }
    }
    opt(out, &d.action);
    opt(out, &d.repeat_kind);
    opt(out, &d.limit);
    out.push_str(match d.has_precheck {
        None => " -",
        Some(true) => " b1",
        Some(false) => " b0",
    });
}

fn smoke(args: &Args) {
    for _ in 0..1000 {
        black_box(sample(black_box(args)));
    }
    let start = Instant::now();
    for _ in 0..50000 {
        black_box(sample(black_box(args)));
    }
    println!("{}", start.elapsed().as_nanos());
}

fn main() {
    let timing = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut it = line.split_whitespace();
        let mut out = String::new();
        let mut gate = Recorder { reported: false };
        let mut intents = Recorder { reported: false };
        while let Some(op) = it.next() {
            let id = decode(it.next().unwrap());
            let now = it.next().unwrap().parse().unwrap();
            let answer = match it.next().unwrap() {
                "ok" => Append::Ok,
                "false" => Append::Refused,
                "throw" => Append::Threw,
                _ => panic!(),
            };
            let e = effect(&mut it);
            if timing {
                return smoke(&e.args);
            }
            let before = op == "intent";
            let direct = op == "prepare";
            let r = if before { &mut intents } else { &mut gate };
            #[cfg(hand)]
            let (row, mut intent, log) = if direct {
                (
                    prepare_effect(e, id, now),
                    Intent {
                        id: None,
                        settled: false,
                    },
                    false,
                )
            } else {
                let a = r.record(e, id, now, answer, before);
                (a.row, a.intent, a.log)
            };
            #[cfg(not(hand))]
            let row = write_row(*r, e, id.into(), now, answer, before, direct);
            #[cfg(not(hand))]
            let (mut intent, log) = {
                *r = row.recorder;
                (row.intent, row.log)
            };
            out.push_str(if direct { " P" } else { " A" });
            text(&mut out, &row.id);
            text(&mut out, &row.at);
            actor(&mut out, &row.actor);
            out.push_str(" a");
            #[cfg(hand)]
            for u in row.action {
                hex(&mut out, &u.to_le_bytes());
            }
            #[cfg(not(hand))]
            hex(&mut out, &row.action);
            text(&mut out, &row.target);
            write!(out, " {}", name(&row.outcome)).unwrap();
            opt(&mut out, &row.effect_key);
            detail(&mut out, &row.detail);
            if log {
                out.push_str(" L");
            }
            let n: usize = it.next().unwrap().parse().unwrap();
            for _ in 0..n {
                let result = outcome(it.next().unwrap());
                let label = optional(it.next().unwrap());
                let threw = it.next().unwrap() == "1";
                #[cfg(hand)]
                let update = intent.settle(r, result, &label, threw);
                #[cfg(not(hand))]
                let update = {
                    let s = finish(intent, *r, result, &label, threw);
                    *r = s.recorder;
                    intent = s.intent;
                    s.update
                };
                if let Update::Call(id, result, label, log) = update {
                    out.push_str(" U");
                    text(&mut out, &id);
                    write!(out, " {}", name(&result)).unwrap();
                    opt(&mut out, &label);
                    if log {
                        out.push_str(" L");
                    }
                }
            }
        }
        println!("{}", out.trim_start());
    }
}
