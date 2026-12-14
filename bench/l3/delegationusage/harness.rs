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
    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        match self.token() {
            "-" => None,
            v => Some(v.parse().ok().unwrap()),
        }
    }
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.n()).map(|_| f(self)).collect()
    }
    fn f(&mut self) -> f64 {
        self.token().parse().unwrap()
    }
    fn usage(&mut self) -> Option<Usage> {
        self.b().then(|| Usage {
            input: self.f(),
            cached: self.number(),
            output: self.f(),
            written: self.number(),
        })
    }
    fn account(&mut self) -> Option<Account> {
        match (self.opt(), self.opt()) {
            (Some(id), Some(name)) => Some(Account { id, name }),
            (None, None) => None,
            _ => panic!(),
        }
    }
    fn execution(&mut self) -> Execution {
        Execution {
            engine: self.opt(),
            account: self.account(),
            usage: self.usage(),
            usd: self.number(),
        }
    }
    fn item(&mut self) -> Delegation {
        Delegation {
            mode: self.s(),
            status: self.s(),
            role: self.opt(),
            current: self.execution(),
            prior: self.list(Self::execution),
            attempts: self.list(|r| Attempt {
                status: r.s(),
                started: r.b(),
                default_account: r.b(),
                models: r.list(Self::s),
                prior: r.list(Self::execution),
                current: r.execution(),
            }),
        }
    }
    fn session(&mut self) -> Session {
        Session {
            turns: self.list(|r| Turn {
                engine: r.opt(),
                copied: r.b(),
                imported: r.b(),
                dispatch: r.opt(),
                interruption: r.opt(),
                status: r.s(),
                usage: r.usage(),
                usd: r.number(),
            }),
            saved: self.list(|r| Row {
                key: r.s(),
                tally: Tally {
                    runs: r.f(),
                    known: r.f(),
                    input: r.f(),
                    cached: r.f(),
                    output: r.f(),
                    written: r.number(),
                    usd: r.number(),
                    priced: r.number(),
                },
            }),
            items: self.list(Self::item),
            compactions: self.list(|r| Compaction {
                kind: r.opt(),
                status: r.s(),
                reused: r.opt(),
                new_work: r.b(),
                usage: r.usage(),
                usd: r.number(),
            }),
        }
    }
}

#[cfg(hand)]
struct Event {
    execution: Execution,
    role: Option<String>,
}
fn num(out: &mut String, n: f64) {
    write!(out, " {:016x}", n.to_bits()).unwrap()
}
fn optional(out: &mut String, n: Option<f64>) {
    match n {
        Some(n) => num(out, n),
        None => out.push_str(" -"),
    }
}
fn string(out: &mut String, x: &str) {
    out.push_str(" s");
    for b in x.bytes() {
        write!(out, "{b:02x}").unwrap()
    }
}
fn account(out: &mut String, a: &Option<Account>) {
    if let Some(a) = a {
        string(out, &a.id);
        string(out, &a.name)
    } else {
        out.push_str(" - -")
    }
}
fn tally(out: &mut String, t: &Tally) {
    for n in [t.runs, t.known, t.input, t.cached, t.output] {
        num(out, n)
    }
    for n in [t.written, t.usd, t.priced] {
        optional(out, n)
    }
}
fn rows(out: &mut String, rs: &[Row]) {
    write!(out, " {}", rs.len()).unwrap();
    for r in rs {
        string(out, &r.key);
        tally(out, &r.tally)
    }
}

fn compare(s: &Session, events: &Vec<Event>) {
    #[cfg(hand)]
    let u = usage_of(s);
    #[cfg(not(hand))]
    assert!(trace_matches(s, events), "execution trace mismatch");
    #[cfg(not(hand))]
    let u = observe_groups(s, events);
    let mut out = String::new();
    rows(&mut out, &u.direct);
    rows(&mut out, &u.groups.engines);
    rows(&mut out, &u.groups.roles);
    write!(out, " {}", u.groups.accounts.len()).unwrap();
    for r in &u.groups.accounts {
        string(&mut out, &r.engine);
        account(&mut out, &r.account);
        tally(&mut out, &r.tally)
    }
    if u.summaries.runs > 0. {
        out.push_str(" 1");
        tally(&mut out, &u.summaries)
    } else {
        out.push_str(" 0")
    }
    num(&mut out, u.compactions);
    rows(&mut out, &observe_merged(s));
    for t in &s.turns {
        rows(&mut out, &observe_turn(t))
    }
    for d in &s.items {
        if let Some(t) = delegation_usage_total(d) {
            out.push_str(" 1");
            tally(&mut out, &t)
        } else {
            out.push_str(" 0")
        }
        if let Some(t) = delegation_row_usage(d) {
            out.push_str(" 1");
            for n in [t.runs, t.known, t.input] {
                num(&mut out, n)
            }
            optional(&mut out, t.cached);
            num(&mut out, t.output);
            optional(&mut out, t.written);
        } else {
            out.push_str(" 0")
        }
        for a in &d.attempts {
            account(&mut out, &observe_account(d, a))
        }
    }
    println!("{}", out.trim_start());
}
fn smoke(s: &Session) {
    let d = &s.items[1];
    let start = Instant::now();
    for _ in 0..20000 {
        black_box(direct_usage_of(black_box(s)));
    }
    let direct = start.elapsed();
    let start = Instant::now();
    for _ in 0..50000 {
        black_box(delegation_usage_total(black_box(d)));
    }
    let total = start.elapsed();
    let start = Instant::now();
    for _ in 0..50000 {
        black_box(delegation_row_usage(black_box(d)));
    }
    println!(
        "{} {} {}",
        direct.as_nanos(),
        total.as_nanos(),
        start.elapsed().as_nanos()
    );
}
fn main() {
    let timing = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut r = Reader(line.split_whitespace());
        let s = r.session();
        if timing {
            smoke(&s);
            return;
        }
        let events = r.list(|r| Event {
            execution: r.execution(),
            role: r.opt(),
        });
        assert!(r.0.next().is_none());
        compare(&s, &events)
    }
}
