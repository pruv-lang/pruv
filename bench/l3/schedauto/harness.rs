#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Host records: what the Lair caller knows of every engine (isEngineOn, models, preferredAccount, the
// pickAvailableStartAccount answer per model, startCandidates without `preferred`). Each lane turns them into its own
// records once, outside the timed runs: hand Rust takes the Rust shape (Option<Switched> / Option<By>, Option<String>
// order accounts, borrowed Input / Target / Options), rs/rust and rs/llvm take the Pruv entry shape (flat Avail fields,
// order accounts as String + has flag, flat input arguments; README gap rows).
pub struct HAvail {
    model: String, found: bool, account: Option<String>, blocked: bool, switched: Option<(Option<String>, usize, Option<String>)>,
    by: Option<(usize, Option<String>)>, reset_at: Option<i64>,
}
pub struct HCand {
    account: Option<String>, unusable: bool, metered: bool, credits: bool, credit_use: bool, reset_offered: bool,
    alone_pref: Vec<bool>, alone_other: Vec<bool>,
}
pub struct HEngine { on: bool, default_model: String, preferred: Option<String>, models: Vec<String>, avail: Vec<HAvail>, cands: Vec<HCand> }
pub struct HTarget { engine: Option<usize>, model: String, effort: Option<String>, account: Option<String> }
pub struct HCase {
    in_engine: usize, in_model: String, in_effort: Option<String>, in_account: Option<String>, script: bool, tier: Option<usize>,
    sf: Option<bool>, target: Option<HTarget>, default_engine: usize, schedule_engine: Option<usize>, start_fallback: bool,
    order: Vec<(usize, String, Option<String>)>, engines: Vec<HEngine>,
}

// Lane-neutral answer, built only for the case lines.
pub struct OChoice {
    engine: usize, to_engine: Option<usize>, to_model: Option<String>, from: Option<Option<String>>, to: Option<Option<String>>,
    reason: usize, scope: Option<String>, all_blocked: bool, reset_at: Option<i64>,
}
pub struct OStart {
    engine: usize, model: String, effort: Option<String>, account: Option<String>, choice: Option<OChoice>,
    remedies: Vec<(usize, Option<String>, usize)>,
}
// way: 0 none, 1 auto, 2 pinned-same, 3 pinned-input
pub struct OPicked { way: usize, start: Option<OStart>, refresh: Vec<(usize, Option<String>)> }

const ENGINES: [&str; 10] = ["codex", "claude", "grok", "agy", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
const REASONS: [&str; 3] = ["no-model", "limit", "model-limit"];
const CODES: [&str; 2] = ["account-credit-use", "account-reset-credit"];
const WAYS: [&str; 4] = ["none", "auto", "pinned-same", "pinned-input"];

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }
fn account_field(a: &Option<Option<String>>) -> String {
    match a { None => "!".to_string(), Some(None) => "~".to_string(), Some(Some(id)) => hex(id) }
}

fn show(p: &OPicked) -> String {
    let start = match &p.start {
        None => "-".to_string(),
        Some(s) => {
            let choice = match &s.choice {
                None => "~".to_string(),
                Some(c) => format!("{},{},{},{},{},{},{},{},{}", ENGINES[c.engine], c.to_engine.map_or("~", |e| ENGINES[e]),
                    opt_hex(c.to_model.as_deref()), account_field(&c.from), account_field(&c.to), REASONS[c.reason], opt_hex(c.scope.as_deref()),
                    c.all_blocked as u8, c.reset_at.map_or("~".to_string(), |t| t.to_string())),
            };
            let remedies = if s.remedies.is_empty() { "~".to_string() } else {
                s.remedies.iter().map(|(e, a, k)| format!("{}/{}/{}", ENGINES[*e], opt_hex(a.as_deref()), CODES[*k])).collect::<Vec<_>>().join(";")
            };
            format!("{}:{}:{}:{}:{}:{}", ENGINES[s.engine], hex(&s.model), opt_hex(s.effort.as_deref()), opt_hex(s.account.as_deref()), choice, remedies)
        }
    };
    let refresh = if p.refresh.is_empty() { "~".to_string() } else {
        p.refresh.iter().map(|(e, a)| format!("{}/{}", ENGINES[*e], opt_hex(a.as_deref()))).collect::<Vec<_>>().join(";")
    };
    format!("{}|{}|{}", WAYS[p.way], start, refresh)
}

