// LMAP-VM hand Rust: Lair b62841135 src/backend/schedules.ts `pickScheduleStart` (806-817) and `pickAutoStart` (820-883),
// with src/backend/schedule-credit-stop.ts `earliestScheduleReset` (60-63) and `addScheduleLimitRemedies` (68-83) ported
// inline (under 20 lines each). Shape reference for root.pruv (same fns, same order).
// Host-side (not ported): startCandidates (the host passes the candidate facts of each engine), pickAvailableStartAccount
// (the host's answer per engine and model, `Avail`), choiceAccount (the port names the account id, the host adds the
// display name), refreshStalePreferred (the port lists the calls, the host checks staleness and refreshes),
// scheduledTargetLimit (the port answers `PinnedSame` / `PinnedInput`, the host pins that start), isEngineOn (`on`),
// creditsAvailable / resetCreditOffered (bools) and the option callbacks (values).
// Copied callees (README): Eng / Tier / StepPick / Step / Reason, tier_of with lower / contains_fold, tier_code,
// tier_models and pick_start_engine from bench/l3/startpick (hand/startpick.rs), unchanged.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { NoModel, Limit, ModelLimit }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eng { Codex, Claude, Grok, Agy, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier { Cheap, Mid, Strong }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepPick { Missing, Blocked, Open }
pub struct Step { pub engine: Eng, pub model: String }

// ---------------------------------------------------------------- copied: startpick (rolepick tier_of)
const CHEAP: i64 = 0;
const MID: i64 = 1;
const STRONG: i64 = 2;

fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

// t.toLowerCase().includes(pat), byte-wise on UTF-8 (a code point match is a byte match)
fn contains_fold(t: &str, pat: &str) -> bool {
    let (t, p) = (t.as_bytes(), pat.as_bytes());
    if p.len() > t.len() {
        return false;
    }
    let mut i: usize = 0;
    while i <= t.len() - p.len() {
        let mut j: usize = 0;
        while j < p.len() && lower(t[i + j]) == p[j] {
            j += 1;
        }
        if j == p.len() {
            return true;
        }
        i += 1;
    }
    false
}

fn tier_of(model: &str) -> i64 {
    let cheap: [&str; 8] = ["haiku", "luna", "mini", "flash", "fast", "terra", "small", "lite"];
    let strong: [&str; 5] = ["opus", "fable", "astra", "ultra", "max"];
    let mut k: usize = 0;
    while k < 8 {
        if contains_fold(model, cheap[k]) {
            return CHEAP;
        }
        k += 1;
    }
    k = 0;
    while k < 5 {
        if contains_fold(model, strong[k]) {
            return STRONG;
        }
        k += 1;
    }
    MID
}

