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
    fmt::Write,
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
    fn strings(&mut self) -> Vec<String> {
        (0..self.n()).map(|_| self.s()).collect()
    }
    fn case(&mut self) -> Case {
        let en = self.b();
        let account = self.opt();
        let temporary = self.b();
        let run_as = self.b();
        let end = self.s();
        let turns = (0..self.n())
            .map(|_| Item {
                id: self.s(),
                delivery: self.b().then(|| Body {
                    ids: self.strings(),
                    children: self.strings(),
                    text: self.opt(),
                }),
            })
            .collect();
        let turn = self.b().then(|| Turn {
            id: self.s(),
            status: self.s(),
            failure: self.opt(),
            persistence: self.opt(),
            copied: self.b(),
            imported: self.b(),
            execution: self.b().then(|| Execution {
                engine: self.s(),
                model: self.s(),
                account: self.opt(),
                effort: self.opt(),
            }),
        });
        let deps = Deps {
            idle: self.b(),
            pickable: self.b(),
            ready: self.b(),
            credit: self.b(),
            now: self.token().parse().unwrap(),
            origin: self.s(),
            slot: self.opt(),
            info: self.b().then(|| Info {
                state: self.s(),
                reset: self.s(),
                credits: self.b(),
                unlimited: self.b(),
                windows: (0..self.n())
                    .map(|_| Window {
                        id: self.s(),
                        checked: self.s(),
                        minutes: match self.token() {
                            "-" => None,
                            m => Some(m.parse().unwrap()),
                        },
                        used: self.token().parse().unwrap(),
                        scope: self.opt(),
                        resets: self.s(),
                    })
                    .collect(),
                models: (0..self.n())
                    .map(|_| Model {
                        id: self.s(),
                        resolved: self.opt(),
                        efforts: self.strings(),
                    })
                    .collect(),
            }),
        };
        assert!(self.0.next().is_none());
        Case {
            en,
            account,
            end,
            session: Session {
                temporary,
                run_as,
                turns,
            },
            turn,
            deps,
        }
    }
}
struct Case {
    en: bool,
    account: Option<String>,
    end: String,
    session: Session,
    turn: Option<Turn>,
    deps: Deps,
}

fn string(out: &mut String, v: &str) {
    out.push_str(" s");
    for byte in v.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
}
fn opt(out: &mut String, v: &Option<String>) {
    if let Some(s) = v {
        string(out, s)
    } else {
        out.push_str(" -")
    }
}
fn body(out: &mut String, d: Option<&Delivery>) {
    let Some(v) = d else {
        out.push_str(" 0");
        return;
    };
    out.push_str(" 1");
    for list in [&v.ids, &v.children] {
        write!(out, " {}", list.len()).unwrap();
        for s in list {
            string(out, s);
        }
    }
    string(out, &v.text);
    write!(out, " {}", v.chars).unwrap();
}
fn judge(c: Case) {
    let r = read_limits_capped(&c.account);
    let reset = recovery_reset_at(&c.deps.info, c.deps.now);
    let mut out = format!(
        "{} {} {}",
        r.account as u8,
        r.timeout_ms,
        reset.map_or_else(|| "-".into(), |n| n.to_string())
    );
    match chain_delivery(&c.session.turns, &c.end, &c.deps.origin) {
        Carry::Empty => body(&mut out, None),
        Carry::Ready(d) => body(&mut out, Some(&d)),
        Carry::Missing => out.push_str(" wireWork.recovery.deliveryTextMissing"),
        Carry::TooLarge => out.push_str(" wireWork.recovery.deliveryTooLarge"),
    }
    let result = plan_account_continue(&c.session, &c.turn, &c.account, &c.deps, c.en);
    #[cfg(not(hand))]
    let result = match result {
        Decision::Allowed(p) => Ok(p),
        Decision::Refused(e) => Err(e),
    };
    match result {
        Ok(p) => {
            out.push_str(" 1");
            for s in [&p.turn, &p.engine, &p.model] {
                string(&mut out, s);
            }
            for s in [&p.account, &p.slot, &p.effort] {
                opt(&mut out, s);
            }
            body(&mut out, p.redeliver.as_ref());
        }
        Err(e) => {
            out.push_str(" 0");
            string(&mut out, &e.key);
            opt(&mut out, &e.arg);
            string(&mut out, &e.message);
            string(&mut out, &e.local);
        }
    }
    println!("{out}");
}
fn measure<T>(cases: &[Case], f: impl Fn(&Case) -> T) -> u128 {
    let start = Instant::now();
    for i in 0..20000 {
        black_box(f(black_box(&cases[i % cases.len()])));
    }
    start.elapsed().as_nanos()
}
fn main() {
    let rows = io::stdin()
        .lock()
        .lines()
        .map(|line| Reader(line.as_ref().unwrap().split_whitespace()).case());
    if std::env::args().nth(1).as_deref() == Some("smoke") {
        let cases: Vec<_> = rows.collect();
        println!(
            "{} {} {}",
            measure(&cases, |c| read_limits_capped(&c.account)),
            measure(&cases, |c| recovery_reset_at(&c.deps.info, c.deps.now)),
            measure(&cases, |c| chain_delivery(
                &c.session.turns,
                &c.end,
                &c.deps.origin
            ))
        );
    } else {
        rows.for_each(judge);
    }
}
