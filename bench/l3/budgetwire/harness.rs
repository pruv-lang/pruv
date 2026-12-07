#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod port;

use std::{hint::black_box, io::{self, BufRead}, str::SplitWhitespace, time::Instant};

struct Words<'a>(SplitWhitespace<'a>);
impl<'a> Words<'a> {
    fn word(&mut self) -> &'a str { self.0.next().expect("missing token") }
    fn flag(&mut self) -> bool { self.word() == "1" }
    fn number<T: std::str::FromStr>(&mut self) -> T where T::Err: std::fmt::Debug {
        self.word().parse().unwrap()
    }
    fn maybe<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> Option<T> {
        self.flag().then(|| read(self))
    }
    fn rows<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.number::<usize>()).map(|_| read(self)).collect()
    }
    fn string(&mut self) -> String {
        let token = self.word().strip_prefix('x').unwrap();
        String::from_utf8((0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect()).unwrap()
    }
}

mod identity {
    pub fn row<T>(row: T) -> T { row }
    pub fn prep<T>(row: T) -> T { row }
    pub fn slot<T>(row: T) -> T { row }
    pub fn rows<T>(rows: Vec<T>) -> Vec<T> { rows }
}
#[cfg(not(llvm))]
use identity as abi;

#[cfg(llvm)]
mod abi {
    use super::port::{self, pruv_elements as e, pruv_owned::{PruvElement, PruvOwned}};
    fn string(s: &str) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
    fn optional(s: Option<String>) -> e::PruvOption<PruvOwned<u8>> {
        match s { Some(s) => e::PruvOption::Some(string(&s)), None => e::PruvOption::None }
    }
    pub fn row(q: port::QItem) -> e::QItem {
        e::QItem { session: string(&q.session), state: match q.state {
            port::QState::Pending => e::QState::Pending,
            port::QState::Waiting => e::QState::Waiting,
            port::QState::Held => e::QState::Held,
            port::QState::Done => e::QState::Done,
        }, budget_id: optional(q.budget_id) }
    }
    pub fn prep(p: port::Prep) -> e::Prep {
        e::Prep { session: string(&p.session), budget_id: optional(p.budget_id) }
    }
    pub fn slot(s: port::SizeSlot) -> e::SizeSlot {
        e::SizeSlot { set: s.set, size: match s.size {
            port::Size::One => e::Size::One,
            port::Size::Two => e::Size::Two,
            port::Size::Four => e::Size::Four,
            port::Size::Eight => e::Size::Eight,
            port::Size::Unlimited => e::Size::Unlimited,
        } }
    }
    pub fn rows<T: PruvElement>(rows: Vec<T>) -> PruvOwned<T> {
        let mut owned = PruvOwned::with_capacity(rows.len());
        for row in rows { owned.push(row); }
        owned
    }
}

macro_rules! read_enum {
    ($w:ident, $ty:ident, $($variant:ident),+) => {
        match $w.word() {
            $(stringify!($variant) => $ty::$variant,)+
            token => panic!("unexpected {}: {}", stringify!($ty), token),
        }
    };
}

