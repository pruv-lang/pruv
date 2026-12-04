// LMAP-DP hand Rust (written first): Lair 2b94c19e src/backend/ai-targets-input.ts, the pure half: targetEngineIds,
// enginesWithModel and the verdicts of aiTargetEngines (metered, limitsApplicable of the default and each extra
// account, removed -> state / available / ready override). `retired_index` and the engine code numbering are copied
// unchanged from bench/l3/mcpusable (LMAP-CB). The record assembly, ENGINE_LABELS and the host callbacks (policyOf,
// modelAllowOf, modelsSourceOf, loginName, readsLimits, authKind) stay on the host, which passes their answers in.
// Codes: engine = the ENGINE_IDS position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7,
// copilot 8, cursor 9); account / auth kind = 0 anything else or absent, 1 'api-key', 2 'bedrock'.
// Default account flag bits: 1 metered, 2 limitsApplicable, 4 removed (state 'removed', available false),
// 8 policy.ready forced false (readyReason 'engine-login-removed'). README.md has the rows.
#![allow(dead_code)]

const RETIRED: usize = 0;
const KIND_API_KEY: i64 = 1;
const KIND_BEDROCK: i64 = 2;

// ---------------------------------------------------------------- engines.ts isRetiredEngine (copied from LMAP-CB)
// the RETIRED_ENGINE_IDS position of value, -1 when not retired (isRetiredEngine is `retired_index(..) >= 0`)
pub fn retired_index(is_string: bool, value: &str) -> i64 {
    // the table holds the RetiredEngineId placeholder 'none' and the walk covers the first RETIRED (0) entries
    let names: [&str; 1] = ["none"];
    if !is_string {
        return -1;
    }
    let mut k = 0;
    while k < RETIRED {
        if value == names[k] {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- targetEngineIds
// enabled: the EngineEnabled record as 10 flags in ENGINE_IDS order. Result: the enabled, not retired engine codes.
pub fn target_engine_ids(enabled: &[i64]) -> Vec<i64> {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    let mut out: Vec<i64> = Vec::new();
    let mut k = 0;
    while k < 10 {
        if retired_index(true, names[k]) < 0 && enabled[k] != 0 {
            out.push(k as i64);
        }
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- enginesWithModel
// model_ids[i] is an engine model id (views[e].models) owned by engine model_engine[i]; account_model_ids[i] an account
// model id (views[e].accounts[..].models) owned by account_model_engine[i]. Result: the target engines (ENGINE_IDS
// order) that have `model` in either list. One walk per list, one compare per item, skipped once that engine is found.
pub fn engines_with_model(enabled: &[i64], model: &str, model_ids: &[String], model_engine: &[i64],
                          account_model_ids: &[String], account_model_engine: &[i64]) -> Vec<i64> {
    let targets = target_engine_ids(enabled);
    let mut want: [bool; 10] = [false; 10];
    let mut q = 0;
    while q < targets.len() {
        want[targets[q] as usize] = true;
        q += 1;
    }
    let mut found: [bool; 10] = [false; 10];
    let mut i = 0;
    while i < model_ids.len() {
        let e = model_engine[i] as usize;
        if want[e] && !found[e] && model_ids[i] == model {
            found[e] = true;
        }
        i += 1;
    }
    let mut j = 0;
    while j < account_model_ids.len() {
        let e = account_model_engine[j] as usize;
        if want[e] && !found[e] && account_model_ids[j] == model {
            found[e] = true;
        }
        j += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    let mut k = 0;
    while k < 10 {
        if found[k] {
            out.push(k as i64);
        }
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- aiTargetEngines: the default account
// account_kind: view.account?.kind; limits_on: deps.readsLimits(id); removed: deps.engineLogins?.[id]?.removed === true
pub fn default_account_flags(account_kind: i64, limits_on: i64, removed: i64) -> i64 {
    let metered = account_kind == KIND_API_KEY || account_kind == KIND_BEDROCK;
    let mut f: i64 = 0;
    if metered {
        f += 1;
    }
    if limits_on != 0 && !metered && removed == 0 {
        f += 2;
    }
    if removed != 0 {
        f += 4 + 8;
    }
    f
}

// ---------------------------------------------------------------- aiTargetEngines: the extra accounts
// account i: provider[i] (account.provider set), provider_invalid[i] (account.providerInvalid), auth_kind[i]
// (deps.authKind(account.id)). Result: limitsApplicable per account, 0 / 1.
pub fn extra_limits_applicable(limits_on: i64, provider: &[i64], provider_invalid: &[i64], auth_kind: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out.reserve(provider.len());
    let mut i = 0;
    while i < provider.len() {
        let a = auth_kind[i];
        if limits_on != 0 && provider[i] == 0 && provider_invalid[i] == 0 && a != KIND_API_KEY && a != KIND_BEDROCK {
            out.push(1);
        } else {
            out.push(0);
        }
        i += 1;
    }
    out
}
