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
struct Reader<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn n(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn b(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            _ => panic!(),
        }
    }
    fn opt(&mut self) -> Option<String> {
        let s = self.token();
        if s == "-" {
            return None;
        }
        let hex = s.strip_prefix('s').unwrap();
        Some(
            String::from_utf8(
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                    .collect(),
            )
            .unwrap(),
        )
    }
    fn s(&mut self) -> String {
        self.opt().unwrap()
    }
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.n()).map(|_| f(self)).collect()
    }
    fn strings(&mut self) -> Vec<String> {
        self.list(Self::s)
    }
    fn ask(&mut self) -> Ask {
        Ask {
            next: self.s(),
            metadata: self.s(),
        }
    }
    fn item(&mut self) -> Delegation {
        Delegation {
            id: self.s(),
            mode: self.s(),
            status: self.s(),
            task: self.s(),
            origin: self.opt(),
            process: self.opt(),
            released: self.opt(),
            delivered: self.opt(),
            corrected: self.opt(),
            correction_delivery: self.opt(),
            canceled: self.b(),
            restart: self.b(),
            interruption: self.opt(),
            result: self.opt(),
            has_result: self.b(),
            archived_result: self.b(),
            write: self.b().then(|| Write {
                outcome: self.b(),
                unknown: self.list(Self::b),
            }),
        }
    }
    fn session(&mut self) -> Session {
        Session {
            items: self.list(Self::item),
            queue: self.list(|r| Queued {
                state: r.s(),
                stuck: r.opt(),
                delivery: r.strings(),
                has_delivery: r.b(),
                text: r.s(),
                attachments: r.n(),
                metadata: r.s(),
            }),
            turns: self.list(|r| Turn {
                id: r.s(),
                status: r.s(),
                steers: r.list(|r| Steer {
                    status: r.s(),
                    delivery: r.strings(),
                }),
                ask: r.b().then(|| r.ask()),
            }),
        }
    }
}

#[cfg(hand)]
fn observe_settle(s: &Session, noticed: &[String], turn_id: &str) -> Session {
    let mut target = s.clone();
    settle_restart_notices(&mut target, noticed, turn_id);
    target
}
#[cfg(hand)]
fn observe_save(s: &Session, turn_id: &str, a: &Ask, fail: bool) -> Option<String> {
    struct TestStore(bool);
    impl Store for TestStore {
        fn save(&mut self, _: &Session) -> Option<String> {
            self.0.then(|| "disk".to_owned())
        }
    }
    save_restart_ask(&mut TestStore(fail), s, turn_id, a)
}

#[derive(Default)]
struct Output(String);
impl Output {
    fn n(&mut self, v: usize) {
        write!(self.0, " {v}").unwrap();
    }
    fn b(&mut self, v: bool) {
        self.n(v as usize);
    }
    fn s(&mut self, v: &str) {
        self.0.push_str(" s");
        for b in v.bytes() {
            write!(self.0, "{b:02x}").unwrap();
        }
    }
    fn opt(&mut self, v: &Option<String>) {
        if let Some(x) = v {
            self.s(x)
        } else {
            self.0.push_str(" -")
        }
    }
    fn ask(&mut self, v: &Option<Ask>) {
        self.b(v.is_some());
        if let Some(a) = v {
            self.s(&a.next);
            self.s(&a.metadata);
        }
    }
    fn strings(&mut self, v: &[String]) {
        self.n(v.len());
        for x in v {
            self.s(x);
        }
    }
    fn session(&mut self, s: &Session) {
        self.n(s.items.len());
        for d in &s.items {
            for x in [&d.id, &d.mode, &d.status, &d.task] {
                self.s(x);
            }
            for x in [
                &d.origin,
                &d.process,
                &d.released,
                &d.delivered,
                &d.corrected,
                &d.correction_delivery,
            ] {
                self.opt(x);
            }
            self.b(d.canceled);
            self.b(d.restart);
            self.opt(&d.interruption);
            self.opt(&d.result);
            self.b(d.has_result);
            self.b(d.archived_result);
            self.b(d.write.is_some());
            if let Some(w) = &d.write {
                self.b(w.outcome);
                self.n(w.unknown.len());
                for x in &w.unknown {
                    self.b(*x);
                }
            }
        }
        self.n(s.queue.len());
        for q in &s.queue {
            self.s(&q.state);
            self.opt(&q.stuck);
            self.strings(&q.delivery);
            self.b(q.has_delivery);
            self.s(&q.text);
            self.n(q.attachments);
            self.s(&q.metadata);
        }
        self.n(s.turns.len());
        for t in &s.turns {
            self.s(&t.id);
            self.s(&t.status);
            self.n(t.steers.len());
            for st in &t.steers {
                self.s(&st.status);
                self.strings(&st.delivery);
            }
            self.ask(&t.ask);
        }
    }
}
fn elapsed<T>(mut f: impl FnMut() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..3000 {
        black_box(f());
    }
    start.elapsed().as_nanos()
}
fn main() {
    assert!(!write_settled(None));
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut r = Reader(line.split_whitespace());
        let s = r.session();
        let a = r.ask();
        let known = r.strings();
        let noticed = r.strings();
        let l = Language {
            korean: r.b(),
            keys: r.strings(),
            escaped: r.strings(),
        };
        assert!(r.0.next().is_none());
        let b = restart_blockers(&s);
        if smoke {
            println!(
                "{} {} {}",
                elapsed(|| write_settled(black_box(Some(&s.items[0])))),
                elapsed(|| restart_blockers(black_box(&s))),
                elapsed(|| prepare_save(black_box(&s), "target", &a))
            );
            return;
        }
        let mut out = Output::default();
        out.n(s.items.len());
        for d in &s.items {
            out.b(write_settled(Some(d)));
        }
        for group in [&b.running, &b.waiting, &b.notices, &b.parked] {
            out.n(group.len());
            for i in group {
                out.n(*i);
            }
        }
        out.s(restart_notice_lines(&s, &b, &l).as_str());
        let fresh = ask_with_fresh_notices(&s, &b, &l, &a, &known);
        out.ask(&fresh);
        let new_ask = fresh.as_ref().unwrap_or(&a);
        for fail in [false, true] {
            out.opt(&observe_save(&s, "target", new_ask, fail));
        }
        out.session(&prepare_save(&s, "target", new_ask));
        out.session(&observe_settle(&s, &noticed, "target"));
        println!("{}", &out.0[1..]);
    }
}
