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

#[cfg(not(hand))]
use sol::{
    pruv_m_t_2_5_ready_10_EngineInfo as EngineInfo,
    pruv_m_t_2_5_ready_13_EngineAccount as EngineAccount,
    pruv_m_t_2_5_ready_16_AccountReadiness as AccountReadiness, pruv_m_t_2_5_ready_4_Auth as Auth,
    pruv_m_t_2_5_ready_4_Call as Call, pruv_m_t_2_5_ready_4_Root as Root,
    pruv_m_t_2_5_ready_5_Block as Block, pruv_m_t_2_5_ready_5_Param as Param,
    pruv_m_t_2_5_ready_6_Cached as Cached, pruv_m_t_2_5_ready_8_Argument as Argument,
    pruv_m_t_2_5_ready_8_Provider as Provider, pruv_m_t_2_5_ready_8_WireText as WireText,
    pruv_m_t_2_5_ready_9_Candidate as Candidate,
};

#[cfg(hand)]
mod adapter {
    use super::sol::*;
    use std::collections::HashMap;

    #[derive(Clone, Copy)]
    pub enum Via {
        Missing,
        Direct,
        Ai,
    }
    pub struct Query {
        pub id: String,
        pub answer: Option<AccountReadiness>,
    }
    pub struct Reply {
        pub block: Option<Block>,
        pub readiness: Option<AccountReadiness>,
        pub policy: Vec<Cached>,
        pub candidates: Vec<Candidate>,
        pub scheduled: Option<AccountReadiness>,
        pub default_credit: bool,
        pub origin: bool,
        pub calls: Vec<Call>,
    }
    pub fn judge(
        id: &str,
        account: &Option<EngineAccount>,
        auth: &Auth,
        server: bool,
        info: &EngineInfo,
        queries: &[Query],
        engine: &str,
        list: &[Candidate],
        login: &str,
        via: Via,
        root: Root,
        session: &str,
        turn: &str,
        from_schedule: bool,
        rounds: i64,
    ) -> Reply {
        let once = || {
            let mut calls = Vec::new();
            let block = account
                .as_ref()
                .and_then(|a| delegation_account_block(a, auth, server, &mut calls));
            let readiness =
                delegation_account_readiness(id, account, auth, server, info, &mut calls);
            let mut cache = HashMap::new();
            let mut policy = Vec::new();
            for q in queries {
                policy.push(Cached {
                    value: policy_accounts(&mut cache, &q.id, &q.answer, &mut calls),
                });
            }
            let mut candidates = Vec::new();
            for c in list {
                candidates.push(c.clone());
            }
            policy_candidates(engine, &mut candidates, login, &mut calls);
            let default_credit = scheduled_default_credit_use();
            let scheduled = scheduled_session_creator(id, &queries[0].answer, &mut calls);
            let sender = match via {
                Via::Missing => None,
                Via::Direct => Some(SentFrom::Direct(root)),
                Via::Ai => Some(SentFrom::Ai(root, session.to_owned(), turn.to_owned())),
            };
            let origin = schedule_origin_of(&sender, from_schedule, &mut calls);
            Reply {
                block,
                readiness,
                policy,
                candidates,
                scheduled,
                default_credit,
                origin,
                calls,
            }
        };
        let mut out = once();
        for _ in 1..rounds {
            out = once();
        }
        out
    }
}
#[cfg(hand)]
use adapter::*;

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    String::from_utf8(
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect(),
    )
    .unwrap()
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn count(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn flag(&mut self) -> Option<bool> {
        match self.token() {
            "-" => None,
            "1" => Some(true),
            "0" => Some(false),
            _ => panic!(),
        }
    }
    fn yes(&mut self) -> bool {
        self.flag().unwrap()
    }
    fn text(&mut self) -> String {
        unhex(self.token())
    }
    fn optional(&mut self) -> Option<String> {
        let t = self.token();
        (t != "-").then(|| unhex(t))
    }
    fn wire(&mut self) -> Option<WireText> {
        self.yes().then(|| WireText {
            key: self.text(),
            args: (0..self.count())
                .map(|_| {
                    let key = self.text();
                    let t = self.token();
                    let value = if t.starts_with('s') {
                        Argument::Text(unhex(t))
                    } else {
                        Argument::Number(t.parse().unwrap())
                    };
                    Param { key, value }
                })
                .collect(),
        })
    }
    fn info(&mut self) -> EngineInfo {
        EngineInfo {
            state: self.text(),
            available: self.yes(),
            detail: self.text(),
            minimum_version: self.text(),
        }
    }
    fn readiness(&mut self) -> Option<AccountReadiness> {
        self.yes().then(|| AccountReadiness {
            engine: self.text(),
            name: self.text(),
            info: self.info(),
            blocked: self.optional(),
            blocked_i18n: self.wire(),
            credit_use: self.flag(),
        })
    }
    fn run(&mut self, rounds: i64) -> (Reply, u128) {
        let id = self.text();
        let account = self.yes().then(|| EngineAccount {
            id: self.text(),
            engine: self.text(),
            name: self.text(),
            provider_invalid: self.yes(),
            provider: self.flag().map(|needs_key| Provider { needs_key }),
            credit_use: self.flag(),
        });
        let auth = Auth {
            blocked: self.yes(),
            message: self.text(),
            error: self.wire(),
            received: self.yes(),
            has_key: self.yes(),
        };
        let server = self.yes();
        let info = self.info();
        let queries: Vec<_> = (0..self.count())
            .map(|_| Query {
                id: self.text(),
                answer: self.readiness(),
            })
            .collect();
        let engine = self.text();
        let list: Vec<_> = (0..self.count())
            .map(|_| Candidate {
                account: self.optional(),
                name: self.optional(),
                info: self.info(),
                credit_use: self.yes(),
                metered: self.yes(),
                preferred: self.yes(),
                unusable: self.flag(),
            })
            .collect();
        let login = self.text();
        let via = match self.token() {
            "-" => Via::Missing,
            "local" | "remote" => Via::Direct,
            "ai" => Via::Ai,
            _ => panic!(),
        };
        let kind = self.token();
        let scheduled = self.flag();
        let root = match kind {
            "-" | "remote" => Root::Remote,
            "local" => Root::Local(scheduled),
            "ai" => Root::Ai,
            _ => panic!(),
        };
        let session = self.text();
        let turn = self.text();
        let from_schedule = self.yes();
        assert!(self.0.next().is_none());
        let start = Instant::now();
        let result = black_box(judge(
            &id,
            &account,
            &auth,
            server,
            &info,
            &queries,
            &engine,
            &list,
            &login,
            via,
            root,
            &session,
            &turn,
            from_schedule,
            rounds,
        ));
        (result, start.elapsed().as_nanos())
    }
}