#[cfg(lane_hand)]
mod ty {
    use super::*;
    use super::sol::{Avail, By, Cand, Choice, Code, Eng, EngineTry, Input, Options, Picked, Reason, Start, Step, Switched, Target, Tier, Way};
    pub fn eng(n: usize) -> Eng { [Eng::Codex, Eng::Claude, Eng::Grok, Eng::Agy, Eng::Opencode, Eng::Kiro, Eng::Qwen, Eng::Gemini, Eng::Copilot, Eng::Cursor][n] }
    fn tier(n: usize) -> Tier { [Tier::Cheap, Tier::Mid, Tier::Strong][n] }
    fn reason(n: usize) -> Reason { [Reason::NoModel, Reason::Limit, Reason::ModelLimit][n] }
    fn reason_n(r: Reason) -> usize { match r { Reason::NoModel => 0, Reason::Limit => 1, Reason::ModelLimit => 2 } }
    pub struct Prepared { order: Vec<Step>, accounts: Vec<Option<String>>, engines: Vec<EngineTry> }
    pub fn prepare(c: &HCase) -> Prepared {
        Prepared {
            order: c.order.iter().map(|(e, m, _)| Step { engine: eng(*e), model: m.clone() }).collect(),
            accounts: c.order.iter().map(|(_, _, a)| a.clone()).collect(),
            engines: c.engines.iter().map(|e| EngineTry {
                on: e.on, default_model: e.default_model.clone(), preferred: e.preferred.clone(), models: e.models.clone(),
                avail: e.avail.iter().map(|a| Avail {
                    model: a.model.clone(), found: a.found, account: a.account.clone(), blocked: a.blocked,
                    switched: a.switched.as_ref().map(|(f, r, s)| Switched { from: f.clone(), reason: reason(*r), scope: s.clone() }),
                    blocked_by: a.by.as_ref().map(|(r, s)| By { reason: reason(*r), scope: s.clone() }), reset_at: a.reset_at,
                }).collect(),
                cands: e.cands.iter().map(|k| Cand {
                    account: k.account.clone(), unusable: k.unusable, metered: k.metered, credits: k.credits, credit_use: k.credit_use,
                    reset_offered: k.reset_offered, alone_pref: k.alone_pref.clone(), alone_other: k.alone_other.clone(),
                }).collect(),
            }).collect(),
        }
    }
    pub fn run(c: &HCase, p: &Prepared) -> Picked {
        let input = Input { engine: eng(c.in_engine), model: &c.in_model, effort: c.in_effort.as_deref(), account: c.in_account.as_deref(),
            script: c.script, tier: c.tier.map(tier), start_fallback: c.sf };
        let target = c.target.as_ref().map(|t| Target { engine: t.engine.map(eng), model: &t.model, effort: t.effort.as_deref(), account: t.account.as_deref() });
        let opt = Options { default_engine: eng(c.default_engine), schedule_engine: c.schedule_engine.map(eng), start_fallback: c.start_fallback,
            order: &p.order, order_accounts: &p.accounts, engines: &p.engines };
        sol::pick_schedule_start(&input, target.as_ref(), &opt)
    }
    fn choice(c: &Choice) -> OChoice {
        OChoice { engine: c.engine as usize, to_engine: c.to_engine.map(|e| e as usize), to_model: c.to_model.clone(), from: c.from.clone(),
            to: c.to.clone(), reason: reason_n(c.reason), scope: c.scope.clone(), all_blocked: c.all_blocked, reset_at: c.reset_at }
    }
    fn start(s: &Start) -> OStart {
        OStart { engine: s.engine as usize, model: s.model.clone(), effort: s.effort.clone(), account: s.account.clone(),
            choice: s.choice.as_ref().map(choice),
            remedies: s.remedies.iter().map(|r| (r.engine as usize, r.account.clone(), matches!(r.code, Code::ResetCredit) as usize)).collect() }
    }
    pub fn out(p: &Picked) -> OPicked {
        let (way, s) = match &p.way { Way::None => (0, None), Way::Auto(s) => (1, Some(start(s))), Way::PinnedSame => (2, None), Way::PinnedInput => (3, None) };
        OPicked { way, start: s, refresh: p.refresh.iter().map(|r| (r.engine as usize, r.account.clone())).collect() }
    }
    pub fn check(p: &Picked) -> usize {
        p.refresh.len() * 13 + match &p.way {
            Way::Auto(s) => 1 + s.model.len() * 3 + s.remedies.len() * 7 + s.choice.as_ref().map_or(0, |c| 5 + c.all_blocked as usize),
            Way::None => 0, Way::PinnedSame => 2, Way::PinnedInput => 3,
        }
    }
}