// ---------------------------------------------------------------- copied: startpick (start-engine-pick.ts)
// The host passes the pickAccount answer of every line; the walk stops at the first open one and reads no later answer.
pub fn pick_start_engine(engine: Eng, order: &[Step], picks: &[StepPick], tried: &[Eng]) -> Option<usize> {
    let mut i: usize = 0;
    while i < order.len() && i < picks.len() {
        let e = order[i].engine;
        let seen = e == engine || tried.contains(&e) || order[..i].iter().any(|s| s.engine == e);
        if !seen && picks[i] == StepPick::Open {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn tier_code(tier: Tier) -> i64 {
    match tier {
        Tier::Cheap => CHEAP,
        Tier::Mid => MID,
        Tier::Strong => STRONG,
    }
}

pub fn tier_models<'a>(tier: Tier, default_model: &'a str, ids: &'a [String]) -> Vec<&'a str> {
    let want = tier_code(tier);
    let lead = tier_of(default_model) == want;
    let mut out: Vec<&str> = Vec::with_capacity(ids.len() + 1);
    if lead {
        out.push(default_model);
    }
    for id in ids {
        if tier_of(id) == want && !(lead && id == default_model) {
            out.push(id);
        }
    }
    out
}

// ---------------------------------------------------------------- host facts
// pickAvailableStartAccount's answer for one model of one engine (the host ran it over the candidates the port filtered).
pub struct Switched { pub from: Option<String>, pub reason: Reason, pub scope: Option<String> }
pub struct By { pub reason: Reason, pub scope: Option<String> }
pub struct Avail {
    pub model: String, pub found: bool, pub account: Option<String>, pub blocked: bool,
    pub switched: Option<Switched>, pub blocked_by: Option<By>, pub reset_at: Option<i64>,
}
// One startCandidates entry without `preferred` (the port sets it from its preferred account). `alone_*[r]`: the host's
// pickAvailableStartAccount over this candidate alone for avail row r is blocked (preferred / not preferred).
pub struct Cand {
    pub account: Option<String>, pub unusable: bool, pub metered: bool, pub credits: bool, pub credit_use: bool,
    pub reset_offered: bool, pub alone_pref: Vec<bool>, pub alone_other: Vec<bool>,
}
// Everything the host knows of one engine (index = Eng order).
pub struct EngineTry {
    pub on: bool, pub default_model: String, pub preferred: Option<String>, pub models: Vec<String>,
    pub avail: Vec<Avail>, pub cands: Vec<Cand>,
}
pub struct Input<'a> {
    pub engine: Eng, pub model: &'a str, pub effort: Option<&'a str>, pub account: Option<&'a str>, pub script: bool,
    pub tier: Option<Tier>, pub start_fallback: Option<bool>,
}
pub struct Target<'a> { pub engine: Option<Eng>, pub model: &'a str, pub effort: Option<&'a str>, pub account: Option<&'a str> }
pub struct Options<'a> {
    pub default_engine: Eng, pub schedule_engine: Option<Eng>, pub start_fallback: bool,
    pub order: &'a [Step], pub order_accounts: &'a [Option<String>], pub engines: &'a [EngineTry],
}

// ---------------------------------------------------------------- results
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Code { CreditUse, ResetCredit }
pub struct Remedy { pub engine: Eng, pub account: Option<String>, pub code: Code }
// `from` / `to`: None = no field, Some(None) = the engine login, Some(Some(id)) = an app account.
#[derive(Clone)]
pub struct Choice {
    pub engine: Eng, pub to_engine: Option<Eng>, pub to_model: Option<String>, pub from: Option<Option<String>>,
    pub to: Option<Option<String>>, pub reason: Reason, pub scope: Option<String>, pub all_blocked: bool, pub reset_at: Option<i64>,
}
pub struct Start {
    pub engine: Eng, pub model: String, pub effort: Option<String>, pub account: Option<String>, pub choice: Option<Choice>,
    pub remedies: Vec<Remedy>,
}
pub struct Refresh { pub engine: Eng, pub account: Option<String> }
pub enum Way { None, Auto(Start), PinnedSame, PinnedInput }
pub struct Picked { pub way: Way, pub refresh: Vec<Refresh> }

// ---------------------------------------------------------------- pickAutoStart
struct Base<'a> { engine: Eng, model: &'a str, effort: Option<&'a str>, account: Option<&'a str> }

// The blocked list as the end reads it: the first blocked start, earliestScheduleReset as a running minimum (ISO text
// order is ms order for years 0000-9999, KD-iso) and the remedies map in first-seen order.
struct Blocked { first: Option<Start>, all_known: bool, earliest: Option<i64>, remedies: Vec<Remedy> }

fn is_preferred(c: &Cand, preferred: Option<&str>) -> bool {
    match (&c.account, preferred) {
        (None, None) => true,
        (Some(a), Some(p)) => a == p,
        _ => false,
    }
}

fn kept(c: &Cand, preferred: Option<&str>, fixed: bool) -> bool {
    !c.unusable && (!fixed || is_preferred(c, preferred))
}

