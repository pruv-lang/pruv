// LMAP-FC hand Rust (written first): Lair 67a8cfa4 src/backend/requests/session-model.ts, the decision half of
// speedsOf / keepSpeed / explicitSpeed / assertTemporaryEngine / setSessionModel / setSessionEffort / setSessionSpeed.
// `is_acp_engine` is copied unchanged from bench/l3/engblock (LMAP-DU). The deps (assertEngineOn, assertPickable,
// accountEngine, assertEngineLogin, keepEffort, explicitEffort, engineOf, assistantMode), the model lists, the session
// writes, save / snapshot and the WireError texts stay on the host, which passes the dep answers in and writes the
// fields from the returned codes. README.md has the code tables.
// Codes: engine = ENGINE_IDS position (codex 0 .. cursor 9), -1 undefined. kind: 0 undefined, 1 null, 2 string.
// Effort answer kind: 0 null, 1 string, 2 refused (the dep threw). Account source: 0 undefined, 1 the request's
// text, 2 the session's account (present flag + text). Refusal: 0 none, 1 engine off, 2 temporary ACP, 3 temporary
// grok, 4 not pickable, 5 account not found, 6 engine login removed, 7 effort refused.
#![allow(dead_code)]

const CODEX: i64 = 0;
const GROK: i64 = 3;
const K_UNDEF: i64 = 0;
const K_NULL: i64 = 1;
const K_TEXT: i64 = 2;
const E_TEXT: i64 = 1;
const E_REFUSED: i64 = 2;

// ---------------------------------------------------------------- engines.ts isAcpEngine (copied from LMAP-DU)
pub fn is_acp_engine(engine: i64) -> bool {
    let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];
    let mut k = 0;
    while k < 6 {
        if engine == codes[k] {
            return true;
        }
        k += 1;
    }
    false
}

// `engine ?? 'codex'`
fn eng_or_codex(engine: i64) -> i64 {
    if engine >= 0 { engine } else { CODEX }
}

// JS truthiness of an optional string
fn truthy(present: i64, s: &str) -> bool {
    present != 0 && !s.is_empty()
}

// ---------------------------------------------------------------- speedsOf (41)
// `account ? lists.accountModels(account) : lists.engineModels(engine)`: true = the account's own list
pub fn account_list(present: i64, account: &str) -> bool {
    truthy(present, account)
}

