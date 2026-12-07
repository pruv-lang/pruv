#![allow(dead_code)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

#[cfg(pruv_llvm)]
use api::pruv_elements::{
    Blocked, BlockedValue, CandidateView, DecisionKind, EndTime, MemRow,
    PruvOption as FieldOption, SkipFacts, SkipReason, SkipValue, TimeValue, ViewFacts,
};
#[cfg(pruv_llvm)]
use api::{pruv_owned::PruvOwned, Scope};
#[cfg(not(pruv_llvm))]
use api::*;
#[cfg(not(pruv_llvm))]
type FieldOption<T> = Option<T>;

use std::fmt::{Display, Write};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

#[cfg(pruv_llvm)]
fn field<T>(value: Option<T>) -> FieldOption<T> {
    match value { Some(v) => FieldOption::Some(v), None => FieldOption::None }
}
#[cfg(not(pruv_llvm))]
fn field<T>(value: Option<T>) -> FieldOption<T> { value }

#[cfg(pruv_llvm)]
fn optional<T>(value: FieldOption<T>) -> Option<T> {
    match value { FieldOption::Some(v) => Some(v), FieldOption::None => None }
}
#[cfg(not(pruv_llvm))]
fn optional<T>(value: FieldOption<T>) -> Option<T> { value }

#[cfg(pruv_llvm)]
fn native_text(value: String) -> PruvOwned<u8> { PruvOwned::from_str(&value) }
#[cfg(not(pruv_llvm))]
fn native_text(value: String) -> String { value }

#[cfg(pruv_llvm)]
fn native_vec<T: api::pruv_owned::PruvElement>(values: impl Iterator<Item = T>) -> PruvOwned<T> {
    let values: Vec<T> = values.collect();
    let mut out = PruvOwned::with_capacity(values.len().max(1));
    for value in values { out.push(value); }
    out
}
#[cfg(not(pruv_llvm))]
fn native_vec<T>(values: impl Iterator<Item = T>) -> Vec<T> { values.collect() }