fn avail_row(rows: &[Avail], model: &str) -> Option<usize> {
    rows.iter().position(|r| r.model == model)
}

fn has_remedy(list: &[Remedy], account: &Option<String>, code: Code) -> bool {
    list.iter().any(|r| r.code == code && r.account == *account)
}

// addScheduleLimitRemedies (schedule-credit-stop.ts 68-83) over the kept candidates.
fn add_remedies(list: &mut Vec<Remedy>, engine: Eng, row: usize, e: &EngineTry, preferred: Option<&str>, fixed: bool) {
    if engine != Eng::Codex {
        return;
    }
    for c in &e.cands {
        if !kept(c, preferred, fixed) || c.unusable || c.metered {
            continue;
        }
        let credits = !has_remedy(list, &c.account, Code::CreditUse) && c.credits && !c.credit_use;
        let reset = !has_remedy(list, &c.account, Code::ResetCredit) && c.reset_offered;
        let alone = if is_preferred(c, preferred) { &c.alone_pref } else { &c.alone_other }.get(row).copied().unwrap_or(false);
        if (!credits && !reset) || !alone {
            continue;
        }
        if credits {
            list.push(Remedy { engine, account: c.account.clone(), code: Code::CreditUse });
        }
        if reset {
            list.push(Remedy { engine, account: c.account.clone(), code: Code::ResetCredit });
        }
    }
}

fn own(s: Option<&str>) -> Option<String> {
    s.map(str::to_string)
}

// pickEngine (schedules.ts 826-858). `step`: the recovery order line, None for the first engine.
fn pick_engine(opt: &Options, tier: Option<Tier>, same: Option<&Base>, base: &Base, engine: Eng, step: Option<usize>,
               blocked: &mut Blocked, refresh: &mut Vec<Refresh>) -> Option<Start> {
    let e = &opt.engines[engine as usize];
    if !e.on {
        return None;
    }
    let models: Vec<&str> = match tier {
        Some(t) => tier_models(t, &e.default_model, &e.models),
        None => vec![match step { Some(s) => opt.order[s].model.as_str(), None => base.model }],
    };
    if models.is_empty() {
        return None;
    }
    // fixed = tier ? undefined : step?.account
    let fixed: Option<&str> = match (tier, step) { (None, Some(s)) => opt.order_accounts[s].as_deref(), _ => None };
    let preferred: Option<&str> = if tier.is_some() || step.is_none() {
        match same { Some(s) if tier.is_none() => s.account, _ => e.preferred.as_deref() }
    } else if fixed == Some("default") {
        None
    } else {
        fixed
    };
    let fixed_set = fixed.is_some();
    let any_kept = e.cands.iter().any(|c| kept(c, preferred, fixed_set));
    let effort: Option<&str> = if tier.is_some() || step.is_some() { None } else { base.effort };
    let mut refresh_checked = false;
    for model in models {
        let row = match avail_row(&e.avail, model) { Some(r) => r, None => continue };
        let a = &e.avail[row];
        if !any_kept || !a.found {
            continue;
        }
        if !refresh_checked && !fixed_set {
            refresh_checked = true;
            refresh.push(Refresh { engine, account: own(preferred) });
        }
        let choice: Option<Choice> = if a.blocked {
            Some(Choice {
                engine, to_engine: None, to_model: None, from: if fixed_set { None } else { Some(own(preferred)) }, to: None,
                reason: a.blocked_by.as_ref().map_or(Reason::Limit, |b| b.reason),
                scope: a.blocked_by.as_ref().and_then(|b| b.scope.clone()), all_blocked: true, reset_at: a.reset_at,
            })
        } else if let Some(sw) = &a.switched {
            Some(Choice {
                engine, to_engine: None, to_model: None, from: Some(sw.from.clone()), to: Some(a.account.clone()),
                reason: sw.reason, scope: sw.scope.clone(), all_blocked: false, reset_at: None,
            })
        } else {
            None
        };
        let start = Start { engine, model: model.to_string(), effort: own(effort), account: a.account.clone(), choice, remedies: Vec::new() };
        if !a.blocked {
            return Some(start);
        }
        match a.reset_at {
            Some(t) => { if blocked.earliest.map_or(true, |m| t < m) { blocked.earliest = Some(t); } }
            None => blocked.all_known = false,
        }
        add_remedies(&mut blocked.remedies, engine, row, e, preferred, fixed_set);
        if blocked.first.is_none() {
            blocked.first = Some(start);
        }
    }
    None
}

