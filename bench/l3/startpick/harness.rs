#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Host records (what the Lair caller has after Date.parse, creditsAvailable and the labelI18n lookup). Each lane turns them
// into its own records once, outside the timed runs: hand Rust takes the Rust shape (f64 used, Option<Vec<_>>), rs/rust
// and rs/llvm take the Pruv entry shape (order key of used, has_* + Vec, README gap rows).
#[derive(Clone)]
pub struct HWin { id: String, used: f64, minutes: Option<i64>, resets_at: Option<i64>, resets_given: bool, checked_at: Option<i64>, scope: Option<String> }
#[derive(Clone)]
pub struct HModel { id: String, label: String, named: Option<String>, efforts: Option<Vec<String>>, speeds: Option<Vec<String>> }
#[derive(Clone)]
pub struct HCand {
    account: Option<String>, state: usize, limit_resets_at: Option<i64>, windows: Vec<HWin>, models: Option<Vec<HModel>>,
    credits: bool, credit_use: bool, metered: bool, preferred: bool, unusable: bool,
}
pub struct Req { claude: bool, model_id: Option<String>, model_label: Option<String>, effort: Option<String>, speed: Option<String>,
    check_single: bool, credits_allowed: bool, now: i64 }

// A pick as text: account | switched | credit | blocked | resetAt | blockedBy
fn reason_name(n: usize) -> &'static str { ["no-model", "limit", "model-limit"][n] }
fn pick_line(account: Option<&str>, switched: Option<(Option<&str>, usize, Option<&str>, bool)>, credit: bool, blocked: bool,
             reset_at: Option<i64>, by: Option<(usize, Option<&str>)>) -> String {
    let sw = match switched {
        Some((from, reason, scope, credit)) => format!("{}:{}:{}:{}", opt_hex(from), reason_name(reason), opt_hex(scope), credit as u8),
        None => "~".to_string(),
    };
    let by = match by { Some((reason, scope)) => format!("{}:{}", reason_name(reason), opt_hex(scope)), None => "~".to_string() };
    let reset = match reset_at { Some(t) => t.to_string(), None => "~".to_string() };
    format!("{}|{}|{}|{}|{}|{}", opt_hex(account), sw, credit as u8, blocked as u8, reset, by)
}

// The order key of an f64 (LMAPPLAN109-G1): f64 order equals i64 order of the key; -0 is +0 (the host normalizes it).
fn used_key(f: f64) -> i64 {
    let f = if f == 0.0 { 0.0 } else { f };
    let b = f.to_bits() as i64;
    if b < 0 { b ^ i64::MAX } else { b }
}