#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::*;
    use super::sol::{Avail, Cand, Choice, Code, Eng, EngineTry, Picked, Reason, Start, Step, Tier, Way};
    pub fn eng(n: usize) -> Eng { [Eng::Codex, Eng::Claude, Eng::Grok, Eng::Agy, Eng::Opencode, Eng::Kiro, Eng::Qwen, Eng::Gemini, Eng::Copilot, Eng::Cursor][n] }
    fn tier(n: usize) -> Tier { [Tier::Cheap, Tier::Mid, Tier::Strong][n] }
    fn reason(n: usize) -> Reason { [Reason::NoModel, Reason::Limit, Reason::ModelLimit][n] }
    fn reason_n(r: Reason) -> usize { match r { Reason::NoModel => 0, Reason::Limit => 1, Reason::ModelLimit => 2 } }
    fn eng_n(e: Eng) -> usize { e as usize }
    pub struct Prepared { order: Vec<Step>, accounts: Vec<String>, has: Vec<bool>, engines: Vec<EngineTry> }
    pub fn prepare(c: &HCase) -> Prepared {
        Prepared {
            order: c.order.iter().map(|(e, m, _)| Step { engine: eng(*e), model: m.clone() }).collect(),
            accounts: c.order.iter().map(|(_, _, a)| a.clone().unwrap_or_default()).collect(),
            has: c.order.iter().map(|(_, _, a)| a.is_some()).collect(),
            engines: c.engines.iter().map(|e| EngineTry {
                on: e.on, default_model: e.default_model.clone(), preferred: e.preferred.clone(), models: e.models.clone(),
                avail: e.avail.iter().map(|a| Avail {
                    model: a.model.clone(), found: a.found, account: a.account.clone(), blocked: a.blocked, switched: a.switched.is_some(),
                    sw_from: a.switched.as_ref().and_then(|s| s.0.clone()), sw_reason: reason(a.switched.as_ref().map_or(1, |s| s.1)),
                    sw_scope: a.switched.as_ref().and_then(|s| s.2.clone()), by: a.by.is_some(), by_reason: reason(a.by.as_ref().map_or(1, |b| b.0)),
                    by_scope: a.by.as_ref().and_then(|b| b.1.clone()), reset_at: a.reset_at,
                }).collect(),
                cands: e.cands.iter().map(|k| Cand {
                    account: k.account.clone(), unusable: k.unusable, metered: k.metered, credits: k.credits, credit_use: k.credit_use,
                    reset_offered: k.reset_offered, alone_pref: k.alone_pref.clone(), alone_other: k.alone_other.clone(),
                }).collect(),
            }).collect(),
        }
    }
    pub fn run(c: &HCase, p: &Prepared) -> Picked {
        let (has_target, t_has_engine, t_engine, t_model, t_effort, t_account) = match &c.target {
            Some(t) => (true, t.engine.is_some(), eng(t.engine.unwrap_or(0)), t.model.as_str(), &t.effort, &t.account),
            None => (false, false, Eng::Codex, "", &None, &None),
        };
        sol::pick_schedule_start(&p.engines, &p.order, &p.accounts, &p.has, eng(c.default_engine), c.schedule_engine.map(eng), c.start_fallback,
            eng(c.in_engine), &c.in_model, &c.in_effort, &c.in_account, c.script, c.tier.is_some(), tier(c.tier.unwrap_or(0)), c.sf.is_some(),
            c.sf.unwrap_or(false), has_target, t_has_engine, t_engine, t_model, t_effort, t_account)
    }
    fn choice(c: &Choice) -> OChoice {
        OChoice { engine: eng_n(c.engine), to_engine: c.to_engine.map(eng_n), to_model: c.to_model.clone(),
            from: if c.from_set { Some(c.from.clone()) } else { None }, to: if c.to_set { Some(c.to.clone()) } else { None },
            reason: reason_n(c.reason), scope: c.scope.clone(), all_blocked: c.all_blocked, reset_at: c.reset_at }
    }
    fn start(s: &Start) -> OStart {
        OStart { engine: eng_n(s.engine), model: s.model.clone(), effort: s.effort.clone(), account: s.account.clone(),
            choice: s.choice.as_ref().map(choice),
            remedies: s.remedies.iter().map(|r| (eng_n(r.engine), r.account.clone(), matches!(r.code, Code::ResetCredit) as usize)).collect() }
    }
    pub fn out(p: &Picked) -> OPicked {
        let (way, s) = match p.way { Way::Nothing => (0, None), Way::Auto => (1, Some(start(&p.start))), Way::PinnedSame => (2, None), Way::PinnedInput => (3, None) };
        OPicked { way, start: s, refresh: p.refresh.iter().map(|r| (eng_n(r.engine), r.account.clone())).collect() }
    }
    pub fn check(p: &Picked) -> usize {
        p.refresh.len() * 13 + match p.way {
            Way::Auto => 1 + p.start.model.len() * 3 + p.start.remedies.len() * 7 + p.start.choice.as_ref().map_or(0, |c| 5 + c.all_blocked as usize),
            Way::Nothing => 0, Way::PinnedSame => 2, Way::PinnedInput => 3,
        }
    }
}

