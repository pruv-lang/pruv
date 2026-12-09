// LMAP-VH hand Rust: Lair afb593333 src/logic/start-pick.ts (liveWindow .. selectStartAccount), src/logic/limit-scope.ts,
// src/logic/listed-model.ts (listedModel family tail, engineListedModel), src/logic/start-engine-pick.ts. Shape reference
// for root.pruv (same fns, same order). Host-side: Date.parse (ms in, ms out), creditsAvailable (a bool), the
// labelI18n default-named lookup (`named`), the pickAccount callback (one `StepPick` per order line).
// Copied callees (README): is_request_only / request_only_id / request_only_count and the evidence end of
// evidence_alive (bench/l3/limitmerge), tier_of with lower / contains_fold (bench/l3/rolepick), the exact + stored
// fallback half of listed_index (bench/l3/modelpick) walked over model records.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Ready, Checking, UsageLimit, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { NoModel, Limit, ModelLimit }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eng { Codex, Claude, Grok, Agy, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier { Cheap, Mid, Strong }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepPick { Missing, Blocked, Open }

pub struct Win {
    pub id: String,
    pub used: f64,
    pub minutes: Option<i64>,
    pub resets_at: Option<i64>,
    pub resets_given: bool,
    pub checked_at: Option<i64>,
    pub scope: Option<String>,
}
pub struct Model { pub id: String, pub label: String, pub named: Option<String>, pub efforts: Option<Vec<String>>, pub speeds: Option<Vec<String>> }
pub struct Cand {
    pub account: Option<String>,
    pub state: State,
    pub limit_resets_at: Option<i64>,
    pub windows: Vec<Win>,
    pub models: Option<Vec<Model>>,
    pub credits: bool,
    pub credit_use: bool,
    pub metered: bool,
    pub preferred: bool,
    pub unusable: bool,
}
pub struct Switched { pub from: Option<String>, pub reason: Reason, pub scope: Option<String>, pub credit: bool }
pub struct By { pub reason: Reason, pub scope: Option<String> }
pub struct Pick { pub account: Option<String>, pub switched: Option<Switched>, pub credit: bool, pub blocked: bool, pub reset_at: Option<i64>, pub blocked_by: Option<By> }
pub struct Step { pub engine: Eng, pub model: String }

// A block and its reset; `scope` is the index of the first full window (its scope text).
#[derive(Clone, Copy)]
struct Block { reason: Reason, scope: Option<usize>, reset_at: Option<i64> }
#[derive(Clone, Copy)]
struct Rated { excluded: bool, no_model: bool, block: Option<Block>, credit: bool, unknown: bool, max_used: f64 }

const LIMIT_STALE_MS: i64 = 30 * 60_000;
const FULL: f64 = 100.0;
// evidence minutes beyond this cannot change `checked + minutes * 60000 > now` for JS times (KD-minutes)
const MINUTES_CAP: i64 = 300_000_000_000;
// Date.parse range: the host never passes a time outside it
const DATE_MAX: i64 = 8_640_000_000_000_000;

// ---------------------------------------------------------------- copied: limitmerge
fn request_only_count() -> i64 {
    return 1;
}

fn request_only_id(k: i64) -> &'static str {
    if k == 0 {
        return "grok-free";
    }
    return "";
}