#[cfg(lane_hand)]
mod ty {
    use super::*;
    use super::sol::{Cand, Eng, Model, Pick, Reason, State, Step, StepPick, Tier, Win};
    pub type Cands = Vec<Cand>;
    pub type Models = Vec<Model>;
    pub type Order = Vec<Step>;
    pub type Picks = Vec<StepPick>;
    pub type Tried = Vec<Eng>;
    pub type Ids = Vec<String>;
    fn state(n: usize) -> State { [State::Ready, State::Checking, State::UsageLimit, State::Other][n] }
    pub fn eng(n: usize) -> Eng { [Eng::Codex, Eng::Claude, Eng::Grok, Eng::Agy, Eng::Opencode, Eng::Kiro, Eng::Qwen, Eng::Gemini, Eng::Copilot, Eng::Cursor][n] }
    pub fn tier(n: usize) -> Tier { [Tier::Cheap, Tier::Mid, Tier::Strong][n] }
    fn win(w: &HWin) -> Win { Win { id: w.id.clone(), used: w.used, minutes: w.minutes, resets_at: w.resets_at, resets_given: w.resets_given, checked_at: w.checked_at, scope: w.scope.clone() } }
    fn model(m: &HModel) -> Model { Model { id: m.id.clone(), label: m.label.clone(), named: m.named.clone(), efforts: m.efforts.clone(), speeds: m.speeds.clone() } }
    pub fn models(ms: &[HModel]) -> Models { ms.iter().map(model).collect() }
    pub fn cands(cs: &[HCand]) -> Cands {
        cs.iter().map(|c| Cand { account: c.account.clone(), state: state(c.state), limit_resets_at: c.limit_resets_at, windows: c.windows.iter().map(win).collect(),
            models: c.models.as_ref().map(|ms| models(ms)), credits: c.credits, credit_use: c.credit_use, metered: c.metered, preferred: c.preferred, unusable: c.unusable }).collect()
    }
    pub fn order(steps: &[(usize, String)]) -> Order { steps.iter().map(|(e, m)| Step { engine: eng(*e), model: m.clone() }).collect() }
    pub fn picks(ps: &[usize]) -> Picks { ps.iter().map(|p| [StepPick::Missing, StepPick::Blocked, StepPick::Open][*p]).collect() }
    pub fn tried(ts: &[usize]) -> Tried { ts.iter().map(|t| eng(*t)).collect() }
    pub fn ids(xs: &[String]) -> Ids { xs.to_vec() }
    fn reason(r: Reason) -> usize { match r { Reason::NoModel => 0, Reason::Limit => 1, Reason::ModelLimit => 2 } }
    pub fn show(p: &Pick) -> String {
        pick_line(p.account.as_deref(), p.switched.as_ref().map(|s| (s.from.as_deref(), reason(s.reason), s.scope.as_deref(), s.credit)),
            p.credit, p.blocked, p.reset_at, p.blocked_by.as_ref().map(|b| (reason(b.reason), b.scope.as_deref())))
    }
    pub fn check(p: &Pick) -> usize { p.account.as_ref().map_or(1, |a| a.len() + 2) + 7 * p.blocked as usize + 11 * p.switched.is_some() as usize }
    pub fn pick(q: &Req, c: &Cands) -> Pick {
        sol::pick_start_account(q.claude, q.model_id.as_deref(), q.model_label.as_deref(), q.effort.as_deref(), q.speed.as_deref(), c, q.check_single, q.credits_allowed, q.now)
    }
    pub fn avail(q: &Req, c: &Cands) -> Option<Pick> {
        sol::pick_available_start_account(q.claude, q.model_id.as_deref(), q.model_label.as_deref(), q.effort.as_deref(), q.speed.as_deref(), c, q.credits_allowed, q.now)
    }
    pub fn scope(scope: &str, id: &str, label: &Option<String>) -> bool { sol::scope_matches_model(scope, id, label.as_deref()) }
    pub fn listed(claude: bool, m: &Models, id: &str) -> Option<usize> { sol::engine_listed_model(claude, m, id) }
    pub fn engine(e: usize, o: &Order, p: &Picks, t: &Tried) -> Option<usize> { sol::pick_start_engine(eng(e), o, p, t) }
    pub fn tier_models(t: usize, d: &str, ids: &Ids) -> Vec<String> { sol::tier_models(tier(t), d, ids).into_iter().map(str::to_string).collect() }
    pub fn tier_models_len(t: usize, d: &str, ids: &Ids) -> usize { sol::tier_models(tier(t), d, ids).len() }
    pub fn pick_tier(t: usize, d: &str, ids: &Ids) -> Option<String> { sol::pick_tier_model(tier(t), d, ids).map(str::to_string) }
}

