// LMAP-DP, re-pinned and re-shaped by LMAP-AAP (hand Rust written first): Lair dc75b4738
// src/backend/ai-targets-input.ts, the pure half: targetEngineIds, hasDelegableExtraAccount, enginesWithModel and the
// verdicts of aiTargetEngines (metered, limitsApplicable of the default and each extra account, removed -> state /
// available / ready override). `engine_id`, `retired_position` and `retired_index` are copied unchanged from
// bench/l3/threadslot (LMAP-AAF). The record assembly, ENGINE_LABELS and the host callbacks (policyOf, modelAllowOf,
// modelsSourceOf, loginName, readsLimits, authKind) stay on the host, which passes their answers in. README.md has
// the rows.
#![allow(dead_code)]

// ENGINE_IDS, in its order
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }

// an account / auth kind string: 'api-key', 'bedrock', any other string (absent is None)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthKind { ApiKey, Bedrock, Other }

// EngineEnabled, one field per engine in ENGINE_IDS order
#[derive(Clone, Copy)]
pub struct EngineEnabled {
    pub codex: bool,
    pub claude: bool,
    pub agy: bool,
    pub grok: bool,
    pub opencode: bool,
    pub kiro: bool,
    pub qwen: bool,
    pub gemini: bool,
    pub copilot: bool,
    pub cursor: bool,
}

// one model id of an engine's model list, or of one of its accounts' model lists
pub struct ModelRow {
    pub id: String,
    pub engine: Engine,
}

// Pick<EngineAccount, 'engine'>
pub struct AccountOwner {
    pub engine: Engine,
}

// the default account's verdicts: metered, limitsApplicable, removed (state 'removed', available false),
// ready_off = policy.ready forced false (readyReason 'engine-login-removed')
pub struct DefaultVerdict {
    pub metered: bool,
    pub limits_applicable: bool,
    pub removed: bool,
    pub ready_off: bool,
}

// an extra account: account.provider set, account.providerInvalid, deps.authKind(account.id)
pub struct ExtraAccount {
    pub provider: bool,
    pub provider_invalid: bool,
    pub auth: Option<AuthKind>,
}

// ---------------------------------------------------------------- contracts.ts tables
fn engine_id(e: Engine) -> &'static str {
    match e {
        Engine::Codex => "codex",
        Engine::Claude => "claude",
        Engine::Agy => "agy",
        Engine::Grok => "grok",
        Engine::Opencode => "opencode",
        Engine::Kiro => "kiro",
        Engine::Qwen => "qwen",
        Engine::Gemini => "gemini",
        Engine::Copilot => "copilot",
        Engine::Cursor => "cursor",
    }
}

// ---------------------------------------------------------------- engines.ts isRetiredEngine
// the RETIRED_ENGINE_IDS position of value (the list is empty today; the walk stays)
fn retired_position(value: &str) -> Option<usize> {
    let names: [&str; 0] = [""; 0];
    let mut k: usize = 0;
    while k < names.len() {
        if value == names[k] {
            return Some(k);
        }
        k += 1;
    }
    None
}

// isRetiredEngine(id); None = `id` is not a string
pub fn retired_index(id: &Option<String>) -> Option<usize> {
    match id {
        Some(value) => retired_position(value),
        None => None,
    }
}

// ---------------------------------------------------------------- the ENGINE_IDS walk
pub fn engine_at(k: usize) -> Engine {
    if k == 0 { return Engine::Codex; }
    if k == 1 { return Engine::Claude; }
    if k == 2 { return Engine::Agy; }
    if k == 3 { return Engine::Grok; }
    if k == 4 { return Engine::Opencode; }
    if k == 5 { return Engine::Kiro; }
    if k == 6 { return Engine::Qwen; }
    if k == 7 { return Engine::Gemini; }
    if k == 8 { return Engine::Copilot; }
    Engine::Cursor
}

pub fn engine_pos(e: Engine) -> usize {
    match e {
        Engine::Codex => 0,
        Engine::Claude => 1,
        Engine::Agy => 2,
        Engine::Grok => 3,
        Engine::Opencode => 4,
        Engine::Kiro => 5,
        Engine::Qwen => 6,
        Engine::Gemini => 7,
        Engine::Copilot => 8,
        Engine::Cursor => 9,
    }
}