// `models?.find(item => item.id === model)`: the first model index, -1 undefined (no list = empty column)
pub fn speeds_of(models: &[String], model: &str) -> i64 {
    let mut i = 0;
    while i < models.len() {
        if models[i] == model {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// ---------------------------------------------------------------- keepSpeed (47)
// the kept speed as its index in ids[start..end] (the model's region), -1 = null
fn keep_speed(ids: &[String], start: i64, end: i64, kind: i64, speed: &str) -> i64 {
    if kind != K_TEXT || speed.is_empty() || start < 0 || start > end || end > ids.len() as i64 {
        return -1;
    }
    let mut k = start as usize;
    while k < end as usize {
        if ids[k] == speed {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- explicitSpeed (52)
// -2 = refused (speedUnsupported)
fn explicit_speed(ids: &[String], start: i64, end: i64, kind: i64, speed: &str) -> i64 {
    let kept = keep_speed(ids, start, end, kind, speed);
    if kind == K_TEXT && kept < 0 {
        return -2;
    }
    kept
}

// keepSpeed (explicit 0) / explicitSpeed (explicit 1) over one model's speed list
pub fn speed_pick(explicit: i64, kind: i64, speeds: &[String], speed: &str) -> i64 {
    if explicit != 0 {
        explicit_speed(speeds, 0, speeds.len() as i64, kind, speed)
    } else {
        keep_speed(speeds, 0, speeds.len() as i64, kind, speed)
    }
}

// ---------------------------------------------------------------- assertTemporaryEngine (59)
// 0 ok, 2 temporaryAcp, 3 temporaryGrok
pub fn temporary_engine(temporary: i64, engine: i64) -> i64 {
    if temporary != 0 && is_acp_engine(engine) {
        return 2;
    }
    if temporary != 0 && engine == GROK {
        return 3;
    }
    0
}

// ---------------------------------------------------------------- setSessionModel (65)
// line 71: whose account the request ends on
fn account_source(req_engine: i64, sess_engine: i64, req_acct_kind: i64) -> i64 {
    let engine = if req_engine >= 0 { req_engine } else { sess_engine };
    if req_acct_kind != K_UNDEF {
        if req_acct_kind == K_TEXT { 1 } else { 0 }
    } else if engine != sess_engine {
        0
    } else {
        2
    }
}

// `if (account)` on the resolved account
fn account_truthy(src: i64, req_acct: &str, sess_has_acct: i64, sess_acct: &str) -> bool {
    if src == 1 {
        !req_acct.is_empty()
    } else if src == 2 {
        truthy(sess_has_acct, sess_acct)
    } else {
        false
    }
}

// `account === session.account`
fn same_account(src: i64, req_acct: &str, sess_has_acct: i64, sess_acct: &str) -> bool {
    if src == 1 {
        sess_has_acct != 0 && sess_acct == req_acct
    } else if src == 2 {
        true
    } else {
        sess_has_acct == 0
    }
}

// What the host asks before model_change: [account source, effort dep (0 keepEffort, 1 explicitEffort)]. The host
// calls assertPickable / accountEngine / assertEngineLogin / the effort dep / the speed list with that account.
pub fn model_plan(req_engine: i64, sess_engine: i64, req_acct_kind: i64, req_effort_kind: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(2);
    out.push(account_source(req_engine, sess_engine, req_acct_kind));
    out.push(if req_effort_kind != K_UNDEF { 1 } else { 0 });
    out
}

// The model columns: `models` ids, `mstart` / `mend` each model's region of `speed_ids` (equal lengths, the host's
// lists). [refusal, changed, effort set (1) / delete (0), speed index / -1 delete, engine set / -1, assistant-mode engine / -1,
//  account source written (0 delete)]
pub fn model_change(req_engine: i64, sess_engine: i64, temporary: i64, engine_on: i64, req_acct_kind: i64, req_acct: &str,
                    sess_has_acct: i64, sess_acct: &str, pickable: i64, acct_engine: i64, run_as: i64, login_ok: i64,
                    req_effort_kind: i64, eff_kind: i64, eff: &str, sess_has_eff: i64, sess_eff: &str, req_model: &str,
                    sess_model: &str, models: &[String], mstart: &[i64], mend: &[i64], speed_ids: &[String],
                    sess_has_speed: i64, sess_speed: &str, settings_assistant: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(7);
    let engine = if req_engine >= 0 { req_engine } else { sess_engine };
    let target = eng_or_codex(engine);
    let mut refusal = 0;
    if req_engine >= 0 && req_engine != eng_or_codex(sess_engine) && engine_on == 0 {
        refusal = 1;
    }
    if refusal == 0 {
        refusal = temporary_engine(temporary, target);
    }
    let src = account_source(req_engine, sess_engine, req_acct_kind);
    let acct_truthy = account_truthy(src, req_acct, sess_has_acct, sess_acct);
    if refusal == 0 {
        if acct_truthy {
            if pickable == 0 {
                refusal = 4;
            } else if acct_engine != target {
                refusal = 5;
            }
        } else if run_as == 0 && (engine != sess_engine || req_acct_kind == K_NULL) && login_ok == 0 {
            refusal = 6;
        }
    }
    if refusal == 0 && eff_kind == E_REFUSED {
        refusal = 7;
    }
    if refusal != 0 {
        out.push(refusal);
        out.push(0);
        out.push(0);
        out.push(-1);
        out.push(-1);
        out.push(-1);
        out.push(0);
        return out;
    }
    let m = speeds_of(models, req_model);
    let start = if m >= 0 { mstart[m as usize] } else { 0 };
    let end = if m >= 0 { mend[m as usize] } else { 0 };
    let speed = keep_speed(speed_ids, start, end, if sess_has_speed != 0 { K_TEXT } else { K_UNDEF }, sess_speed);
    let same_acct = same_account(src, req_acct, sess_has_acct, sess_acct);
    let same_eff = if eff_kind == E_TEXT { sess_has_eff != 0 && sess_eff == eff } else { sess_has_eff == 0 };
    let same_speed = speed >= 0 || sess_has_speed == 0;
    if sess_model == req_model && engine == sess_engine && same_acct && same_eff && same_speed {
        out.push(0);
        out.push(0);
        out.push(0);
        out.push(-1);
        out.push(-1);
        out.push(-1);
        out.push(0);
        return out;
    }
    out.push(0);
    out.push(1);
    out.push(if eff_kind == E_TEXT && !eff.is_empty() { 1 } else { 0 });
    out.push(speed);
    out.push(engine);
    out.push(if settings_assistant != 0 { target } else { -1 });
    out.push(if acct_truthy { src } else { 0 });
    out
}

// ---------------------------------------------------------------- setSessionEffort (110)
// 0 no change, 1 set to the keepEffort answer, 2 delete, 3 refused (effortUnsupported). The answer is read only when
// engineOf(session) is defined (has_engine), as the TS calls keepEffort only then.
pub fn effort_change(has_engine: i64, req_has: i64, req_effort: &str, ans_has: i64, ans: &str, sess_has: i64,
                     sess_effort: &str) -> i64 {
    let set = has_engine != 0 && ans_has != 0;
    if truthy(req_has, req_effort) && !(set && !ans.is_empty()) {
        return 3;
    }
    let same = if set { sess_has != 0 && sess_effort == ans } else { sess_has == 0 };
    if same {
        return 0;
    }
    if set && !ans.is_empty() { 1 } else { 2 }
}

// ---------------------------------------------------------------- setSessionSpeed (125)
// -3 refused (speedUnsupported), -2 no change, -1 delete, k set to speed_ids[k] (the requested text)
pub fn speed_change(has_engine: i64, req_kind: i64, req_speed: &str, sess_model: &str, models: &[String], mstart: &[i64],
                    mend: &[i64], speed_ids: &[String], sess_has: i64, sess_speed: &str) -> i64 {
    if req_kind != K_NULL && has_engine == 0 {
        return -3;
    }
    let mut speed = -1;
    if has_engine != 0 {
        let m = speeds_of(models, sess_model);
        let start = if m >= 0 { mstart[m as usize] } else { 0 };
        let end = if m >= 0 { mend[m as usize] } else { 0 };
        speed = explicit_speed(speed_ids, start, end, req_kind, req_speed);
        if speed == -2 {
            return -3;
        }
    }
    let same = if speed >= 0 { sess_has != 0 && sess_speed == req_speed } else { sess_has == 0 };
    if same {
        return -2;
    }
    speed
}