#[cfg(lane_llvm)]
mod ty {
    use super::*;
    use super::sol::pruv_elements::{Avail, Cand, Choice, EngineTry, Picked, PruvOption, Start, Step};
    use super::sol::pruv_elements as el;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    use super::sol::{Eng, Tier};
    fn owned<T: super::sol::pruv_owned::PruvElement>(xs: impl ExactSizeIterator<Item = T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(xs.len());
        for x in xs { out.push(x); }
        out
    }
    fn text(s: &str) -> PruvText { PruvText::from(s) }
    fn otext(o: &Option<String>) -> PruvOption<PruvText> { match o { Some(s) => PruvOption::Some(text(s)), None => PruvOption::None } }
    fn oint(o: Option<i64>) -> PruvOption<i64> { match o { Some(v) => PruvOption::Some(v), None => PruvOption::None } }
    fn ostr(o: &PruvOption<PruvText>) -> Option<String> { match o { PruvOption::Some(t) => Some(t.as_str().to_string()), PruvOption::None => None } }
    fn oi(o: &PruvOption<i64>) -> Option<i64> { match o { PruvOption::Some(v) => Some(*v), PruvOption::None => None } }
    pub fn eng(n: usize) -> Eng { [Eng::Codex, Eng::Claude, Eng::Grok, Eng::Agy, Eng::Opencode, Eng::Kiro, Eng::Qwen, Eng::Gemini, Eng::Copilot, Eng::Cursor][n] }
    fn el_eng(n: usize) -> el::Eng {
        [el::Eng::Codex, el::Eng::Claude, el::Eng::Grok, el::Eng::Agy, el::Eng::Opencode, el::Eng::Kiro, el::Eng::Qwen, el::Eng::Gemini, el::Eng::Copilot, el::Eng::Cursor][n]
    }
    fn eng_n(e: el::Eng) -> usize {
        match e { el::Eng::Codex => 0, el::Eng::Claude => 1, el::Eng::Grok => 2, el::Eng::Agy => 3, el::Eng::Opencode => 4, el::Eng::Kiro => 5,
            el::Eng::Qwen => 6, el::Eng::Gemini => 7, el::Eng::Copilot => 8, el::Eng::Cursor => 9 }
    }
    fn tier(n: usize) -> Tier { [Tier::Cheap, Tier::Mid, Tier::Strong][n] }
    fn reason(n: usize) -> el::Reason { [el::Reason::NoModel, el::Reason::Limit, el::Reason::ModelLimit][n] }
    fn reason_n(r: el::Reason) -> usize { match r { el::Reason::NoModel => 0, el::Reason::Limit => 1, el::Reason::ModelLimit => 2 } }
    pub struct Prepared { order: PruvOwned<Step>, accounts: Vec<String>, has: PruvOwned<bool>, engines: PruvOwned<EngineTry> }
    pub fn prepare(c: &HCase) -> Prepared {
        Prepared {
            order: owned(c.order.iter().map(|(e, m, _)| Step { engine: el_eng(*e), model: text(m) })),
            accounts: c.order.iter().map(|(_, _, a)| a.clone().unwrap_or_default()).collect(),
            has: owned(c.order.iter().map(|(_, _, a)| a.is_some())),
            engines: owned(c.engines.iter().map(|e| EngineTry {
                on: e.on, default_model: text(&e.default_model), preferred: otext(&e.preferred), models: owned(e.models.iter().map(|m| text(m))),
                avail: owned(e.avail.iter().map(|a| Avail {
                    model: text(&a.model), found: a.found, account: otext(&a.account), blocked: a.blocked, switched: a.switched.is_some(),
                    sw_from: otext(&a.switched.as_ref().and_then(|s| s.0.clone())), sw_reason: reason(a.switched.as_ref().map_or(1, |s| s.1)),
                    sw_scope: otext(&a.switched.as_ref().and_then(|s| s.2.clone())), by: a.by.is_some(), by_reason: reason(a.by.as_ref().map_or(1, |b| b.0)),
                    by_scope: otext(&a.by.as_ref().and_then(|b| b.1.clone())), reset_at: oint(a.reset_at),
                })),
                cands: owned(e.cands.iter().map(|k| Cand {
                    account: otext(&k.account), unusable: k.unusable, metered: k.metered, credits: k.credits, credit_use: k.credit_use,
                    reset_offered: k.reset_offered, alone_pref: owned(k.alone_pref.iter().copied()), alone_other: owned(k.alone_other.iter().copied()),
                })),
            })),
        }
    }
    pub fn run(c: &HCase, p: &Prepared) -> Picked {
        let (has_target, t_has_engine, t_engine, t_model, t_effort, t_account) = match &c.target {
            Some(t) => (true, t.engine.is_some(), eng(t.engine.unwrap_or(0)), t.model.as_str(), &t.effort, &t.account),
            None => (false, false, Eng::Codex, "", &None, &None),
        };
        sol::pick_schedule_start(&p.engines, &p.order, &p.accounts, &p.has, eng(c.default_engine), c.schedule_engine.map(eng), c.start_fallback,
            eng(c.in_engine), &c.in_model, &c.in_effort, &c.in_account, c.script, c.tier.is_some(), tier(c.tier.unwrap_or(0)), c.sf.is_some(),
            c.sf.unwrap_or(false), has_target, t_has_engine, t_engine, t_model, t_effort, t_account)
    }
    fn choice(c: &Choice) -> OChoice {
        OChoice { engine: eng_n(c.engine), to_engine: match c.to_engine { PruvOption::Some(e) => Some(eng_n(e)), PruvOption::None => None },
            to_model: ostr(&c.to_model), from: if c.from_set { Some(ostr(&c.from)) } else { None }, to: if c.to_set { Some(ostr(&c.to)) } else { None },
            reason: reason_n(c.reason), scope: ostr(&c.scope), all_blocked: c.all_blocked, reset_at: oi(&c.reset_at) }
    }
    fn start(s: &Start) -> OStart {
        OStart { engine: eng_n(s.engine), model: s.model.as_str().to_string(), effort: ostr(&s.effort), account: ostr(&s.account),
            choice: match &s.choice { PruvOption::Some(c) => Some(choice(c)), PruvOption::None => None },
            remedies: s.remedies.as_slice().iter().map(|r| (eng_n(r.engine), ostr(&r.account), matches!(r.code, el::Code::ResetCredit) as usize)).collect() }
    }
    pub fn out(p: &Picked) -> OPicked {
        let (way, s) = match p.way { el::Way::Nothing => (0, None), el::Way::Auto => (1, Some(start(&p.start))), el::Way::PinnedSame => (2, None), el::Way::PinnedInput => (3, None) };
        OPicked { way, start: s, refresh: p.refresh.as_slice().iter().map(|r| (eng_n(r.engine), ostr(&r.account))).collect() }
    }
    pub fn check(p: &Picked) -> usize {
        p.refresh.len() * 13 + match p.way {
            el::Way::Auto => 1 + p.start.model.len() * 3 + p.start.remedies.len() * 7
                + match &p.start.choice { PruvOption::Some(c) => 5 + c.all_blocked as usize, PruvOption::None => 0 },
            el::Way::Nothing => 0, el::Way::PinnedSame => 2, el::Way::PinnedInput => 3,
        }
    }
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() { "0" => false, "1" => true, other => panic!("invalid flag {other}") }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn absent(&mut self) -> bool {
        if self.0.clone().next() == Some("~") { self.token(); true } else { false }
    }
    fn opt(&mut self) -> Option<String> { if self.absent() { None } else { Some(self.text()) } }
    fn opt_num(&mut self) -> Option<usize> { if self.absent() { None } else { Some(self.number()) } }
    fn opt_int(&mut self) -> Option<i64> { if self.absent() { None } else { Some(self.token().parse().unwrap()) } }
    fn opt_flag(&mut self) -> Option<bool> { if self.absent() { None } else { Some(self.flag()) } }
    fn flags(&mut self) -> Vec<bool> { let n = self.number(); (0..n).map(|_| self.flag()).collect() }
    fn avail(&mut self) -> HAvail {
        let model = self.text();
        let (found, account, blocked) = (self.flag(), self.opt(), self.flag());
        let switched = if self.flag() { Some((self.opt(), self.number(), self.opt())) } else { None };
        let by = if self.flag() { Some((self.number(), self.opt())) } else { None };
        HAvail { model, found, account, blocked, switched, by, reset_at: self.opt_int() }
    }
    fn cand(&mut self) -> HCand {
        let account = self.opt();
        let (unusable, metered, credits, credit_use, reset_offered) = (self.flag(), self.flag(), self.flag(), self.flag(), self.flag());
        HCand { account, unusable, metered, credits, credit_use, reset_offered, alone_pref: self.flags(), alone_other: self.flags() }
    }
    fn engine(&mut self) -> HEngine {
        let (on, default_model, preferred) = (self.flag(), self.text(), self.opt());
        let n = self.number();
        let models = (0..n).map(|_| self.text()).collect();
        let n = self.number();
        let avail = (0..n).map(|_| self.avail()).collect();
        let n = self.number();
        let cands = (0..n).map(|_| self.cand()).collect();
        HEngine { on, default_model, preferred, models, avail, cands }
    }
    fn case(&mut self) -> HCase {
        let (in_engine, in_model, in_effort, in_account) = (self.number(), self.text(), self.opt(), self.opt());
        let (script, tier, sf) = (self.flag(), self.opt_num(), self.opt_flag());
        let target = if !self.flag() { None } else {
            Some(HTarget { engine: self.opt_num(), model: self.text(), effort: self.opt(), account: self.opt() })
        };
        let (default_engine, schedule_engine, start_fallback) = (self.number(), self.opt_num(), self.flag());
        let n = self.number();
        let order = (0..n).map(|_| (self.number(), self.text(), self.opt())).collect();
        let engines = (0..10).map(|_| self.engine()).collect();
        HCase { in_engine, in_model, in_effort, in_account, script, tier, sf, target, default_engine, schedule_engine, start_fallback, order, engines }
    }
}

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let c = t_.case();
    assert!(t_.0.next().is_none());
    let p = ty::prepare(&c);
    show(&ty::out(&ty::run(&c, &p)))
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