struct Output(String);
impl Output {
    fn put(&mut self, v: impl std::fmt::Display) {
        write!(self.0, " {v}").unwrap();
    }
    fn text(&mut self, s: &str) {
        self.0.push_str(" s");
        for b in s.bytes() {
            write!(self.0, "{b:02x}").unwrap();
        }
    }
    fn optional(&mut self, s: &Option<String>) {
        match s {
            Some(v) => self.text(v),
            None => self.put("-"),
        }
    }
    fn flag(&mut self, b: Option<bool>) {
        match b {
            Some(v) => self.put(v as u8),
            None => self.put("-"),
        }
    }
    fn wire(&mut self, w: &Option<WireText>) {
        self.put(w.is_some() as u8);
        if let Some(w) = w {
            self.text(&w.key);
            self.put(w.args.len());
            for p in &w.args {
                self.text(&p.key);
                match &p.value {
                    Argument::Text(v) => self.text(v),
                    Argument::Number(n) => self.put(n),
                }
            }
        }
    }
    fn info(&mut self, i: &EngineInfo) {
        self.text(&i.state);
        self.put(i.available as u8);
        self.text(&i.detail);
        self.text(&i.minimum_version);
    }
    fn ready(&mut self, item: &Option<AccountReadiness>) {
        self.put(item.is_some() as u8);
        if let Some(r) = item {
            self.text(&r.engine);
            self.text(&r.name);
            self.info(&r.info);
            self.optional(&r.blocked);
            self.wire(&r.blocked_i18n);
            self.flag(r.credit_use);
        }
    }
    fn reply(&mut self, r: Reply) {
        self.put(r.block.is_some() as u8);
        if let Some(b) = r.block {
            self.text(&b.text);
            self.wire(&b.i18n);
        }
        self.ready(&r.readiness);
        self.put(r.policy.len());
        for q in r.policy {
            self.ready(&q.value);
        }
        self.put(r.candidates.len());
        for c in r.candidates {
            self.optional(&c.account);
            self.optional(&c.name);
            self.info(&c.info);
            self.put(c.credit_use as u8);
            self.put(c.metered as u8);
            self.put(c.preferred as u8);
            self.flag(c.unusable);
        }
        self.ready(&r.scheduled);
        self.put(r.default_credit as u8);
        self.put(r.origin as u8);
        self.put(r.calls.len());
        for c in r.calls {
            let (kind, id) = match c {
                Call::Blocked(k) => ("blocked", k),
                Call::Message(k) => ("message", k),
                Call::Error(k) => ("error", k),
                Call::Received => {
                    self.put("received");
                    continue;
                }
                Call::Key(k) => ("key", k),
                Call::State(k) => ("state", k),
                Call::Lookup(k) => ("lookup", k),
                Call::Login(k) => ("login", k),
                Call::Schedule(s, t) => {
                    self.put("schedule");
                    self.text(&s);
                    self.text(&t);
                    continue;
                }
            };
            self.put(kind);
            self.text(&id);
        }
    }
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (result, ns) = Input(line.split_whitespace()).run(if smoke { 2000 } else { 1 });
        if smoke {
            println!("{ns}");
        } else {
            let mut out = Output(String::new());
            out.reply(result);
            println!("{}", &out.0[1..]);
        }
    }
}