#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::*;
    use super::sol::{Cand, Eng, Model, Pick, Reason, State, Step, StepPick, Tier, Win};
    pub type Cands = Vec<Cand>;
    pub type Models = Vec<Model>;
    pub type Order = Vec<Step>;
    pub type Picks = Vec<StepPick>;
    pub type Tried = Vec<Eng>;
    pub type Ids = Vec<String>;
    fn state(n: usize) -> State { [State::Ready, State::Checking, State::UsageLimit, State::Other][n] }
    pub fn eng(n: usize) -> Eng { [Eng::Codex, Eng::Claude, Eng::Grok, Eng::Agy, Eng::Opencode, Eng::Kiro, Eng::Qwen, Eng::Gemini, Eng::Copilot, Eng::Cursor][n] }
    pub fn tier(n: usize) -> Tier { [Tier::Cheap, Tier::Mid, Tier::Strong][n] }
    fn win(w: &HWin) -> Win { Win { id: w.id.clone(), used: used_key(w.used), minutes: w.minutes, resets_at: w.resets_at, resets_given: w.resets_given, checked_at: w.checked_at, scope: w.scope.clone() } }
    fn model(m: &HModel) -> Model {
        Model { id: m.id.clone(), label: m.label.clone(), named: m.named.clone(), efforts: m.efforts.clone().unwrap_or_default(), has_efforts: m.efforts.is_some(),
            speeds: m.speeds.clone().unwrap_or_default(), has_speeds: m.speeds.is_some() }
    }
    pub fn models(ms: &[HModel]) -> Models { ms.iter().map(model).collect() }
    pub fn cands(cs: &[HCand]) -> Cands {
        cs.iter().map(|c| Cand { account: c.account.clone(), state: state(c.state), limit_resets_at: c.limit_resets_at, windows: c.windows.iter().map(win).collect(),
            models: c.models.as_ref().map_or_else(Vec::new, |ms| models(ms)), has_models: c.models.is_some(), credits: c.credits, credit_use: c.credit_use,
            metered: c.metered, preferred: c.preferred, unusable: c.unusable }).collect()
    }
    pub fn order(steps: &[(usize, String)]) -> Order { steps.iter().map(|(e, m)| Step { engine: eng(*e), model: m.clone() }).collect() }
    pub fn picks(ps: &[usize]) -> Picks { ps.iter().map(|p| [StepPick::Missing, StepPick::Blocked, StepPick::Open][*p]).collect() }
    pub fn tried(ts: &[usize]) -> Tried { ts.iter().map(|t| eng(*t)).collect() }
    pub fn ids(xs: &[String]) -> Ids { xs.to_vec() }
    fn reason(r: Reason) -> usize { match r { Reason::NoModel => 0, Reason::Limit => 1, Reason::ModelLimit => 2 } }
    pub fn show(p: &Pick) -> String {
        pick_line(p.account.as_deref(), p.switched.as_ref().map(|s| (s.from.as_deref(), reason(s.reason), s.scope.as_deref(), s.credit)),
            p.credit, p.blocked, p.reset_at, p.blocked_by.as_ref().map(|b| (reason(b.reason), b.scope.as_deref())))
    }
    pub fn check(p: &Pick) -> usize { p.account.as_ref().map_or(1, |a| a.len() + 2) + 7 * p.blocked as usize + 11 * p.switched.is_some() as usize }
    pub fn pick(q: &Req, c: &Cands) -> Pick {
        sol::pick_start_account(q.claude, &q.model_id, &q.model_label, &q.effort, &q.speed, c, q.check_single, q.credits_allowed, q.now)
    }
    // LMAPPLAN109-G2: the Pruv entry returns Avail { some, pick }; the harness turns it back into Option<Pick>.
    pub fn avail(q: &Req, c: &Cands) -> Option<Pick> {
        let a = sol::pick_available_start_account(q.claude, &q.model_id, &q.model_label, &q.effort, &q.speed, c, q.credits_allowed, q.now);
        if a.some { Some(a.pick) } else { None }
    }
    pub fn scope(scope: &str, id: &str, label: &Option<String>) -> bool { sol::scope_matches_model(scope, id, label) }
    pub fn listed(claude: bool, m: &Models, id: &str) -> Option<usize> { sol::engine_listed_model(claude, m, id) }
    pub fn engine(e: usize, o: &Order, p: &Picks, t: &Tried) -> Option<usize> { sol::pick_start_engine(eng(e), o, p, t) }
    pub fn tier_models(t: usize, d: &str, ids: &Ids) -> Vec<String> { sol::tier_models(tier(t), d, ids) }
    pub fn tier_models_len(t: usize, d: &str, ids: &Ids) -> usize { sol::tier_models(tier(t), d, ids).len() }
    pub fn pick_tier(t: usize, d: &str, ids: &Ids) -> Option<String> { sol::pick_tier_model(tier(t), d, ids) }
}

