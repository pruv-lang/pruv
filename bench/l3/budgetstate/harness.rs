#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod port;

use std::{fmt::Debug, hint::black_box, io::{self, BufRead}, str::{FromStr, SplitWhitespace}, time::Instant};

struct Words<'a>(SplitWhitespace<'a>);
impl<'a> Words<'a> {
    fn word(&mut self) -> &'a str { self.0.next().expect("missing token") }
    fn number<T: FromStr>(&mut self) -> T where T::Err: Debug { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number::<u8>() != 0 }
    fn maybe<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> Option<T> {
        if self.flag() { Some(read(self)) } else { None }
    }
    fn rows<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.number::<usize>()).map(|_| read(self)).collect()
    }
    fn string(&mut self) -> String {
        let token = self.word().strip_prefix('x').unwrap();
        String::from_utf8((0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i+2], 16).unwrap()).collect()).unwrap()
    }
}

fn hex(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in text.bytes() { write!(&mut out, "{b:02x}").unwrap(); }
    out
}

#[cfg(llvm)]
mod abi {
    use super::port::{self, pruv_elements as e, pruv_owned::PruvOwned};
    fn string(s: &str) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
    fn optional(s: &Option<String>) -> e::PruvOption<PruvOwned<u8>> {
        match s { Some(s) => e::PruvOption::Some(string(s)), None => e::PruvOption::None }
    }
    pub fn runs(rows: Vec<port::Run>) -> PruvOwned<e::Run> {
        let mut out = PruvOwned::with_capacity(rows.len()); for r in rows { out.push(e::Run { key: string(&r.key), waiting: r.waiting }); } out
    }
    pub fn verify(rows: Vec<port::Verify>) -> PruvOwned<e::Verify> {
        let mut out = PruvOwned::with_capacity(rows.len()); for r in rows { out.push(e::Verify { label: string(&r.label), status: optional(&r.status) }); } out
    }
    pub fn targets(t: port::Targets) -> e::Targets {
        e::Targets { present: t.present, confirmed: t.confirmed, candidate: t.candidate, unknown: t.unknown, note: optional(&t.note) }
    }
}
mod identity {
    pub fn runs<T>(value: T) -> T { value }
    pub fn verify<T>(value: T) -> T { value }
    pub fn targets<T>(value: T) -> T { value }
}
#[cfg(not(llvm))]
use identity as abi;

