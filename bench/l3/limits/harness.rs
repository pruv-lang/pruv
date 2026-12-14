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
    fn i(&mut self) -> i64 {
        self.token().parse().unwrap()
    }
    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        match self.token() {
            "-" => None,
            v => Some(v.parse().ok().unwrap()),
        }
    }
    fn flag(&mut self) -> Option<bool> {
        match self.token() {
            "-" => None,
            "0" => Some(false),
            "1" => Some(true),
            _ => panic!(),
        }
    }
    fn windows(&mut self) -> Vec<Window> {
        (0..self.n())
            .map(|_| Window {
                id: self.s(),
                scope: self.opt(),
                minutes: self.number(),
                label: self.opt(),
                label_key: self.opt(),
                label_args: self.opt(),
                used: f64::from_bits(u64::from_str_radix(self.token(), 16).unwrap()),
                resets: self.opt(),
                reset_text: self.opt(),
                checked: self.s(),
            })
            .collect()
    }
    fn credits(&mut self) -> Option<Credits> {
        self.b().then(|| Credits {
            has: self.b(),
            unlimited: self.b(),
            balance: self.opt(),
        })
    }
    fn reset(&mut self) -> Option<ResetCredits> {
        self.b().then(|| ResetCredits {
            available: self.i(),
            earliest: self.opt(),
        })
    }
    fn limits(&mut self) -> Option<Limits> {
        self.b().then(|| Limits {
            windows: self.windows(),
            credits: self.credits(),
            reset_credits: self.reset(),
            checked: self.opt(),
            attempted: self.opt(),
            checking: self.flag(),
            error: self.opt(),
            error_key: self.opt(),
            error_args: self.opt(),
        })
    }
    fn entry(&mut self) -> Entry {
        Entry {
            name: String::new(),
            used: self.number(),
            minutes: self.number(),
            resets: self.number(),
        }
    }
    fn case(&mut self) -> Case {
        let kind = self.token();
        let now = self.i();
        let row = match kind {
            "T" => Case::Text(
                now,
                self.s(),
                (0..self.n())
                    .map(|_| Transition {
                        zone: self.s(),
                        since: self.i(),
                        minutes: self.i(),
                    })
                    .collect(),
            ),
            "E" => Case::Events(
                now,
                (0..self.n())
                    .map(|_| Entry {
                        name: self.s(),
                        used: self.number(),
                        minutes: None,
                        resets: self.number(),
                    })
                    .collect(),
                Snapshot {
                    primary: self.entry(),
                    secondary: self.entry(),
                    has: self.flag(),
                    unlimited: self.flag(),
                    balance: self.opt(),
                    count: self.number(),
                    items: (0..self.n())
                        .map(|_| Item {
                            status: self.opt(),
                            kind: self.opt(),
                            expires: self.number(),
                        })
                        .collect(),
                },
                Billing {
                    used: self.number(),
                    period: self.opt(),
                    end: self.opt(),
                },
            ),
            "L" => Case::Logic(
                now,
                self.s(),
                Info {
                    state: self.s(),
                    reset: self.opt(),
                    limits: self.limits(),
                },
                self.limits(),
                self.windows(),
                self.credits(),
                self.reset(),
            ),
            _ => panic!(),
        };
        assert!(self.0.next().is_none());
        row
    }
}
enum Case {
    Text(i64, String, Vec<Transition>),
    Events(i64, Vec<Entry>, Snapshot, Billing),
    Logic(
        i64,
        String,
        Info,
        Option<Limits>,
        Vec<Window>,
        Option<Credits>,
        Option<ResetCredits>,
    ),
}
fn push(out: &mut String, v: impl std::fmt::Display) {
    write!(out, " {v}").unwrap()
}
fn string(out: &mut String, s: &str) {
    out.push_str(" s");
    for c in s.bytes() {
        write!(out, "{c:02x}").unwrap()
    }
}
fn opt(out: &mut String, s: &Option<String>) {
    if let Some(v) = s {
        string(out, v)
    } else {
        push(out, "-")
    }
}
fn bits(out: &mut String, v: f64) {
    write!(out, " {:016x}", v.to_bits()).unwrap()
}
fn windows(out: &mut String, ws: &[Window]) {
    push(out, ws.len());
    for w in ws {
        string(out, &w.id);
        opt(out, &w.scope);
        if let Some(n) = w.minutes {
            push(out, n)
        } else {
            push(out, "-")
        }
        opt(out, &w.label);
        opt(out, &w.label_key);
        opt(out, &w.label_args);
        bits(out, w.used);
        opt(out, &w.resets);
        opt(out, &w.reset_text);
        string(out, &w.checked);
    }
}
fn credits(out: &mut String, c: &Option<Credits>) {
    push(out, c.is_some() as u8);
    if let Some(c) = c {
        push(out, c.has as u8);
        push(out, c.unlimited as u8);
        opt(out, &c.balance)
    }
}
fn reset(out: &mut String, r: &Option<ResetCredits>) {
    push(out, r.is_some() as u8);
    if let Some(r) = r {
        push(out, r.available);
        opt(out, &r.earliest)
    }
}
fn limits(out: &mut String, l: Option<&Limits>) {
    push(out, l.is_some() as u8);
    if let Some(l) = l {
        windows(out, &l.windows);
        credits(out, &l.credits);
        reset(out, &l.reset_credits);
        opt(out, &l.checked);
        opt(out, &l.attempted);
        if let Some(v) = l.checking {
            push(out, v as u8)
        } else {
            push(out, "-")
        }
        opt(out, &l.error);
        opt(out, &l.error_key);
        opt(out, &l.error_args);
    }
}
fn result(out: &mut String, r: Result<Vec<Window>, Failure>) {
    match r {
        Ok(ws) => {
            push(out, "ok");
            windows(out, &ws)
        }
        Err(e) => {
            let f = failure_text(e);
            push(out, f.key);
            string(out, &f.message);
        }
    }
}
fn judge(c: Case) {
    let mut buf = String::new();
    let out = &mut buf;
    match c {
        Case::Text(now, s, z) => {
            out.push('T');
            opt(out, &parse_reset_text(&s, now, &z));
            windows(out, &parse_claude_usage(&s, now, &z));
            windows(out, &grok_limit_text_windows(&s, now));
            result(out, agy_quota_windows(&s, now));
        }
        Case::Events(now, events, s, b) => {
            out.push('E');
            windows(out, &claude_event_windows(&events, now));
            windows(out, &codex_windows(&s, now));
            credits(out, &codex_credits(&s));
            reset(out, &codex_reset_credits(&s));
            result(out, grok_billing_windows(&b, now));
        }
        Case::Logic(now, e, i, p, ws, c, r) => {
            out.push('L');
            let l = &i.limits;
            let prior = l.as_ref().map_or(&[][..], |l| l.windows.as_slice());
            push(out, prior.len());
            for w in prior {
                push(out, is_request_only(w) as u8);
                push(out, evidence_alive(w, now) as u8)
            }
            push(out, has_live_limit_evidence(l, now) as u8);
            if let Some(t) = next_limit_change_at(&i, now) {
                bits(out, t)
            } else {
                push(out, "-")
            }
            for b in [
                is_limited_now(&i, now),
                credits_available(l),
                limit_blocks_picked(&e, &i, false, now),
                limit_blocks_picked(&e, &i, true, now),
                limit_blocks_no_credits(&e, &i, now),
                limit_spends_credits(&e, &i, now),
            ] {
                push(out, b as u8)
            }
            push(
                out,
                match limit_spend_state(&e, &i, now) {
                    Spend::Clear => "clear",
                    Spend::Spends => "spends",
                    Spend::Undecided => "undecided",
                },
            );
            push(out, reset_is_near(&i.reset, now) as u8);
            let partial = merge_limits(l, &ws, false, now);
            let full = merge_limits(l, &ws, true, now);
            let q = queried_limits_info(&i, &ws, &c, &r, now);
            #[cfg(hand)]
            {
                let state = with_limit_evidence(&i, &p, now);
                limits(out, without_request_only_windows(i.limits).as_ref());
                string(out, &state);
            }
            #[cfg(not(hand))]
            {
                let v = observe(i, &p, now);
                limits(out, v.stripped.as_ref());
                string(out, &v.state);
            }
            limits(out, Some(&partial));
            limits(out, Some(&full));
            limits(out, Some(&q.limits));
            string(out, &q.state);
        }
    }
    println!("{out}");
}

fn measure<T>(cases: &[(&Info, i64)], f: impl Fn(&Info, i64) -> T) -> u128 {
    let start = Instant::now();
    for j in 0..20000 {
        let (i, n) = black_box(cases[j % cases.len()]);
        black_box(f(i, n));
    }
    start.elapsed().as_nanos()
}
fn main() {
    let rows = io::stdin()
        .lock()
        .lines()
        .map(|l| Reader(l.as_ref().unwrap().split_whitespace()).case());
    if std::env::args().nth(1).as_deref() == Some("smoke") {
        let cases: Vec<_> = rows
            .filter_map(|c| {
                if let Case::Logic(n, _, i, ..) = c {
                    Some((i, n))
                } else {
                    None
                }
            })
            .collect();
        let refs: Vec<_> = cases.iter().map(|(i, n)| (i, *n)).collect();
        println!(
            "{} {} {}",
            measure(&refs, is_limited_now),
            measure(&refs, next_limit_change_at),
            measure(&refs, |i, n| reset_is_near(&i.reset, n))
        );
    } else {
        rows.for_each(judge)
    }
}
