// LMAP-FC hand Rust (written first; re-shaped by LMAP-AAS): Lair dc75b4738 src/backend/requests/session-model.ts, the decision
// half of speedsOf / keepSpeed / explicitSpeed / assertTemporaryEngine / setSessionModel / setSessionEffort /
// setSessionSpeed. `Engine` is the enum of bench/l3/threadslot and `is_acp_engine` is copied unchanged from
// bench/l3/dqpreds. The deps (assertEngineOn, assertPickable, accountEngine, assertEngineLogin, keepEffort,
// explicitEffort, engineOf, assistantMode), the model lists, the session writes, save / snapshot and the WireError texts
// stay on the host, which passes the dep answers in and writes the fields the result names.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// a `string | null | undefined` request field
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Given { Absent, Null, Text(String) }
// what keepEffort / explicitEffort answered; Refused: the dep threw
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EffortAnswer { Null, Text(String), Refused }
// whose account text the request ends on
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountSource { Request, Session }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EffortDep { Keep, Explicit }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TempRefusal { Acp, Grok }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelRefusal { EngineOff, TemporaryAcp, TemporaryGrok, NotPickable, AccountNotFound, LoginRemoved, EffortRefused }
// Kept: the index in the model's speed list
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpeedPick { Refused, Null, Kept(usize) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpeedChange { Refused, Same, Delete, Set(usize) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EffortChange { Same, Set, Delete, Refused }
// Changed: effort_set (false = delete), speed (None = delete), engine (None = not written), mode_engine (the assistant
// mode to write), account (None = delete)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelOutcome {
    Refused(ModelRefusal),
    Same,
    Changed(bool, Option<usize>, Option<Engine>, Option<Engine>, Option<AccountSource>),
}

// one model of a list with the speed ids it reports (no `speeds` field = empty)
pub struct ModelSpeeds { pub id: String, pub speeds: Vec<String> }
pub struct ModelPlan { pub account: Option<AccountSource>, pub effort: EffortDep }
pub struct SessionView {
    pub engine: Option<Engine>, pub temporary: bool, pub run_as: bool, pub account: Option<String>,
    pub effort: Option<String>, pub model: String, pub speed: Option<String>, pub settings_assistant: bool,
}
pub struct ModelRequest { pub engine: Option<Engine>, pub account: Given, pub effort_given: bool, pub model: String }
pub struct DepAnswers { pub engine_on: bool, pub pickable: bool, pub account_engine: Option<Engine>, pub login_ok: bool, pub effort: EffortAnswer }

// ---------------------------------------------------------------- engines.ts isAcpEngine (contracts.ts ACP_ENGINE_IDS)
pub fn is_acp_engine(engine: Engine) -> bool {
    engine == Engine::Opencode || engine == Engine::Kiro || engine == Engine::Qwen || engine == Engine::Gemini
        || engine == Engine::Copilot || engine == Engine::Cursor
}

// `engine ?? 'codex'`
pub fn eng_or_codex(engine: Option<Engine>) -> Engine {
    match engine {
        Some(e) => e,
        None => Engine::Codex,
    }
}

// JS truthiness of an optional string
pub fn truthy(s: &Option<String>) -> bool {
    match s {
        Some(t) => !t.is_empty(),
        None => false,
    }
}

// `value === undefined`
pub fn absent(s: &Option<String>) -> bool {
    match s {
        Some(_t) => false,
        None => true,
    }
}

// ---------------------------------------------------------------- speedsOf (41)
// `account ? lists.accountModels(account) : lists.engineModels(engine)`: true = the account's own list
pub fn account_list(account: &Option<String>) -> bool {
    truthy(account)
}

// `models?.find(item => item.id === model)`: the first model's position (no list = empty slice)
pub fn speeds_of(models: &[ModelSpeeds], model: &str) -> Option<usize> {
    let mut i = 0;
    while i < models.len() {
        if models[i].id == model {
            return Some(i);
        }
        i += 1;
    }
    None
}

// ---------------------------------------------------------------- keepSpeed (47)
// the kept speed as its position in the model's speed list, None = null
pub fn keep_speed(models: &[ModelSpeeds], model: &str, speed: &str) -> Option<usize> {
    if speed.is_empty() {
        return None;
    }
    match speeds_of(models, model) {
        Some(m) => {
            let row = &models[m];
            let mut k = 0;
            while k < row.speeds.len() {
                if row.speeds[k] == speed {
                    return Some(k);
                }
                k += 1;
            }
            None
        }
        None => None,
    }
}

// ---------------------------------------------------------------- explicitSpeed (52)
// a text the list does not hold is refused (speedUnsupported)
pub fn explicit_speed(models: &[ModelSpeeds], model: &str, speed: &Given) -> SpeedPick {
    match speed {
        Given::Text(v) => match keep_speed(models, model, v) {
            Some(k) => SpeedPick::Kept(k),
            None => SpeedPick::Refused,
        },
        Given::Null => SpeedPick::Null,
        Given::Absent => SpeedPick::Null,
    }
}

// keepSpeed (explicit false) / explicitSpeed (explicit true)
pub fn speed_pick(explicit: bool, models: &[ModelSpeeds], model: &str, speed: &Given) -> SpeedPick {
    if explicit {
        return explicit_speed(models, model, speed);
    }
    match speed {
        Given::Text(v) => match keep_speed(models, model, v) {
            Some(k) => SpeedPick::Kept(k),
            None => SpeedPick::Null,
        },
        Given::Null => SpeedPick::Null,
        Given::Absent => SpeedPick::Null,
    }
}

// ---------------------------------------------------------------- assertTemporaryEngine (59)
pub fn temporary_engine(temporary: bool, engine: Engine) -> Option<TempRefusal> {
    if temporary && is_acp_engine(engine) {
        return Some(TempRefusal::Acp);
    }
    if temporary && engine == Engine::Grok {
        return Some(TempRefusal::Grok);
    }
    None
}

// ---------------------------------------------------------------- setSessionModel (65)
// line 71: whose account the request ends on, None = no account
pub fn account_source(req_engine: Option<Engine>, sess_engine: Option<Engine>, req_account: &Given) -> Option<AccountSource> {
    match req_account {
        Given::Text(_v) => Some(AccountSource::Request),
        Given::Null => None,
        Given::Absent => {
            if req_engine.is_some() && req_engine != sess_engine {
                return None;
            }
            Some(AccountSource::Session)
        }
    }
}

// `if (account)` on the resolved account
pub fn account_truthy(src: Option<AccountSource>, req_account: &Given, sess_account: &Option<String>) -> bool {
    match src {
        Some(from) => {
            if from == AccountSource::Session {
                return truthy(sess_account);
            }
            match req_account {
                Given::Text(v) => !v.is_empty(),
                Given::Null => false,
                Given::Absent => false,
            }
        }
        None => false,
    }
}

// `account === session.account`
pub fn same_account(src: Option<AccountSource>, req_account: &Given, sess_account: &Option<String>) -> bool {
    match src {
        Some(from) => {
            if from == AccountSource::Session {
                return true;
            }
            match req_account {
                Given::Text(v) => match sess_account {
                    Some(s) => s == v,
                    None => false,
                },
                Given::Null => false,
                Given::Absent => false,
            }
        }
        None => absent(sess_account),
    }
}

// What the host asks before model_change: the account the deps get and which effort dep runs
pub fn model_plan(req: &ModelRequest, sess: &SessionView) -> ModelPlan {
    let mut effort = EffortDep::Keep;
    if req.effort_given {
        effort = EffortDep::Explicit;
    }
    ModelPlan { account: account_source(req.engine, sess.engine, &req.account), effort }
}

// `models`: the list of the account model_plan named
pub fn model_change(req: &ModelRequest, sess: &SessionView, deps: &DepAnswers, models: &[ModelSpeeds]) -> ModelOutcome {
    let mut engine = sess.engine;
    if req.engine.is_some() {
        engine = req.engine;
    }
    let target = eng_or_codex(engine);
    if req.engine.is_some() && target != eng_or_codex(sess.engine) && !deps.engine_on {
        return ModelOutcome::Refused(ModelRefusal::EngineOff);
    }
    match temporary_engine(sess.temporary, target) {
        Some(why) => {
            if why == TempRefusal::Acp {
                return ModelOutcome::Refused(ModelRefusal::TemporaryAcp);
            }
            return ModelOutcome::Refused(ModelRefusal::TemporaryGrok);
        }
        None => {}
    }
    let src = account_source(req.engine, sess.engine, &req.account);
    let has_account = account_truthy(src, &req.account, &sess.account);
    let mut cleared = false;
    match &req.account {
        Given::Null => {
            cleared = true;
        }
        Given::Absent => {}
        Given::Text(_v) => {}
    }
    if has_account {
        if !deps.pickable {
            return ModelOutcome::Refused(ModelRefusal::NotPickable);
        }
        if deps.account_engine != Some(target) {
            return ModelOutcome::Refused(ModelRefusal::AccountNotFound);
        }
    } else if !sess.run_as && (engine != sess.engine || cleared) && !deps.login_ok {
        return ModelOutcome::Refused(ModelRefusal::LoginRemoved);
    }
    let mut effort_set = false;
    let mut same_effort = absent(&sess.effort);
    match &deps.effort {
        EffortAnswer::Refused => {
            return ModelOutcome::Refused(ModelRefusal::EffortRefused);
        }
        EffortAnswer::Null => {}
        EffortAnswer::Text(v) => {
            effort_set = !v.is_empty();
            same_effort = false;
            match &sess.effort {
                Some(s) => {
                    same_effort = s == v;
                }
                None => {}
            }
        }
    }
    let mut speed = None;
    match &sess.speed {
        Some(s) => {
            speed = keep_speed(models, &req.model, s);
        }
        None => {}
    }
    let same_acct = same_account(src, &req.account, &sess.account);
    let same_speed = speed.is_some() || absent(&sess.speed);
    if sess.model == req.model && engine == sess.engine && same_acct && same_effort && same_speed {
        return ModelOutcome::Same;
    }
    let mut mode_engine = None;
    if sess.settings_assistant {
        mode_engine = Some(target);
    }
    let mut account = None;
    if has_account {
        account = src;
    }
    ModelOutcome::Changed(effort_set, speed, engine, mode_engine, account)
}

// ---------------------------------------------------------------- setSessionEffort (110)
// `answer`: what keepEffort said (None = null); the TS calls it only when engineOf(session) is defined (has_engine)
pub fn effort_change(has_engine: bool, req_effort: &Given, answer: &Option<String>, sess_effort: &Option<String>) -> EffortChange {
    let mut set = false;
    let mut usable = false;
    let mut same = absent(sess_effort);
    match answer {
        Some(a) => {
            if has_engine {
                set = true;
                usable = !a.is_empty();
                same = false;
                match sess_effort {
                    Some(s) => {
                        same = s == a;
                    }
                    None => {}
                }
            }
        }
        None => {}
    }
    match req_effort {
        Given::Text(v) => {
            if !v.is_empty() && !usable {
                return EffortChange::Refused;
            }
        }
        Given::Null => {}
        Given::Absent => {}
    }
    if same {
        return EffortChange::Same;
    }
    if set && usable {
        return EffortChange::Set;
    }
    EffortChange::Delete
}

// ---------------------------------------------------------------- setSessionSpeed (125)
// Set(k): write the requested text, the model's k-th speed
pub fn speed_change(has_engine: bool, req: &Given, models: &[ModelSpeeds], sess_model: &str, sess_speed: &Option<String>) -> SpeedChange {
    let mut speed = None;
    if has_engine {
        match explicit_speed(models, sess_model, req) {
            SpeedPick::Kept(k) => {
                speed = Some(k);
            }
            SpeedPick::Null => {}
            SpeedPick::Refused => {
                return SpeedChange::Refused;
            }
        }
    } else {
        match req {
            Given::Null => {}
            Given::Absent => {
                return SpeedChange::Refused;
            }
            Given::Text(_v) => {
                return SpeedChange::Refused;
            }
        }
    }
    match speed {
        Some(k) => {
            match sess_speed {
                Some(s) => match req {
                    Given::Text(v) => {
                        if s == v {
                            return SpeedChange::Same;
                        }
                    }
                    Given::Null => {}
                    Given::Absent => {}
                },
                None => {}
            }
            SpeedChange::Set(k)
        }
        None => {
            if absent(sess_speed) {
                return SpeedChange::Same;
            }
            SpeedChange::Delete
        }
    }
}
