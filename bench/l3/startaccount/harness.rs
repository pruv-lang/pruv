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
#[cfg(not(hand))]
use sol::{
    pruv_m_t_2_6_picker_3_Eng as Eng, pruv_m_t_2_6_picker_5_State as State, pruv_m_t_2_6_picker_6_Reason as Reason,
};
use std::{
    fmt::Write,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};
const ENGINES: [Eng; 10] = [
    Eng::Codex,
    Eng::Claude,
    Eng::Grok,
    Eng::Agy,
    Eng::Opencode,
    Eng::Kiro,
    Eng::Qwen,
    Eng::Gemini,
    Eng::Copilot,
    Eng::Cursor,
];
const STATES: [State; 7] = [
    State::Ready,
    State::Checking,
    State::UsageLimit,
    State::Other,
    State::Missing,
    State::LoginRequired,
    State::Unsupported,
];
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
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Option<Vec<T>> {
        let t = self.token();
        if t == "-" {
            return None;
        }
        Some((0..t.parse::<usize>().unwrap()).map(|_| f(self)).collect())
    }
    fn ident(&mut self) -> Option<Identity> {
        self.b().then(|| Identity {
            id: self.opt(),
            name: self.opt(),
        })
    }
    fn choice(&mut self) -> Choice {
        Choice {
            engine: ENGINES[self.n()],
            to_engine: match self.token() {
                "-" => None,
                v => Some(ENGINES[v.parse::<usize>().unwrap()]),
            },
            to_model: self.opt(),
            origin: self.ident(),
            target: self.ident(),
            reason: [Reason::NoModel, Reason::Limit, Reason::ModelLimit][self.n()],
            credit: self.b(),
            scope: self.opt(),
            blocked: self.b(),
            reset: self.opt(),
            chat: self.b(),
        }
    }
    fn listing(&mut self) -> Listing {
        let (id, label, resolved, label_key, named) = (self.s(), self.s(), self.opt(), self.s(), self.opt());
        let efforts = self.list(|r| Effort {
            value: r.s(),
            description: r.s(),
        });
        let speeds = self.list(|r| Speed {
            id: r.s(),
            label: r.s(),
        });
        Listing {
            id,
            label,
            resolved,
            label_key,
            named,
            #[cfg(hand)]
            efforts,
            #[cfg(hand)]
            speeds,
            #[cfg(not(hand))]
            has_efforts: efforts.is_some(),
            #[cfg(not(hand))]
            efforts: efforts.unwrap_or_default(),
            #[cfg(not(hand))]
            has_speeds: speeds.is_some(),
            #[cfg(not(hand))]
            speeds: speeds.unwrap_or_default(),
        }
    }
    fn account(&mut self) -> Account {
        let (id, name, present, blocked, removed, state) =
            (self.opt(), self.opt(), self.b(), self.s(), self.b(), STATES[self.n()]);
        let auth = match self.opt().as_deref() {
            None => Auth::Absent,
            Some("api-key") => Auth::ApiKey,
            Some("bedrock") => Auth::Bedrock,
            Some("other") => Auth::Other,
            Some("chatgpt") => Auth::Chatgpt,
            Some("grok") => Auth::Grok,
            Some("claude") => Auth::Claude,
            Some("none") => Auth::NoneKind,
            _ => panic!(),
        };
        let (metered, credit_use, has_credits, unlimited) = (self.b(), self.b(), self.b(), self.b());
        let (checked, attempted, checking, resets) = (self.s(), self.s(), self.b(), self.s());
        let windows = self
            .list(|r| Window {
                id: r.s(),
                used: r.token().parse().unwrap(),
                minutes: match r.token() {
                    "-" => None,
                    v => Some(v.parse().unwrap()),
                },
                resets: r.s(),
                checked: r.s(),
                scope: r.opt(),
            })
            .unwrap();
        let models = self.list(Self::listing);
        Account {
            id,
            name,
            present,
            blocked,
            removed,
            state,
            auth,
            metered,
            credit_use,
            has_credits,
            unlimited,
            checked,
            attempted,
            checking,
            resets,
            windows,
            #[cfg(hand)]
            models,
            #[cfg(not(hand))]
            has_models: models.is_some(),
            #[cfg(not(hand))]
            models: models.unwrap_or_default(),
        }
    }
    fn case(&mut self) -> Case {
        let q = Request {
            engine: Some(ENGINES[self.n()]),
            model: self.opt(),
            effort: self.opt(),
            speed: self.opt(),
            preferred: self.opt(),
            now: self.token().parse().unwrap(),
            credits: self.b(),
            check_single: self.b(),
            test: [TestLimits::Off, TestLimits::Full, TestLimits::WithCredits][self.n()],
        };
        let accounts = self.list(Self::account).unwrap();
        let (execution, recovery, run_as, legacy) = (self.b(), self.b(), self.b(), self.b());
        let r = Receipt {
            stored: self.opt(),
            current: self.opt(),
            previous: self.b().then(|| self.choice()),
        };
        let next = self.choice();
        let (target, removed, english) = (self.b(), self.b(), self.b());
        assert!(self.0.next().is_none());
        Case {
            q,
            accounts,
            execution,
            recovery,
            run_as,
            legacy,
            r,
            next,
            target,
            removed,
            english,
        }
    }
}
struct Case {
    q: Request,
    accounts: Vec<Account>,
    execution: bool,
    recovery: bool,
    run_as: bool,
    legacy: bool,
    r: Receipt,
    next: Choice,
    target: bool,
    removed: bool,
    english: bool,
}
#[derive(Default)]
struct Output(String);
impl Output {
    fn n(&mut self, n: usize) {
        write!(self.0, "{} ", n).unwrap()
    }
    fn b(&mut self, b: bool) {
        self.n(b as usize)
    }
    fn s(&mut self, s: &str) {
        self.0.push('s');
        for b in s.bytes() {
            write!(self.0, "{b:02x}").unwrap()
        }
        self.0.push(' ')
    }
    fn opt(&mut self, s: &Option<String>) {
        if let Some(t) = s {
            self.s(t)
        } else {
            self.0.push_str("- ")
        }
    }
    fn ident(&mut self, a: Option<&Identity>) {
        self.b(a.is_some());
        if let Some(a) = a {
            self.opt(&a.id);
            self.opt(&a.name)
        }
    }
    fn choice(&mut self, c: &Choice) {
        self.n(c.engine as usize);
        if let Some(e) = c.to_engine {
            self.n(e as usize)
        } else {
            self.0.push_str("- ")
        }
        self.opt(&c.to_model);
        self.ident(c.origin.as_ref());
        self.ident(c.target.as_ref());
        self.n(c.reason as usize);
        self.b(c.credit);
        self.opt(&c.scope);
        self.b(c.blocked);
        self.opt(&c.reset);
        self.b(c.chat)
    }
    fn start(&mut self, s: Start) {
        self.opt(&s.account);
        self.b(s.choice.is_some());
        if let Some(c) = s.choice {
            self.choice(&c)
        }
        self.b(s.unavailable);
        self.b(s.refresh)
    }
}
fn judge(c: Case) {
    let Case {
        mut q,
        accounts: a,
        execution,
        recovery,
        run_as,
        legacy,
        r,
        next,
        target,
        removed,
        english,
    } = c;
    let mut o = Output::default();
    let batch = start_candidates(&q, &a, Mode::Normal);
    o.b(batch.refresh);
    o.n(batch.cands.len());
    for v in batch.cands {
        o.opt(&v.account);
        o.n(v.state as usize);
        o.b(v.credit_use);
        o.b(v.metered);
        o.b(v.preferred);
        o.b(v.unusable);
        o.b(v.credits);
        o.n(v.windows.len())
    }
    o.ident(Some(&choice_account(&a, &q.preferred)));
    o.start(pick_for_start(&q, &a, false));
    o.start(pick_for_start(&q, &a, true));
    o.start(pick_send_account(&q, &a, false));
    let engine = q.engine;
    if legacy {
        q.engine = None
    }
    o.start(pick_send_start(&q, &a, execution, recovery, run_as));
    q.engine = engine;
    let p = pick_recovery_account(&q, &a);
    o.b(p.found);
    o.opt(&p.account);
    o.b(p.switched.is_some());
    if let Some(sw) = p.switched {
        o.opt(&sw.from);
        o.n(sw.reason as usize);
        o.opt(&sw.scope);
        o.b(sw.credit)
    }
    o.b(p.credit);
    o.b(p.blocked);
    o.opt(&p.reset);
    o.b(p.by.is_some());
    if let Some(by) = p.by {
        o.n(by.reason as usize);
        o.opt(&by.scope)
    }
    o.b(receipt_account_kept(&r));
    o.opt(&receipt_hash_session(&r));
    o.choice(&chained_choice(&r, &next));
    let block = engine_login_block(engine.unwrap(), target, removed, english);
    o.b(assert_engine_login_available(&block));
    o.b(block.error.is_some());
    if let Some(e) = block.error {
        o.s(&e.text);
        o.s(&e.key);
        o.s(&e.engine);
        o.s(&e.local)
    }
    println!("{}", o.0.trim_end());
}
fn main() {
    let rows = io::stdin()
        .lock()
        .lines()
        .map(|line| Reader(line.unwrap().split_whitespace()).case());
    if std::env::args().nth(1).as_deref() != Some("smoke") {
        rows.for_each(judge);
        return;
    }
    let data: Vec<_> = rows.take(160).collect();
    for lane in 0..2 {
        let t = Instant::now();
        for _ in 0..1000 {
            for c in &data {
                let c = black_box(c);
                if lane == 0 {
                    black_box(receipt_account_kept(&c.r));
                    black_box(receipt_hash_session(&c.r));
                    black_box(chained_choice(&c.r, &c.next));
                } else {
                    let block = engine_login_block(c.q.engine.unwrap(), c.target, c.removed, c.english);
                    black_box(assert_engine_login_available(&block));
                    black_box(block);
                }
            }
        }
        println!("{}", t.elapsed().as_nanos());
    }
}