fn string_field(token: &str) -> Option<String> {
    if token == "-" { return None; }
    let hex = token.strip_prefix('s').unwrap().as_bytes();
    let bytes = hex.chunks(2).map(|pair|
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect();
    Some(String::from_utf8(bytes).unwrap())
}

fn str_out(value: &str) -> String {
    let mut out = String::from("s");
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn option_out<T>(value: Option<T>, show: impl FnOnce(T) -> String) -> String {
    value.map_or_else(|| "-".to_owned(), show)
}

fn display<T: Display>(value: T) -> String { value.to_string() }

fn scope(token: &str) -> Scope {
    match token { "0" => Scope::Global, "1" => Scope::Project, "2" => Scope::Session, _ => panic!("scope") }
}
fn decision(token: &str) -> DecisionKind {
    match token {
        "0" => DecisionKind::Undecided, "1" => DecisionKind::Rules,
        "2" => DecisionKind::Auto, "3" => DecisionKind::Manual, "4" => DecisionKind::Dismissed,
        _ => panic!("decision"),
    }
}
fn blocked(token: &str) -> Option<Blocked> {
    match token {
        "-" => None, "0" => Some(Blocked::UnsavedResult), "1" => Some(Blocked::Temporary),
        "2" => Some(Blocked::SessionOff), _ => panic!("blocked"),
    }
}
fn skipped(token: &str) -> Option<SkipReason> {
    match token {
        "-" => None, "0" => Some(SkipReason::Sensitive), "1" => Some(SkipReason::Scope),
        "2" => Some(SkipReason::Limit), _ => panic!("skip"),
    }
}

fn view_out(view: CandidateView) -> String {
    let (blocked, edited, skipped) = (
        optional(view.blocked), optional(view.edited), optional(view.auto_skipped),
    );
    #[cfg(not(hand_lane))]
    let (blocked, edited, skipped) = (
        blocked.map(|v| v.reason), edited.map(|v| v.kind), skipped.map(|v| v.reason),
    );
    [
        display(view.state as u8),
        option_out(blocked, |v| display(v as u8)),
        option_out(optional(view.shown_text), |s| text_out(&s)),
        option_out(edited, |v| display(v as u8)),
        option_out(optional(view.undoable), |v| display(u8::from(v))),
        option_out(optional(view.removed), |v| display(u8::from(v))),
        option_out(optional(view.expired), |v| display(u8::from(v))),
        option_out(optional(view.changes_at), display),
        option_out(skipped, |v| display(v as u8)),
    ].join("\t")
}

#[cfg(pruv_llvm)]
fn text_out(value: &PruvOwned<u8>) -> String {
    str_out(std::str::from_utf8(value.as_slice()).unwrap())
}
#[cfg(not(pruv_llvm))]
fn text_out(value: &str) -> String { str_out(value) }

#[cfg(pruv_llvm)]
fn text_result(value: PruvOwned<u8>) -> String { text_out(&value) }
#[cfg(not(pruv_llvm))]
fn text_result(value: String) -> String { text_out(&value) }

#[cfg(pruv_llvm)]
fn positions_out(values: PruvOwned<api::MatchPosition>) -> String {
    values.as_slice().iter().map(|v| display(v.index)).collect::<Vec<_>>().join(",")
}
#[cfg(all(not(pruv_llvm), not(hand_lane)))]
fn positions_out(values: Vec<MatchPosition>) -> String {
    values.iter().map(|v| display(v.index)).collect::<Vec<_>>().join(",")
}
#[cfg(hand_lane)]
fn positions_out(values: Vec<u32>) -> String {
    values.iter().map(display).collect::<Vec<_>>().join(",")
}

type Call = Box<dyn Fn(bool) -> String>;

// Decode and construct native arguments once, before starting the performance timer.
fn prepare(line: &str) -> Call {
    let mut tokens = line.split('\t');
    let op = tokens.next().unwrap();
    let mut read = || tokens.next().unwrap();
    let flag = |s| s == "1";
    let time = |s: &str| if s == "-" { None } else { Some(s.parse::<i64>().unwrap()) };
    macro_rules! call {
        ($eval:expr, $format:expr) => {
            Box::new(move |show| {
                let value = black_box($eval);
                if show { ($format)(value) } else { String::new() }
            })
        };
    }
    match op {
        "candidate_owner" | "usage_key" => {
            let scope = scope(read());
            let session = string_field(read()).unwrap();
            let project = string_field(read());
            if op == "candidate_owner" {
                call!(api::candidate_owner(black_box(scope), &session, &project),
                    |value| option_out(value, |s: String| str_out(&s)))
            } else {
                call!(api::usage_key(black_box(scope), &session, &project), text_result)
            }
        }
        "same_in" => {
            let scope_value = scope(read());
            let owner = string_field(read());
            let text = string_field(read()).unwrap();
            let rows = native_vec(std::iter::from_fn(|| {
                let scope_value = scope(tokens.next()?);
                Some(MemRow {
                    scope: record_scope(scope_value),
                    project_id: field(string_field(tokens.next().unwrap()).map(native_text)),
                    session_id: field(string_field(tokens.next().unwrap()).map(native_text)),
                    text: native_text(string_field(tokens.next().unwrap()).unwrap()),
                    end_ms: field(time(tokens.next().unwrap())),
                })
            }));
            call!(api::same_in(black_box(&rows), scope_value, &owner, &text), positions_out)
        }
        "last_end" => {
            let ends = tokens.map(time);
            #[cfg(not(hand_lane))]
            let ends = ends.map(|at| EndTime { at: field(at.map(|ms| TimeValue { ms })) });
            let ends = native_vec(ends);
            call!(api::last_end(black_box(&ends)), |value| option_out(value, display))
        }
        "earlier" => {
            let (a, b) = (time(read()), time(read()));
            call!(api::earlier(black_box(a), b), |value| option_out(value, display))
        }
        "similar_clip" => {
            let text = string_field(read()).unwrap();
            call!(api::similar_clip(black_box(&text)), text_result)
        }
        "candidate_blocked" => {
            let (a, b, c, d) = (flag(read()), flag(read()), flag(read()), flag(read()));
            call!({
                let facts = api::BlockFacts { result_unsaved: a, persistence_error: b, temporary: c, memory_off: d };
                #[cfg(hand_lane)]
                let facts = &facts;
                api::candidate_blocked(black_box(facts))
            }, |value| option_out(value, |v| display(v as u8)))
        }
        "auto_skip" => {
            let (sensitive, scope, project_exists) = (flag(read()), scope(read()), flag(read()));
            let (chars, used, item_limit, scope_limit) = (
                read().parse().unwrap(), read().parse().unwrap(), read().parse().unwrap(), read().parse().unwrap(),
            );
            call!({
                let facts = SkipFacts { sensitive, scope: record_scope(scope), project_exists, chars, used, item_limit, scope_limit };
                #[cfg(hand_lane)]
                let facts = &facts;
                #[cfg(pruv_llvm)]
                let facts = &facts;
                api::auto_skip(black_box(facts))
            }, |value| option_out(value, |v| display(v as u8)))
        }
        "candidate_state" => {
            let blocked = blocked(read());
            #[cfg(not(hand_lane))]
            let blocked = blocked.map(|reason| BlockedValue { reason });
            let blocked = field(blocked);
            let decision = decision(read());
            let rule = flag(read());
            let candidate_text = native_text(string_field(read()).unwrap());
            let saved_text = field(string_field(read()).map(native_text));
            let current_text = field(string_field(read()).map(native_text));
            let revision_equal = flag(read());
            let current_end = field(time(read()));
            let candidate_end = field(time(read()));
            let now = read().parse().unwrap();
            let same_count = read().parse().unwrap();
            let same_end = field(time(read()));
            let similar_end = field(time(read()));
            let auto_save = flag(read());
            let skipped = skipped(read());
            #[cfg(not(hand_lane))]
            let skipped = skipped.map(|reason| SkipValue { reason });
            let skipped = field(skipped);
            let next_expiry = field(time(read()));
            let facts = ViewFacts {
                blocked, decision, rule, candidate_text, saved_text, current_text, revision_equal,
                current_end, candidate_end, now, same_count, same_end, similar_end, auto_save,
                skipped, next_expiry,
            };
            call!(api::candidate_state(black_box(&facts)), view_out)
        }
        _ => panic!("unknown cell {op}"),
    }
}

#[cfg(not(pruv_llvm))]
fn record_scope(value: Scope) -> Scope { value }

#[cfg(pruv_llvm)]
fn record_scope(value: Scope) -> api::pruv_elements::Scope {
    use api::pruv_elements::Scope as NativeScope;
    match value { Scope::Global => NativeScope::Global, Scope::Project => NativeScope::Project, Scope::Session => NativeScope::Session }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lines = io::stdin().lock().lines().map(Result::unwrap);
    match args.next().as_deref() {
        Some("cases") => {
            for line in lines { println!("{}", prepare(&line)(true)); }
        }
        Some("perf") => {
            let calls: Vec<_> = lines.map(|line| prepare(&line)).collect();
            assert!(!calls.is_empty());
            let iterations: usize = args.next().unwrap().parse().unwrap();
            let start = Instant::now();
            for i in 0..iterations { black_box(calls[i % calls.len()](false)); }
            println!("{:.3}", start.elapsed().as_secs_f64() * 1e9 / iterations as f64);
        }
        _ => panic!("expected cases or perf"),
    }
}