// A smoke case: `on` engines of 10 with `m` models and `a` accounts (login first); every model has an answer, about
// `blocked_pct` of them blocked; the recovery order has `steps` lines over the engines.
fn smoke_case(salt: usize, on: usize, m: usize, a: usize, blocked_pct: usize, steps: usize, tier: Option<usize>, all_blocked: bool) -> HCase {
    let names = ["claude-opus-5-5", "sonnet", "haiku", "fable", "gpt-5.5", "gpt-5.5-mini", "grok-4", "luna"];
    let engines = (0..10usize).map(|e| {
        let models: Vec<String> = (0..m).map(|k| format!("{}-{e}", names[(k + e) % names.len()])).collect();
        let avail = models.iter().enumerate().map(|(k, id)| {
            let roll = (k * 37 + e * 11 + salt * 7) % 100;
            let blocked = all_blocked || roll < blocked_pct;
            HAvail {
                model: id.clone(), found: true, account: if k % 3 == 0 { None } else { Some(format!("acct-{}@example", k % a.max(1))) }, blocked,
                switched: if !blocked && k % 4 == 1 { Some((None, 1, Some("Fable".to_string()))) } else { None },
                by: if blocked && k % 2 == 0 { Some((2, Some("opus".to_string()))) } else { None },
                reset_at: if blocked && roll % 9 != 0 { Some(1_765_000_000_000 + (roll * 60_000) as i64) } else { None },
            }
        }).collect();
        let cands = (0..a).map(|i| HCand {
            account: if i == 0 { None } else { Some(format!("acct-{i}@example")) }, unusable: i % 7 == 6, metered: i % 11 == 10,
            credits: i % 3 == 0, credit_use: i % 2 == 1, reset_offered: i % 4 == 2,
            alone_pref: (0..m).map(|k| (k + i) % 3 != 0).collect(), alone_other: (0..m).map(|k| (k + i + salt) % 2 == 0).collect(),
        }).collect();
        HEngine { on: e < on, default_model: models.first().cloned().unwrap_or_default(), preferred: if e % 2 == 0 { None } else { Some(format!("acct-{}@example", 1 + e % a.max(2))) },
            models, avail, cands }
    }).collect();
    HCase {
        in_engine: salt % on.max(1), in_model: format!("{}-{}", names[salt % names.len()], salt % on.max(1)), in_effort: Some("high".to_string()),
        in_account: Some("auto".to_string()), script: salt % 2 == 0, tier, sf: Some(true),
        target: Some(HTarget { engine: Some((salt + 1) % on.max(1)), model: format!("{}-{}", names[(salt + 1) % names.len()], (salt + 1) % on.max(1)),
            effort: None, account: None }),
        default_engine: 0, schedule_engine: None, start_fallback: true,
        order: (0..steps).map(|k| ((k * 3 + salt) % 10, format!("{}-{}", names[k % names.len()], (k * 3 + salt) % 10), if k % 3 == 2 { Some(format!("acct-{}@example", 1 + k % 4)) } else { None })).collect(),
        engines,
    }
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // auto start M: 4 engines on, 6 models x 8 accounts, ~30% blocked, 1e5 calls over 16 prebuilt cases (half tier).
    let cases: Vec<HCase> = (0..16).map(|s| smoke_case(s, 4, 6, 8, 30, 6, if s % 2 == 0 { Some(s % 3) } else { None }, false)).collect();
    let prepared: Vec<ty::Prepared> = cases.iter().map(ty::prepare).collect();
    cell("auto_start M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize {
            let p = black_box(ty::run(black_box(&cases[i % 16]), black_box(&prepared[i % 16])));
            sum += ty::check(&p);
        }
        sum
    });
    // fallback L: every model blocked, a 12-line order walked to the end, 1e4 calls.
    let cases: Vec<HCase> = (0..4).map(|s| smoke_case(s, 10, 6, 8, 100, 12, None, true)).collect();
    let prepared: Vec<ty::Prepared> = cases.iter().map(ty::prepare).collect();
    cell("fallback L", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            let p = black_box(ty::run(black_box(&cases[i % 4]), black_box(&prepared[i % 4])));
            sum += ty::check(&p);
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