macro_rules! lane {
    ($name:ident, $module:ident, $adapter:ident) => {
        mod $name {
            use super::*;
            use super::$module::*;
            use super::$adapter as adapter;

            fn state(w: &mut Words) -> BState { read_enum!(w, BState, Open, Halted, Closed) }
            fn ended(w: &mut Words) -> Ended { read_enum!(w, Ended, NotEnded, Quiet, UserEnd, UserMessage) }
            fn size(w: &mut Words) -> Size { read_enum!(w, Size, One, Two, Four, Eight, Unlimited) }
            fn slot(w: &mut Words) -> SizeSlot { SizeSlot { set: w.flag(), size: size(w) } }
            fn row(w: &mut Words) -> QItem {
                QItem { session: w.string(), state: read_enum!(w, QState, Pending, Waiting, Held, Done),
                        budget_id: w.maybe(Words::string) }
            }
            fn prep(w: &mut Words) -> Prep {
                Prep { session: w.string(), budget_id: w.maybe(Words::string) }
            }
            fn start(w: &mut Words) -> StartSpec {
                StartSpec { explicit: w.flag(), live: w.maybe(state), same_session: w.flag(),
                    followed: w.flag(), recovery: w.flag(), continuation: w.flag(),
                    has_queue: w.flag(), all_delivery: w.flag() }
            }
            fn quiet(w: &mut Words) -> bool {
                let me = w.string();
                let busy = w.flag();
                let recovery = w.flag();
                let own = adapter::rows(w.rows(|w| adapter::row(row(w))));
                let id = w.maybe(Words::string);
                let others = adapter::rows(w.rows(|w| adapter::row(row(w))));
                let preps = adapter::rows(w.rows(|w| adapter::prep(prep(w))));
                is_quiet(&me, busy, recovery, &own, &id, &others, &preps)
            }
            fn show_size(value: Option<Size>) -> String {
                value.map(|size| format!("{size:?}")).unwrap_or_else(|| "Absent".into())
            }
            pub fn eval(line: &str) -> String {
                let mut w = Words(line.split_whitespace());
                let out = match w.word() {
                    "largest_size" => show_size(largest_size(&adapter::rows(w.rows(|w| adapter::slot(slot(w)))))),
                    "start_size" => show_size(start_size(w.flag(), w.maybe(size),
                        &adapter::rows(w.rows(|w| adapter::slot(slot(w)))))),
                    "is_quiet" => quiet(&mut w).to_string(),
                    "session_halted" => session_halted(w.flag(), w.flag()).to_string(),
                    "turn_halted" => turn_halted(w.flag(), w.flag()).to_string(),
                    "delivery_hold" => format!("{:?}", delivery_hold(w.flag(), w.maybe(state), ended(&mut w), w.flag(), w.flag())),
                    "pick_ref" => format!("{:?}", pick_ref(start(&mut w))),
                    "sender_ref" => sender_ref(w.flag(), w.flag()).to_string(),
                    "segment_ended" => segment_ended(w.flag()).to_string(),
                    "schedule_start" => format!("{:?}", schedule_start(w.flag(), ended(&mut w), state(&mut w), w.flag(), w.flag())),
                    "schedule_fresh_busy" => schedule_fresh_busy(w.maybe(state)).to_string(),
                    "schedule_fresh" => format!("{:?}", schedule_fresh(w.maybe(state))),
                    "maybe_close" => maybe_close(&w.string(), &w.maybe(Words::string)).to_string(),
                    "card_gate" => format!("{:?}", card_gate(w.flag(), w.flag(), w.flag(), w.flag(), w.flag())),
                    "charge_step" => format!("{:?}", charge_step(w.flag(), w.number(), w.flag(), w.flag())),
                    "count_segment" => count_segment(w.flag(), w.number(), w.flag()).to_string(),
                    "charge_budget" => format!("{:?}", charge_budget(w.flag(), w.flag())),
                    "charge_ref" => format!("{:?}", charge_ref(w.flag(), w.flag())),
                    "ref_of_delegation" => ref_of_delegation(w.flag(), w.flag(), w.flag()).to_string(),
                    "carry_item" => format!("{:?}", carry_item(&w.string(), &w.string(), &adapter::row(row(&mut w)))),
                    command => panic!("unknown command {command}"),
                };
                assert!(w.0.next().is_none(), "extra tokens in {line}");
                out
            }

            pub fn perf(cell: &str) {
                match cell {
                    "is_quiet" => {
                        let own = adapter::rows(Vec::new());
                        let preps = adapter::rows(Vec::new());
                        let rows = adapter::rows((0..2000).map(|i| adapter::row(QItem {
                            session: format!("s{i}"), state: QState::Pending, budget_id: Some("other".into()),
                        })).collect());
                        let id = Some("work".into());
                        measure("is_quiet M", 10_000, |_| is_quiet(black_box("me"), false,
                            false, &own, black_box(&id), black_box(&rows), &preps));
                    }
                    "largest_size" => {
                        let slots = adapter::rows((0..64).map(|i| adapter::slot(SizeSlot {
                            set: i % 3 != 0, size: [Size::One, Size::Two, Size::Four, Size::Eight, Size::Unlimited][i % 5],
                        })).collect());
                        measure("largest_size M", 100_000, |_| largest_size(black_box(&slots)));
                    }
                    "pick_ref" => {
                        let starts = ["1 1 Open 0 0 0 0 0 0", "1 0 0 1 0 0 0 0",
                            "0 0 0 0 1 0 1 1", "0 0 0 0 0 0 1 1", "0 0 0 0 0 0 0 0"];
                        let starts = starts.map(|text| start(&mut Words(text.split_whitespace())));
                        measure("pick_ref tiny", 1_000_000, |i| pick_ref(black_box(starts[i % starts.len()])));
                    }
                    "delivery_hold" => {
                        let holds = [(false, None, Ended::NotEnded, false, false),
                            (true, Some(BState::Halted), Ended::UserEnd, false, false),
                            (true, None, Ended::NotEnded, true, true),
                            (true, None, Ended::NotEnded, false, true)];
                        measure("delivery_hold tiny", 1_000_000, |i| {
                            let (has_ref, state, ended, same, followed) = black_box(holds[i % holds.len()]);
                            delivery_hold(has_ref, state, ended, same, followed)
                        });
                    }
                    "charge_step" => {
                        let charges = [(false, 1, true, true), (false, 0, true, true),
                            (true, 1, true, true), (false, 1, false, false)];
                        measure("charge_step tiny", 1_000_000, |i| {
                            let (human, count, over, has_ref) = black_box(charges[i % charges.len()]);
                            charge_step(human, count, over, has_ref)
                        });
                    }
                    _ => panic!("unknown cell {cell}"),
                }
            }
        }
    };
}
lane!(hand_lane, hand, identity);
lane!(port_lane, port, abi);

fn measure<T>(name: &str, calls: usize, mut f: impl FnMut(usize) -> T) {
    let start = Instant::now();
    for i in 0..calls { black_box(f(i)); }
    println!("{name}: {calls} calls, {:.3} ms", start.elapsed().as_secs_f64() * 1000.0);
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("hand") => hand_lane::perf(&args.next().expect("missing perf cell")),
        Some("port") => port_lane::perf(&args.next().expect("missing perf cell")),
        None => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                println!("{}|{}", hand_lane::eval(&line), port_lane::eval(&line));
            }
        }
        Some(other) => panic!("unknown lane {other}"),
    }
}
