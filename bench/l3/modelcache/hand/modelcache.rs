// LMAP-DY hand Rust (written first): Lair b64726c5 src/backend/engine-model-cache.ts, the decisions of `modelKey`,
// `readSaved`, `createEngineModelCache` (`remember`'s same-list test, `load`, `forgetAccount`, `aiSource`). The host keeps
// the saved rows and the showing-saved set and does the store writes; these fns take the key lists (in the Map / Set
// order) and return plans (README.md "Entries").
#![allow(dead_code)]
use std::collections::HashSet;

// a known account id (the set holds owned copies, the part is a borrowed cut of the key)
fn known_id(ids: &HashSet<String>, part: &str) -> bool {
    ids.contains(part)
}

// the account part of a key is this account id
fn same_account(part: &str, account: &str) -> bool {
    part == account
}

// load plan codes
pub fn plan_remove() -> i64 { 0 }
pub fn plan_keep() -> i64 { 1 }
pub fn plan_skip() -> i64 { 2 }

// EngineModelsSource codes
pub fn source_reported() -> i64 { 0 }
pub fn source_saved() -> i64 { 1 }
pub fn source_fallback() -> i64 { 2 }

// modelKey: `${engine}:${accountId}`, the engine id when the account is missing or empty
pub fn model_key(engine: &str, account: Option<&str>) -> String {
    match account {
        Some(a) if !a.is_empty() => {
            let mut out = String::with_capacity(engine.len() + 1 + a.len());
            out.push_str(engine);
            out.push(':');
            out.push_str(a);
            out
        }
        _ => engine.to_owned(),
    }
}

// the byte after the first ':' of a key (its account part starts there), or -1
pub fn account_start(key: &str) -> i64 {
    let b = key.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b':' {
            return i as i64 + 1;
        }
        i += 1;
    }
    -1
}

// readSaved's accept test: a non-empty model list whose every model has a text id and a text label
pub fn row_ok(n_models: i64, id_text: &[i64], label_text: &[i64]) -> bool {
    if n_models <= 0 {
        return false;
    }
    let mut i = 0;
    while i < n_models as usize {
        if id_text[i] != 1 || label_text[i] != 1 {
            return false;
        }
        i += 1;
    }
    true
}

// one stored key of load: remove (an account part that is not a known id), keep (the row is accepted) or skip
fn key_plan(key: &str, ok: i64, ids: &HashSet<String>) -> i64 {
    let at = account_start(key);
    if at >= 0 && !known_id(ids, &key[at as usize..]) {
        return plan_remove();
    }
    if ok == 1 {
        return plan_keep();
    }
    plan_skip()
}

// load: per stored key, remove (an account part that is not a known account), keep (readSaved accepts the row) or skip
pub fn load_plan(keys: &[String], row_ok: &[i64], known: &[String]) -> Vec<i64> {
    let mut ids: HashSet<String> = HashSet::new();
    let mut a = 0;
    while a < known.len() {
        ids.insert(known[a].to_owned());
        a += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    out.reserve(keys.len());
    let mut k = 0;
    while k < keys.len() {
        out.push(key_plan(&keys[k], row_ok[k], &ids));
        k += 1;
    }
    out
}

// a key whose account part (after the first ':') is the account id
fn of_account(key: &str, account: &str) -> bool {
    let at = account_start(key);
    at >= 0 && same_account(&key[at as usize..], account)
}

// forgetAccount: the indices of the keys whose account part is the account id
pub fn forget_plan(keys: &[String], account: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < keys.len() {
        if of_account(&keys[k], account) {
            out.push(k as i64);
        }
        k += 1;
    }
    out
}

// remember's skip test: the stored list and the new list serialize to the same JSON text
pub fn same_list(before: &str, after: &str) -> bool {
    before == after
}

// a showing key of this engine's added account: `${engine}:` then the account id
fn engine_account(key: &str, engine: &str) -> bool {
    key.len() > engine.len() && key.starts_with(engine) && key.as_bytes()[engine.len()] == b':'
}

// the account part of an engine's showing key, an owned copy
fn engine_part(key: &str, engine: &str) -> String {
    key[engine.len() + 1..].to_owned()
}

// aiSource's modelsSource: fallback without a state list, saved when the engine key shows the saved list, else reported
pub fn ai_source(engine: &str, models_len: i64, showing: &[String]) -> i64 {
    if models_len <= 0 {
        return source_fallback();
    }
    let mut k = 0;
    while k < showing.len() {
        if showing[k] == engine {
            return source_saved();
        }
        k += 1;
    }
    source_reported()
}

// aiSource's savedAccounts: the account parts of this engine's showing keys, in the set's order
pub fn saved_accounts(engine: &str, showing: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < showing.len() {
        if engine_account(&showing[k], engine) {
            out.push(engine_part(&showing[k], engine));
        }
        k += 1;
    }
    out
}