fn is_request_only(id: &str) -> bool {
    let mut k: i64 = 0;
    while k < request_only_count() {
        if id == request_only_id(k) {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// evidence_alive with the parse on the host: the end `checked + minutes * 60000` (None when either is unknown)
fn evidence_end(w: &Win) -> Option<i64> {
    let (Some(m), Some(checked)) = (w.minutes, w.checked_at) else { return None };
    if checked < -DATE_MAX || checked > DATE_MAX {
        return None;
    }
    Some(checked + m.clamp(-MINUTES_CAP, MINUTES_CAP) * 60_000)
}

fn evidence_alive(w: &Win, now: i64) -> bool {
    match evidence_end(w) {
        Some(end) => end > now,
        None => false,
    }
}

// isLimitedNow (limit-now.ts:47-54)
fn is_limited_now(c: &Cand, now: i64) -> bool {
    for w in &c.windows {
        if is_request_only(&w.id) && w.used >= FULL && evidence_alive(w, now) {
            return true;
        }
    }
    if c.state != State::UsageLimit {
        return false;
    }
    if let Some(resets) = c.limit_resets_at {
        return resets > now;
    }
    let mut any = false;
    for w in &c.windows {
        if is_request_only(&w.id) {
            if evidence_alive(w, now) {
                return true;
            }
            any = true;
        }
    }
    !any
}

// ---------------------------------------------------------------- copied: rolepick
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

// ---------------------------------------------------------------- limit-scope.ts
// `a.toLowerCase() === b.toLowerCase()` over ASCII (KD-case)
fn eq_fold(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < a.len() {
        if lower(a[i]) != lower(b[i]) {
            return false;
        }
        i += 1;
    }
    true
}

// end of `id` after `.replace(/\[[^\]]*\]$/, '')`: the first '[' after the last inner ']' when id ends in ']'
fn strip_end(id: &[u8]) -> usize {
    let n = id.len();
    if n == 0 || id[n - 1] != b']' {
        return n;
    }
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i + 1 < n {
        if id[i] == b']' {
            from = i + 1;
        }
        i += 1;
    }
    let mut j = from;
    while j + 1 < n {
        if id[j] == b'[' {
            return j;
        }
        j += 1;
    }
    n
}

fn id_matches(scope: &str, id: &str) -> bool {
    let b = id.as_bytes();
    eq_fold(&b[..strip_end(b)], scope.as_bytes())
}

// `label.toLowerCase().startsWith(scope.toLowerCase())`
fn label_starts(label: &str, scope: &str) -> bool {
    let (l, s) = (label.as_bytes(), scope.as_bytes());
    s.len() <= l.len() && eq_fold(&l[..s.len()], s)
}

pub fn scope_matches_model(scope: &str, id: &str, label: Option<&str>) -> bool {
    if id_matches(scope, id) {
        return true;
    }
    match label {
        Some(l) => label_starts(l, scope),
        None => false,
    }
}

// windowAppliesToModel with the model rate() builds: the listed entry's label (or its default-named name when the
// requested id is 'default'), else no label for 'default', else the requested label.
fn applies(w: &Win, model_id: Option<&str>, entry: Option<&Model>, model_label: Option<&str>) -> bool {
    let Some(scope) = w.scope.as_deref() else { return true };
    let Some(id) = model_id else { return false };
    if id_matches(scope, id) {
        return true;
    }
    match entry {
        Some(e) => match (id == "default", e.named.as_deref()) {
            (true, Some(name)) => label_starts(name, scope),
            _ => label_starts(&e.label, scope),
        },
        None => {
            if id == "default" {
                return false;
            }
            match model_label {
                Some(l) => label_starts(l, scope),
                None => false,
            }
        }
    }
}

// ---------------------------------------------------------------- listed-model.ts
fn exact_index(models: &[Model], id: &str) -> Option<usize> {
    let mut i: usize = 0;
    while i < models.len() {
        if models[i].id == id {
            return Some(i);
        }
        i += 1;
    }
    None
}

// `^claude-(opus|sonnet|haiku)-\d+(?:-\d+)*$`: the family word (0 opus, 1 sonnet, 2 haiku)
fn family(id: &str) -> Option<usize> {
    let b = id.as_bytes();
    if !b.starts_with(b"claude-") {
        return None;
    }
    let words: [&str; 3] = ["opus", "sonnet", "haiku"];
    let mut k: usize = 0;
    while k < 3 {
        let at = 7 + words[k].len();
        if b.len() > at && b[at] == b'-' && &b[7..at] == words[k].as_bytes() {
            // one or more digit runs joined by single '-'
            let mut i = at + 1;
            let mut run: usize = 0;
            while i < b.len() {
                if b[i].is_ascii_digit() {
                    run += 1;
                } else if b[i] == b'-' && run > 0 {
                    run = 0;
                } else {
                    return None;
                }
                i += 1;
            }
            return if run > 0 { Some(k) } else { None };
        }
        k += 1;
    }
    None
}

fn family_word(k: usize) -> &'static str {
    match k {
        0 => "opus",
        1 => "sonnet",
        _ => "haiku",
    }
}

fn listed_model(models: &[Model], id: &str) -> Option<usize> {
    if let Some(i) = exact_index(models, id) {
        return Some(i);
    }
    if id == "claude-sonnet-5-5" {
        if let Some(i) = exact_index(models, "sonnet") {
            return Some(i);
        }
    }
    match family(id) {
        Some(k) => exact_index(models, family_word(k)),
        None => None,
    }
}

// `/\[1m\]$/i`
fn ends_1m(b: &[u8]) -> bool {
    let n = b.len();
    n >= 4 && b[n - 4] == b'[' && b[n - 3] == b'1' && (b[n - 2] == b'm' || b[n - 2] == b'M') && b[n - 1] == b']'
}

pub fn engine_listed_model(claude: bool, models: &[Model], id: &str) -> Option<usize> {
    let found = listed_model(models, id);
    if found.is_some() || !claude || !ends_1m(id.as_bytes()) {
        return found;
    }
    listed_model(models, &id[..id.len() - 4])
}

// ---------------------------------------------------------------- start-pick.ts
fn live_window(w: &Win, now: i64) -> bool {
    if w.resets_given {
        return match w.resets_at {
            Some(resets) => resets > now,
            None => false,
        };
    }
    match w.checked_at {
        Some(checked) => checked >= -DATE_MAX && checked <= DATE_MAX && now - checked <= LIMIT_STALE_MS,
        None => false,
    }
}

fn has_value(list: &[String], want: &str) -> bool {
    for v in list {
        if v == want {
            return true;
        }
    }
    false
}

fn lacks_model(c: &Cand, model_id: Option<&str>, effort: Option<&str>, speed: Option<&str>, entry: Option<&Model>) -> bool {
    if model_id.is_none() || c.models.is_none() {
        return false;
    }
    let Some(e) = entry else { return true };
    if let (Some(want), Some(list)) = (effort, &e.efforts) {
        if !has_value(list, want) {
            return true;
        }
    }
    if let (Some(want), Some(list)) = (speed, &e.speeds) {
        if !has_value(list, want) {
            return true;
        }
    }
    false
}

// rate() and blockOf() for one candidate: one walk over the windows for the applied / full ones, then the account block.
fn rate(claude: bool, model_id: Option<&str>, model_label: Option<&str>, effort: Option<&str>, speed: Option<&str>,
        c: &Cand, credits_allowed: bool, now: i64) -> Rated {
    let mut entry: Option<&Model> = None;
    if let (Some(id), Some(models)) = (model_id, &c.models) {
        if let Some(k) = engine_listed_model(claude, models, id) {
            entry = Some(&models[k]);
        }
    }
    let mut applied: usize = 0;
    let mut max_used = f64::NEG_INFINITY;
    let mut first_full: Option<usize> = None;
    let mut full_scoped = true;
    let mut time: Option<i64> = None;
    let mut unknown_time = false;
    for (k, w) in c.windows.iter().enumerate() {
        if is_request_only(&w.id) || !applies(w, model_id, entry, model_label) || !live_window(w, now) {
            continue;
        }
        applied += 1;
        if w.used > max_used {
            max_used = w.used;
        }
        if w.used >= FULL {
            if first_full.is_none() {
                first_full = Some(k);
            }
            if w.scope.is_none() {
                full_scoped = false;
            }
            match w.resets_at {
                Some(resets) => time = Some(time.map_or(resets, |t| t.max(resets))),
                None => unknown_time = true,
            }
        }
    }
    let account_blocked = is_limited_now(c, now);
    let mut block: Option<Block> = None;
    if account_blocked || first_full.is_some() {
        if account_blocked {
            let mut pushed = false;
            if c.state == State::UsageLimit {
                if let Some(resets) = c.limit_resets_at {
                    if resets > now {
                        time = Some(time.map_or(resets, |t| t.max(resets)));
                        pushed = true;
                    }
                }
            }
            for w in &c.windows {
                if is_request_only(&w.id) && w.used >= FULL {
                    if let Some(end) = evidence_end(w) {
                        if end > now {
                            time = Some(time.map_or(end, |t| t.max(end)));
                            pushed = true;
                        }
                    }
                }
            }
            if !pushed {
                unknown_time = true;
            }
        }
        let scoped = !account_blocked && full_scoped;
        block = Some(Block {
            reason: if scoped { Reason::ModelLimit } else { Reason::Limit },
            scope: if scoped { first_full } else { None },
            reset_at: if unknown_time { None } else { time },
        });
    }
    let no_model = lacks_model(c, model_id, effort, speed, entry);
    Rated {
        excluded: c.unusable || no_model || (c.metered && !c.preferred),
        no_model,
        block,
        credit: block.is_some() && credits_allowed && c.credit_use && c.credits,
        unknown: block.is_none() && (c.state == State::Checking || applied == 0),
        max_used,
    }
}

fn account_of(c: &Cand) -> Option<String> {
    c.account.clone()
}

fn scope_of(c: &Cand, scope: Option<usize>) -> Option<String> {
    match scope {
        Some(k) => c.windows[k].scope.clone(),
        None => None,
    }
}

fn only_account(account: Option<String>) -> Pick {
    Pick { account, switched: None, credit: false, blocked: false, reset_at: None, blocked_by: None }
}

fn select(claude: bool, model_id: Option<&str>, model_label: Option<&str>, effort: Option<&str>, speed: Option<&str>,
          cands: &[Cand], check_single: bool, credits_allowed: bool, now: i64, require_available: bool) -> Option<Pick> {
    if !require_available && !check_single && cands.len() <= 1 {
        return Some(only_account(match cands.first() { Some(c) => account_of(c), None => None }));
    }
    let preferred = cands.iter().position(|c| c.preferred && (!require_available || !c.unusable));
    if let Some(p) = preferred {
        if cands[p].unusable {
            return Some(only_account(account_of(&cands[p])));
        }
    }
    // One walk instead of rate() + three sorted lists: only order[0] is read.
    let mut mine: Option<Rated> = None;
    let mut first: Option<Rated> = None;
    let mut best_room: Option<usize> = None;
    let mut best_max = f64::INFINITY;
    let mut first_credit: Option<usize> = None;
    let mut best_unknown: Option<usize> = None;
    let mut any_blocked = false;
    let mut all_known = true;
    let mut min_reset = i64::MAX;
    for (i, c) in cands.iter().enumerate() {
        let r = rate(claude, model_id, model_label, effort, speed, c, credits_allowed, now);
        if i == 0 {
            first = Some(r);
        }
        if !r.excluded {
            if let Some(b) = r.block {
                any_blocked = true;
                match b.reset_at {
                    Some(t) => min_reset = min_reset.min(t),
                    None => all_known = false,
                }
            }
        }
        if preferred == Some(i) {
            mine = Some(r);
        } else if !r.excluded {
            if r.block.is_some() {
                if r.credit && first_credit.is_none() {
                    first_credit = Some(i);
                }
            } else if r.unknown {
                // loginFirst: the engine login (no account) first, then input order
                let better = match best_unknown { None => true, Some(b) => c.account.is_none() && cands[b].account.is_some() };
                if better {
                    best_unknown = Some(i);
                }
            } else {
                // room desc (max used asc), then loginFirst
                let better = match best_room {
                    None => true,
                    Some(b) => r.max_used < best_max || (r.max_used == best_max && c.account.is_none() && cands[b].account.is_some()),
                };
                if better {
                    best_room = Some(i);
                    best_max = r.max_used;
                }
            }
        }
    }
    if let (Some(p), Some(m)) = (preferred, mine) {
        if !m.no_model && m.block.is_none() {
            return Some(only_account(account_of(&cands[p])));
        }
    }
    let mine_credit = match mine { Some(m) => m.credit && !m.no_model, None => false };
    let mut chosen: Option<usize> = best_room;
    let mut on_credit = false;
    if chosen.is_none() && !mine_credit {
        if first_credit.is_some() {
            chosen = first_credit;
            on_credit = true;
        } else {
            chosen = best_unknown;
        }
    }
    let Some(i) = chosen else {
        if mine_credit {
            return Some(only_account(account_of(&cands[preferred.unwrap()])));
        }
        // blockedResult(rated, mine ?? rated[0])
        let (fallback, at) = match (mine, preferred) { (Some(m), Some(p)) => (Some(m), p), _ => (first, 0) };
        let account = match cands.get(at) { Some(c) => account_of(c), None => None };
        if !any_blocked {
            return if require_available { None } else { Some(only_account(account)) };
        }
        let blocked_by = match fallback {
            Some(Rated { block: Some(b), .. }) => Some(By { reason: b.reason, scope: scope_of(&cands[at], b.scope) }),
            _ => None,
        };
        return Some(Pick { account, switched: None, credit: false, blocked: true, reset_at: if all_known { Some(min_reset) } else { None }, blocked_by });
    };
    let account = account_of(&cands[i]);
    let (Some(p), Some(m)) = (preferred, mine) else {
        return Some(Pick { account, switched: None, credit: on_credit, blocked: false, reset_at: None, blocked_by: None });
    };
    let (reason, scope) = match m.block {
        Some(b) if !m.no_model => (b.reason, scope_of(&cands[p], b.scope)),
        _ => (Reason::NoModel, None),
    };
    Some(Pick {
        account,
        switched: Some(Switched { from: account_of(&cands[p]), reason, scope, credit: on_credit }),
        credit: false,
        blocked: false,
        reset_at: None,
        blocked_by: None,
    })
}

pub fn pick_start_account(claude: bool, model_id: Option<&str>, model_label: Option<&str>, effort: Option<&str>, speed: Option<&str>,
                          cands: &[Cand], check_single: bool, credits_allowed: bool, now: i64) -> Pick {
    match select(claude, model_id, model_label, effort, speed, cands, check_single, credits_allowed, now, false) {
        Some(p) => p,
        None => only_account(None),
    }
}

pub fn pick_available_start_account(claude: bool, model_id: Option<&str>, model_label: Option<&str>, effort: Option<&str>,
                                    speed: Option<&str>, cands: &[Cand], credits_allowed: bool, now: i64) -> Option<Pick> {
    select(claude, model_id, model_label, effort, speed, cands, false, credits_allowed, now, true)
}

// ---------------------------------------------------------------- start-engine-pick.ts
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

pub fn pick_tier_model<'a>(tier: Tier, default_model: &'a str, ids: &'a [String]) -> Option<&'a str> {
    let want = tier_code(tier);
    if tier_of(default_model) == want {
        return Some(default_model);
    }
    for id in ids {
        if tier_of(id) == want {
            return Some(id);
        }
    }
    None
}