// enabled[id]
pub fn enabled_at(enabled: EngineEnabled, e: Engine) -> bool {
    match e {
        Engine::Codex => enabled.codex,
        Engine::Claude => enabled.claude,
        Engine::Agy => enabled.agy,
        Engine::Grok => enabled.grok,
        Engine::Opencode => enabled.opencode,
        Engine::Kiro => enabled.kiro,
        Engine::Qwen => enabled.qwen,
        Engine::Gemini => enabled.gemini,
        Engine::Copilot => enabled.copilot,
        Engine::Cursor => enabled.cursor,
    }
}

// ---------------------------------------------------------------- targetEngineIds
// the enabled, not retired engines in ENGINE_IDS order
pub fn target_engine_ids(enabled: EngineEnabled) -> Vec<Engine> {
    let mut out: Vec<Engine> = Vec::new();
    let mut k: usize = 0;
    while k < 10 {
        let e = engine_at(k);
        let id = engine_id(e);
        if retired_position(id).is_none() && enabled_at(enabled, e) {
            out.push(e);
        }
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- hasDelegableExtraAccount
// some account belongs to a target engine
pub fn has_delegable_extra_account(enabled: EngineEnabled, accounts: &[AccountOwner]) -> bool {
    let targets = target_engine_ids(enabled);
    let mut want: [bool; 10] = [false; 10];
    let mut q: usize = 0;
    while q < targets.len() {
        want[engine_pos(targets[q])] = true;
        q += 1;
    }
    let mut i: usize = 0;
    while i < accounts.len() {
        if want[engine_pos(accounts[i].engine)] {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- enginesWithModel
// `rows` the model ids of every engine's model list, `account_rows` those of every account's list. Result: the target
// engines (ENGINE_IDS order) that have `model` in either. One walk per list, one compare per row, skipped once that
// engine is found.
pub fn engines_with_model(enabled: EngineEnabled, model: &str, rows: &[ModelRow], account_rows: &[ModelRow]) -> Vec<Engine> {
    let targets = target_engine_ids(enabled);
    let mut want: [bool; 10] = [false; 10];
    let mut q: usize = 0;
    while q < targets.len() {
        want[engine_pos(targets[q])] = true;
        q += 1;
    }
    let mut found: [bool; 10] = [false; 10];
    let mut i: usize = 0;
    while i < rows.len() {
        let row = &rows[i];
        let e = engine_pos(row.engine);
        if want[e] && !found[e] && row.id == model {
            found[e] = true;
        }
        i += 1;
    }
    let mut j: usize = 0;
    while j < account_rows.len() {
        let row = &account_rows[j];
        let e = engine_pos(row.engine);
        if want[e] && !found[e] && row.id == model {
            found[e] = true;
        }
        j += 1;
    }
    let mut out: Vec<Engine> = Vec::new();
    let mut k: usize = 0;
    while k < 10 {
        if found[k] {
            out.push(engine_at(k));
        }
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- aiTargetEngines: the metered kinds
// kind === 'api-key' || kind === 'bedrock'
pub fn is_metered(kind: Option<AuthKind>) -> bool {
    match kind {
        Some(k) => k != AuthKind::Other,
        None => false,
    }
}

// ---------------------------------------------------------------- aiTargetEngines: the default account
// kind: view.account?.kind; limits_on: deps.readsLimits(id); removed: deps.engineLogins?.[id]?.removed === true
pub fn default_account(kind: Option<AuthKind>, limits_on: bool, removed: bool) -> DefaultVerdict {
    let metered = is_metered(kind);
    DefaultVerdict { metered, limits_applicable: limits_on && !metered && !removed, removed, ready_off: removed }
}

// ---------------------------------------------------------------- aiTargetEngines: the extra accounts
// limitsApplicable per account
pub fn extra_limits_applicable(limits_on: bool, accounts: &[ExtraAccount]) -> Vec<bool> {
    let mut out: Vec<bool> = Vec::with_capacity(accounts.len());
    let mut i: usize = 0;
    while i < accounts.len() {
        let a = &accounts[i];
        out.push(limits_on && !a.provider && !a.provider_invalid && !is_metered(a.auth));
        i += 1;
    }
    out
}