#[cfg(lane_llvm)]
mod ty {
    use super::*;
    use super::sol::pruv_elements::{Cand, Model, Pick, PruvOption, Reason, State, Step, Win};
    use super::sol::pruv_elements as el;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    use super::sol::{Eng, Tier};
    pub type Cands = PruvOwned<Cand>;
    pub type Models = PruvOwned<Model>;
    pub type Order = PruvOwned<Step>;
    pub type Picks = PruvOwned<el::StepPick>;
    pub type Tried = PruvOwned<el::Eng>;
    pub type Ids = Vec<String>;
    fn owned<T: super::sol::pruv_owned::PruvElement>(xs: impl ExactSizeIterator<Item = T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(xs.len());
        for x in xs { out.push(x); }
        out
    }
    fn text(s: &str) -> PruvText { PruvText::from(s) }
    fn otext(o: &Option<String>) -> PruvOption<PruvText> { match o { Some(s) => PruvOption::Some(text(s)), None => PruvOption::None } }
    fn oint(o: Option<i64>) -> PruvOption<i64> { match o { Some(v) => PruvOption::Some(v), None => PruvOption::None } }
    fn texts(o: &Option<Vec<String>>) -> PruvOwned<PruvText> { match o { Some(v) => owned(v.iter().map(|s| text(s))), None => PruvOwned::with_capacity(0) } }
    fn state(n: usize) -> State { [State::Ready, State::Checking, State::UsageLimit, State::Other][n] }
    pub fn eng(n: usize) -> Eng { [Eng::Codex, Eng::Claude, Eng::Grok, Eng::Agy, Eng::Opencode, Eng::Kiro, Eng::Qwen, Eng::Gemini, Eng::Copilot, Eng::Cursor][n] }
    fn el_eng(n: usize) -> el::Eng {
        [el::Eng::Codex, el::Eng::Claude, el::Eng::Grok, el::Eng::Agy, el::Eng::Opencode, el::Eng::Kiro, el::Eng::Qwen, el::Eng::Gemini, el::Eng::Copilot, el::Eng::Cursor][n]
    }
    pub fn tier(n: usize) -> Tier { [Tier::Cheap, Tier::Mid, Tier::Strong][n] }
    fn win(w: &HWin) -> Win {
        Win { id: text(&w.id), used: used_key(w.used), minutes: oint(w.minutes), resets_at: oint(w.resets_at), resets_given: w.resets_given,
            checked_at: oint(w.checked_at), scope: otext(&w.scope) }
    }
    fn model(m: &HModel) -> Model {
        Model { id: text(&m.id), label: text(&m.label), named: otext(&m.named), efforts: texts(&m.efforts), has_efforts: m.efforts.is_some(),
            speeds: texts(&m.speeds), has_speeds: m.speeds.is_some() }
    }
    pub fn models(ms: &[HModel]) -> Models { owned(ms.iter().map(model)) }
    pub fn cands(cs: &[HCand]) -> Cands {
        owned(cs.iter().map(|c| Cand { account: otext(&c.account), state: state(c.state), limit_resets_at: oint(c.limit_resets_at),
            windows: owned(c.windows.iter().map(win)), models: c.models.as_ref().map_or_else(|| PruvOwned::with_capacity(0), |ms| models(ms)),
            has_models: c.models.is_some(), credits: c.credits, credit_use: c.credit_use, metered: c.metered, preferred: c.preferred, unusable: c.unusable }))
    }
    pub fn order(steps: &[(usize, String)]) -> Order { owned(steps.iter().map(|(e, m)| Step { engine: el_eng(*e), model: text(m) })) }
    pub fn picks(ps: &[usize]) -> Picks { owned(ps.iter().map(|p| [el::StepPick::Missing, el::StepPick::Blocked, el::StepPick::Open][*p])) }
    pub fn tried(ts: &[usize]) -> Tried { owned(ts.iter().map(|t| el_eng(*t))) }
    pub fn ids(xs: &[String]) -> Ids { xs.to_vec() }
    fn reason(r: Reason) -> usize { match r { Reason::NoModel => 0, Reason::Limit => 1, Reason::ModelLimit => 2 } }
    fn ostr(o: &PruvOption<PruvText>) -> Option<&str> { match o { PruvOption::Some(t) => Some(t.as_str()), PruvOption::None => None } }
    pub fn show(p: &Pick) -> String {
        let sw = match &p.switched { PruvOption::Some(s) => Some((ostr(&s.from), reason(s.reason), ostr(&s.scope), s.credit)), PruvOption::None => None };
        let by = match &p.blocked_by { PruvOption::Some(b) => Some((reason(b.reason), ostr(&b.scope))), PruvOption::None => None };
        let reset = match p.reset_at { PruvOption::Some(t) => Some(t), PruvOption::None => None };
        pick_line(ostr(&p.account), sw, p.credit, p.blocked, reset, by)
    }
    pub fn check(p: &Pick) -> usize {
        ostr(&p.account).map_or(1, |a| a.len() + 2) + 7 * p.blocked as usize + 11 * matches!(p.switched, PruvOption::Some(_)) as usize
    }
    pub fn pick(q: &Req, c: &Cands) -> Pick {
        sol::pick_start_account(q.claude, &q.model_id, &q.model_label, &q.effort, &q.speed, c, q.check_single, q.credits_allowed, q.now)
    }
    pub fn avail(q: &Req, c: &Cands) -> Option<Pick> {
        let a = sol::pick_available_start_account(q.claude, &q.model_id, &q.model_label, &q.effort, &q.speed, c, q.credits_allowed, q.now);
        if a.some { Some(a.pick) } else { None }
    }
    pub fn scope(scope: &str, id: &str, label: &Option<String>) -> bool { sol::scope_matches_model(scope, id, label) }
    pub fn listed(claude: bool, m: &Models, id: &str) -> Option<usize> {
        match sol::engine_listed_model(claude, m, id) { PruvOption::Some(i) => Some(i), PruvOption::None => None }
    }
    pub fn engine(e: usize, o: &Order, p: &Picks, t: &Tried) -> Option<usize> {
        match sol::pick_start_engine(eng(e), o, p, t) { PruvOption::Some(i) => Some(i), PruvOption::None => None }
    }
    pub fn tier_models(t: usize, d: &str, ids: &Ids) -> Vec<String> { sol::tier_models(tier(t), d, ids) }
    pub fn tier_models_len(t: usize, d: &str, ids: &Ids) -> usize { sol::tier_models(tier(t), d, ids).len() }
    pub fn pick_tier(t: usize, d: &str, ids: &Ids) -> Option<String> { sol::pick_tier_model(tier(t), d, ids) }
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
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn opt_int(&mut self) -> Option<i64> { if self.absent() { None } else { Some(self.integer()) } }
    fn float(&mut self) -> f64 { self.token().parse().unwrap() }
    fn strings(&mut self) -> Vec<String> {
        let n = self.number();
        (0..n).map(|_| self.text()).collect()
    }
    fn opt_strings(&mut self) -> Option<Vec<String>> { if self.absent() { None } else { Some(self.strings()) } }
    fn numbers(&mut self) -> Vec<usize> {
        let n = self.number();
        (0..n).map(|_| self.number()).collect()
    }
    fn model(&mut self) -> HModel {
        HModel { id: self.text(), label: self.text(), named: self.opt(), efforts: self.opt_strings(), speeds: self.opt_strings() }
    }
    fn models(&mut self) -> Vec<HModel> {
        let n = self.number();
        (0..n).map(|_| self.model()).collect()
    }
    fn win(&mut self) -> HWin {
        HWin { id: self.text(), used: self.float(), minutes: self.opt_int(), resets_given: self.flag(), resets_at: self.opt_int(), checked_at: self.opt_int(),
            scope: self.opt() }
    }
    fn cand(&mut self) -> HCand {
        let account = self.opt();
        let state = self.number();
        let limit_resets_at = self.opt_int();
        let (credits, credit_use, metered, preferred, unusable) = (self.flag(), self.flag(), self.flag(), self.flag(), self.flag());
        let n = self.number();
        let windows = (0..n).map(|_| self.win()).collect();
        let models = if self.absent() { None } else { Some(self.models()) };
        HCand { account, state, limit_resets_at, windows, models, credits, credit_use, metered, preferred, unusable }
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }
const ENGINES: [&str; 10] = ["codex", "claude", "grok", "agy", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "P" | "A" => {
            let claude = t_.flag();
            let model_id = t_.opt();
            let model_label = t_.opt();
            let effort = t_.opt();
            let speed = t_.opt();
            let check_single = t_.flag();
            let credits_allowed = t_.flag();
            let now = t_.integer();
            let n = t_.number();
            let hc: Vec<HCand> = (0..n).map(|_| t_.cand()).collect();
            let q = Req { claude, model_id, model_label, effort, speed, check_single, credits_allowed, now };
            let c = ty::cands(&hc);
            if op == "P" { ty::show(&ty::pick(&q, &c)) } else { match ty::avail(&q, &c) { Some(p) => ty::show(&p), None => "none".to_string() } }
        }
        "S" => {
            let scope = t_.text();
            let id = t_.text();
            let label = t_.opt();
            ty::scope(&scope, &id, &label).to_string()
        }
        "L" => {
            let claude = t_.flag();
            let hm = t_.models();
            let id = t_.text();
            match ty::listed(claude, &ty::models(&hm), &id) { Some(i) => i.to_string(), None => "~".to_string() }
        }
        "E" => {
            let engine = t_.number();
            let n = t_.number();
            let steps: Vec<(usize, String)> = (0..n).map(|_| (t_.number(), t_.text())).collect();
            let picks = t_.numbers();
            let tried = t_.numbers();
            match ty::engine(engine, &ty::order(&steps), &ty::picks(&picks), &ty::tried(&tried)) {
                Some(i) => format!("{}:{}", ENGINES[steps[i].0], hex(&steps[i].1)),
                None => "~".to_string(),
            }
        }
        "T" | "K" => {
            let tier = t_.number();
            let default_model = t_.text();
            let ids = ty::ids(&t_.strings());
            if op == "T" {
                let found = ty::tier_models(tier, &default_model, &ids);
                if found.is_empty() { "~".to_string() } else { found.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",") }
            } else {
                opt_hex(ty::pick_tier(tier, &default_model, &ids).as_deref())
            }
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
    out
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

// A candidate list for the smoke cells: `n` accounts with `w` windows each (some model-scoped, a few full) and `m` models.
fn smoke_cands(n: usize, w: usize, m: usize, salt: usize) -> Vec<HCand> {
    let names = ["opus", "sonnet", "haiku", "fable", "gpt-5.5", "gpt-5.5-mini", "grok-4", "luna"];
    (0..n).map(|i| HCand {
        account: if i == 0 { None } else { Some(format!("acct-{i}@example")) },
        state: if (i + salt) % 7 == 3 { 2 } else { 0 },
        limit_resets_at: if (i + salt) % 7 == 3 { Some(1_800_000_000_000 + i as i64) } else { None },
        windows: (0..w).map(|k| HWin {
            id: if k == 0 { "grok-free".to_string() } else { format!("w{k}") },
            used: ((i * 37 + k * 11 + salt) % 120) as f64 + 0.5,
            minutes: Some(300),
            resets_at: if k % 3 == 0 { None } else { Some(1_765_000_000_000 + (k * 60_000) as i64) },
            resets_given: k % 3 != 0,
            checked_at: Some(1_764_999_000_000),
            scope: if k % 4 == 1 { Some(["Fable", "opus", "Sonnet 5"][k % 3].to_string()) } else { None },
        }).collect(),
        models: if i % 5 == 4 { None } else {
            Some((0..m).map(|k| HModel {
                id: names[k % names.len()].to_string(), label: format!("{} {k}", names[k % names.len()].to_uppercase()), named: None,
                efforts: Some(vec!["low".to_string(), "medium".to_string(), "high".to_string()]), speeds: if k % 2 == 0 { None } else { Some(vec!["fast".to_string()]) },
            }).collect())
        },
        credits: i % 3 == 0, credit_use: i % 2 == 0, metered: i % 11 == 10, preferred: i == (salt % n.max(1)), unusable: false,
    }).collect()
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let now = 1_765_000_000_000i64;
    // pick M: 4 candidates x 6 windows x 8 models, 1e6 calls over 16 prebuilt lists and 4 requests.
    let lists: Vec<ty::Cands> = (0..16).map(|s| ty::cands(&smoke_cands(4, 6, 8, s))).collect();
    let reqs: Vec<Req> = ["claude-opus-5-5[1m]", "sonnet", "default", "gpt-5.5"].iter().enumerate().map(|(k, id)| Req {
        claude: k < 3, model_id: Some(id.to_string()), model_label: Some(format!("Label {k}")), effort: if k % 2 == 0 { Some("high".to_string()) } else { None },
        speed: if k == 1 { Some("fast".to_string()) } else { None }, check_single: true, credits_allowed: k != 2, now,
    }).collect();
    cell("pick M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let p = black_box(ty::pick(black_box(&reqs[i % 4]), black_box(&lists[i % 16])));
            sum += ty::check(&p);
        }
        sum
    });
    // pick L: 64 candidates x 16 windows x 8 models, 10000 calls (available pick, every candidate rated).
    let big: Vec<ty::Cands> = (0..4).map(|s| ty::cands(&smoke_cands(64, 16, 8, s))).collect();
    cell("pick L", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            sum += match black_box(ty::avail(black_box(&reqs[i % 4]), black_box(&big[i % 4]))) { Some(p) => ty::check(&p), None => 3 };
        }
        sum
    });
    // engine_pick M: 8 order lines, 1e6 calls.
    let steps: Vec<(usize, String)> = (0..8usize).map(|k| ((k * 3) % 10, format!("model-{k}"))).collect();
    let order = ty::order(&steps);
    let pick_sets: Vec<ty::Picks> = (0..8usize).map(|s| ty::picks(&(0..8usize).map(|k| if k == 7 - s % 8 { 2 } else { (k + s) % 2 }).collect::<Vec<_>>())).collect();
    let tried = ty::tried(&[1, 4]);
    cell("engine_pick M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += black_box(ty::engine(i % 10, black_box(&order), black_box(&pick_sets[i % 8]), black_box(&tried))).map_or(9, |k| k);
        }
        sum
    });
    // scope M: 1e6 scope checks.
    let scopes = ["Fable", "opus", "Sonnet 5", "claude-opus-5-5"];
    let ids = ["claude-opus-5-5[1m]", "fable", "sonnet", "default"];
    let labels = [Some("Fable 5.2".to_string()), None, Some("Sonnet 5.5".to_string()), Some("Opus".to_string())];
    cell("scope M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += black_box(ty::scope(black_box(scopes[i % 4]), black_box(ids[(i / 4) % 4]), black_box(&labels[(i / 16) % 4]))) as usize;
        }
        sum
    });
    // tier tiny: tier_models over 12 ids, 64 calls.
    let tier_ids = ty::ids(&["claude-opus-5-5", "sonnet", "haiku", "gpt-5.5-mini", "gpt-5.5", "fable", "luna", "grok-4", "qwen-max", "flash-lite", "o4", "x"]
        .iter().map(|s| s.to_string()).collect::<Vec<_>>());
    cell("tier_models tiny", rounds, || {
        let mut sum = 0usize;
        for i in 0..64usize { sum += black_box(ty::tier_models_len(i % 3, black_box(["opus", "sonnet", "haiku"][i % 3]), black_box(&tier_ids))); }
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