macro_rules! lane {
    ($name:ident, $m:ident, $abi:ident) => {
        mod $name {
            use super::*;
            use super::$m::*;
            use super::$abi as adapter;
            fn state(w: &mut Words) -> BState {
                match w.word() { "open" => BState::Open, "halted" => BState::Halted, "closed" => BState::Closed, x => panic!("{x}") }
            }
            fn origin(w: &mut Words) -> Origin {
                match w.word() { "user" => Origin::User, "schedule" => Origin::Schedule, "direct" => Origin::Direct, "release" => Origin::Release, x => panic!("{x}") }
            }
            fn size(w: &mut Words) -> Size {
                match w.word() { "1" => Size::One, "2" => Size::Two, "4" => Size::Four, "8" => Size::Eight, "unlimited" => Size::Unlimited, x => panic!("{x}") }
            }
            fn counter(w: &mut Words) -> Counter {
                match w.word() { "time" => Counter::Time, "delegations" => Counter::Delegations, "commands" => Counter::Commands, "reviews" => Counter::Reviews, "checks" => Counter::Checks, x => panic!("{x}") }
            }
            fn limits(w: &mut Words) -> Limits {
                Limits { time_minutes: w.number(), delegations: w.number(), commands: w.number(), reviews: w.number(), checks: w.number() }
            }
            fn unit(w: &mut Words) -> Unit {
                let l = limits(w);
                Unit { time_minutes: l.time_minutes, delegations: l.delegations, commands: l.commands,
                    reviews: l.reviews, checks: l.checks, default_unlimited: w.flag() }
            }
            fn used(w: &mut Words) -> Used {
                Used { active_ms: w.number(), delegations: w.number(), commands: w.number(), reviews: w.number(),
                    checks: w.number(), tools: w.number(), failures: w.number(), retries: w.number() }
            }
            fn show_limits(l: Limits) -> String {
                format!("{} {} {} {} {}", l.time_minutes, l.delegations, l.commands, l.reviews, l.checks)
            }
            fn show_used(u: Used) -> String {
                format!("{} {} {} {} {} {} {} {}", u.active_ms, u.delegations, u.commands, u.reviews, u.checks, u.tools, u.failures, u.retries)
            }
            fn trimmed(t: &str) -> String {
                let span = text_span(t);
                hex(&t[span.lo..span.hi])
            }
            pub fn eval(line: &str) -> String {
                let mut w = Words(line.split_whitespace());
                let out = match w.word() {
                    "charge" => {
                        let b = Budget { state: state(&mut w), unlimited: w.flag(), limits: limits(&mut w),
                            used: used(&mut w), halt_reason: w.maybe(counter), ended_quiet: false };
                        let what = Charge { delegations: w.number(), commands: w.number(), reviews: w.number(),
                            checks: w.number(), retries: w.number() };
                        format!("{:?} {}", charge_verdict(b, what), show_used(charged(b, what)))
                    }
                    "clock" => {
                        let s = state(&mut w);
                        let since = w.maybe(Words::number);
                        let runs = adapter::runs(w.rows(|w| Run { key: w.string(), waiting: w.flag() }));
                        format!("{:?}", clock_step(s, &runs, since))
                    }
                    "arm" => format!("{:?}", arm_step(w.flag(), w.number(), w.number())),
                    "fire" => format!("{:?}", fire_step(state(&mut w), w.flag(), w.number(), w.number(), w.number())),
                    "settle" => settle_added(w.number(), w.maybe(Words::number)).to_string(),
                    "open" => {
                        let u = unit(&mut w);
                        let s = w.maybe(size);
                        format!("{} {}", opened_unlimited(u, s), show_limits(opened_limits(u, s)))
                    }
                    "raise" => {
                        let s = state(&mut w);
                        let unlimited = w.flag();
                        let l = limits(&mut w);
                        let u = unit(&mut w);
                        let size = size(&mut w);
                        let since = w.maybe(Words::number);
                        match raised(s, unlimited, l, u, size) {
                            Some(next) => format!("true {} {}", raise_resettle(unlimited || size == Size::Unlimited, l, next, since), show_limits(next)),
                            None => format!("false false {}", show_limits(l)),
                        }
                    }
                    "decide" => {
                        let s = w.maybe(state);
                        let c = if w.flag() { Choice::Extend } else { Choice::End };
                        let l = limits(&mut w);
                        let u = unit(&mut w);
                        let size = w.maybe(size);
                        let verdict = decide_step(s, c);
                        let next = if matches!(verdict, Decide::Extended) { extended_limits(l, u, size) } else { l };
                        format!("{verdict:?} {}", show_limits(next))
                    }
                    "entry" => {
                        let s = w.maybe(state);
                        let o = origin(&mut w);
                        let quiet_end = w.flag();
                        let runs = w.number();
                        let quiet = w.flag();
                        let card = w.flag();
                        let found = s.is_some();
                        let v = s.unwrap_or(BState::Closed);
                        format!("{} {:?} {:?} {} {} {} {}", is_halted(s), attach(s), user_message_step(s, o),
                            reopen_ok(found, v, quiet_end), halt_ok(found, v), close_ok(v, runs, quiet), has_card(found, card))
                    }
                    "close" => {
                        let end = match w.word() { "quiet" => End::Quiet, "user-end" => End::UserEnd, "user-message" => End::UserMessage, x => panic!("{x}") };
                        let c = close(end, w.number());
                        // LLVM's ABI enums for this record do not implement Debug.
                        format!("{} {} {}", c.state as i64, c.how as i64, c.at)
                    }
                    "note" => {
                        let u = used(&mut w);
                        let found = w.flag();
                        let seen = w.flag();
                        show_used(note_tool(note_failure(u, found), found, seen))
                    }
                    "card" => {
                        let found = w.flag();
                        let deliverable = w.maybe(Words::string);
                        let done = w.rows(Words::string);
                        let targets = adapter::targets(Targets { present: w.flag(), confirmed: w.number(),
                            candidate: w.number(), unknown: w.number(), note: w.maybe(Words::string) });
                        let v = w.rows(|w| Verify { label: w.string(), status: w.maybe(Words::string) });
                        let conflicts = w.rows(Words::string);
                        let s = w.maybe(Words::string);
                        let normalized = v.iter().map(|v| trimmed(&v.label)).collect::<Vec<_>>();
                        let verify = adapter::verify(v);
                        let err = check_card(found, &deliverable, &done, &targets, &verify, &conflicts, &s);
                        let mut out = format!("{err:?}");
                        if matches!(err, CardErr::Fine) {
                            out.push(' ');
                            out.push_str(&[trimmed(deliverable.as_deref().unwrap())].into_iter()
                                .chain(done.iter().map(|v| trimmed(v))).chain(normalized)
                                .chain(conflicts.iter().map(|v| trimmed(v))).collect::<Vec<_>>().join(" "));
                        }
                        out
                    }
                    x => panic!("unknown case {x}"),
                };
                assert!(w.0.next().is_none(), "extra tokens");
                out
            }

            pub fn perf() {
                const M: usize = 1_000_000;
                let l = Limits { time_minutes: 2, delegations: 8, commands: 8, reviews: 8, checks: 8 };
                let u = Unit { time_minutes: 2, delegations: 8, commands: 8, reviews: 8, checks: 8, default_unlimited: false };
                let b = Budget { state: BState::Open, unlimited: false, limits: l, halt_reason: None, ended_quiet: false,
                    used: Used { active_ms: 0, delegations: 0, commands: 0, reviews: 0, checks: 0, tools: 0, failures: 0, retries: 0 } };
                let runs: Vec<_> = (1..=64).map(|n| adapter::runs((0..n).map(|i|
                    Run { key: format!("run-{i}"), waiting: i + 1 != n }).collect::<Vec<_>>())).collect();
                let deliverable = Some(" deliverable ".to_owned());
                let done = vec![" done ".to_owned(); 5];
                let verify = adapter::verify((0..5).map(|_| Verify { label: " verify ".into(), status: Some("done".into()) }).collect::<Vec<_>>());
                let targets = adapter::targets(Targets { present: true, confirmed: 1, candidate: 1, unknown: 1, note: Some("note".into()) });
                let conflicts = Vec::new();
                let card_state = Some("working".into());
                let run = |name, cell: &mut dyn FnMut(usize)| {
                    let start = Instant::now();
                    for i in 0..M { cell(i); }
                    println!("{name} {:.2} ns/call", start.elapsed().as_nanos() as f64 / M as f64);
                };
                run("charge", &mut |i| {
                    let c = black_box(Charge { delegations: (i % 8 + 2) as i64, commands: 1, reviews: 0, checks: 0, retries: 1 });
                    black_box(charge_verdict(black_box(b), c));
                    black_box(charged(black_box(b), c));
                });
                run("clock", &mut |i| { black_box(clock_step(BState::Open, black_box(&runs[i % 64]), None)); });
                run("raise", &mut |i| { black_box(raised(BState::Open, false, black_box(l), black_box(u),
                    [Size::One, Size::Two, Size::Four, Size::Eight, Size::Unlimited][i % 5])); });
                run("card", &mut |_| { black_box(check_card(true, black_box(&deliverable), &done, &targets, &verify, &conflicts, &card_state)); });
                run("settle/arm", &mut |i| {
                    let elapsed = black_box(settle_added(black_box(i as i64), Some(12)));
                    black_box(arm_step(false, 2, elapsed));
                });
            }
        }
    };
}
lane!(hand_lane, hand, identity);
lane!(port_lane, port, abi);

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("hand") => return hand_lane::perf(),
        Some("port") => return port_lane::perf(),
        None => {}
        Some(x) => panic!("unknown lane {x}"),
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_lane::eval(&line), port_lane::eval(&line));
    }
}