fn pick_auto_start(input: &Input, same: Option<&Base>, opt: &Options, refresh: &mut Vec<Refresh>) -> Option<Start> {
    let input_base = Base { engine: input.engine, model: input.model, effort: input.effort, account: input.account };
    let base: &Base = same.unwrap_or(&input_base);
    let tier = input.tier;
    let first = match tier { Some(_) => opt.schedule_engine.unwrap_or(opt.default_engine), None => base.engine };
    let mut blocked = Blocked { first: None, all_known: true, earliest: None, remedies: Vec::new() };
    if let Some(primary) = pick_engine(opt, tier, same, base, first, None, &mut blocked, refresh) {
        return Some(primary);
    }
    let original: Option<Choice> = blocked.first.as_ref().and_then(|s| s.choice.clone());
    let original_blocked = original.as_ref().map_or(false, |c| c.all_blocked);
    if tier.is_some() || (original_blocked && input.start_fallback.unwrap_or(opt.start_fallback)) {
        // pickStartEngine with a lazy callback: ask for the next line, judge it, mark it missing when it gives nothing.
        let mut picks: Vec<StepPick> = vec![StepPick::Open; opt.order.len()];
        while let Some(i) = pick_start_engine(first, opt.order, &picks, &[]) {
            match pick_engine(opt, tier, same, base, opt.order[i].engine, Some(i), &mut blocked, refresh) {
                Some(mut next) => {
                    if let Some(o) = original.filter(|o| o.all_blocked) {
                        next.choice = Some(Choice {
                            engine: first, to_engine: Some(next.engine), to_model: Some(next.model.clone()), from: o.from,
                            to: Some(next.account.clone()), reason: o.reason, scope: o.scope, all_blocked: false, reset_at: None,
                        });
                    }
                    return Some(next);
                }
                None => picks[i] = StepPick::Missing,
            }
        }
    }
    let mut start = blocked.first?;
    if let Some(c) = start.choice.as_mut() {
        c.reset_at = if blocked.all_known { blocked.earliest } else { None };
    }
    start.remedies = blocked.remedies;
    Some(start)
}

// pickScheduleStart (schedules.ts 806-817).
pub fn pick_schedule_start(input: &Input, target: Option<&Target>, opt: &Options) -> Picked {
    let mut refresh: Vec<Refresh> = Vec::new();
    let same: Option<Base> = match target {
        Some(t) if !input.script => Some(Base { engine: t.engine.unwrap_or(Eng::Codex), model: t.model, effort: t.effort, account: t.account }),
        _ => None,
    };
    if input.account != Some("auto") {
        let way = if same.is_some() { Way::PinnedSame } else { Way::PinnedInput };
        return Picked { way, refresh };
    }
    let same = match same {
        None => {
            let way = match pick_auto_start(input, None, opt, &mut refresh) { Some(s) => Way::Auto(s), None => Way::None };
            return Picked { way, refresh };
        }
        Some(s) => s,
    };
    let usable = opt.engines[same.engine as usize].cands.iter().any(|c| is_preferred(c, same.account) && !c.unusable);
    let way = if usable {
        match pick_auto_start(input, Some(&same), opt, &mut refresh) { Some(s) => Way::Auto(s), None => Way::PinnedSame }
    } else {
        Way::PinnedSame
    };
    Picked { way, refresh }
}
