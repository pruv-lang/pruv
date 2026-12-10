// LMAP-YX hand Rust (written first): Lair dc75b4738 src/backend/delivery-queue.ts delivery predicates (appActionToolsOn,
// canReadMoreOn, quietStart, fromParent, childQuiet, clearsOnSteer, childResultOf, undelivered, delegationUndelivered,
// steerLive, inFlightDelivery) with src/backend/run-record.ts deliveryPending, src/logic/engines.ts isAcpEngine and
// src/backend/codex-app-server.ts codexReadOnly. README.md has the host mapping and the rows.
#![allow(dead_code)]

// ENGINE_IDS order. `None` = undefined or a string that is no engine id.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// SentFrom.via: only 'ai' is tested
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Via { Ai, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TurnStatus { Running, WaitingApproval, Stopping, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SteerStatus { Delivered, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DelegationStatus { Running, Interrupted, Other }

pub struct SentFrom { pub via: Via, pub session_id: Option<String>, pub chain_id: Option<String> }
pub struct Steer { pub status: SteerStatus, pub delivery: Vec<String> }
pub struct Turn {
    pub id: String,
    pub status: TurnStatus,
    pub no_parent_report: bool,
    pub sent_from: Option<SentFrom>,
    pub steers: Vec<Steer>,
}
// delivered = Boolean(deliveredTurnId), corrected = correctedAt !== undefined,
// correction_delivered = correctionDeliveredTurnId !== undefined, canceled = Boolean(deliveryCanceled)
pub struct Delegation {
    pub id: String,
    pub turn_id: String,
    pub status: DelegationStatus,
    pub restart_notice: bool,
    pub canceled: bool,
    pub delivered: bool,
    pub corrected: bool,
    pub correction_delivered: bool,
}
pub struct ChildResult { pub id: String, pub delivered: bool, pub dropped: bool }
// an absent `delivery` is the empty list
pub struct Queued { pub no_parent_report: bool, pub parent_report: bool, pub continuation: bool, pub delivery: Vec<String> }
#[derive(Clone, Copy)]
pub struct Spec { pub no_parent_report: bool, pub parent_report: bool, pub recovery: bool, pub auto_continue: bool }
// Boolean(session.temporary / settingsAssistant / runAs)
#[derive(Clone, Copy)]
pub struct Owner { pub temporary: bool, pub settings_assistant: bool, pub run_as: bool }

// ---------------------------------------------------------------- run-record.ts deliveryPending
pub fn delivery_pending(item: &Delegation) -> bool {
    if item.canceled {
        return false;
    }
    !item.delivered || (item.corrected && !item.correction_delivered)
}

// ---------------------------------------------------------------- engines.ts isAcpEngine (contracts.ts ACP_ENGINE_IDS)
pub fn is_acp_engine(engine: Engine) -> bool {
    engine == Engine::Opencode || engine == Engine::Kiro || engine == Engine::Qwen || engine == Engine::Gemini
        || engine == Engine::Copilot || engine == Engine::Cursor
}

// ---------------------------------------------------------------- appActionToolsOn
pub fn app_action_tools_on(app_actions_on: bool, owner: Owner, engine: Option<Engine>) -> bool {
    if !app_actions_on || owner.temporary || owner.settings_assistant || owner.run_as {
        return false;
    }
    match engine {
        Some(e) => e == Engine::Claude || e == Engine::Codex || e == Engine::Grok || is_acp_engine(e),
        None => false,
    }
}

// ---------------------------------------------------------------- codex-app-server.ts codexReadOnly
pub fn codex_read_only(mode: Option<&str>) -> bool {
    match mode {
        Some(m) => m == "research" || m == "plan",
        None => false,
    }
}

// ---------------------------------------------------------------- canReadMoreOn
// codex_reach: the host's codexAppToolsReach({ readOnly: codexReadOnly(run.mode), resumed, appTools }), read only for codex
pub fn can_read_more_on(app_actions_on: bool, owner: Owner, engine: Option<Engine>, mode: Option<&str>,
                        codex_reach: bool) -> bool {
    if !app_action_tools_on(app_actions_on, owner, engine) {
        return false;
    }
    match engine {
        Some(e) => {
            if (e == Engine::Opencode || e == Engine::Qwen) && codex_read_only(mode) {
                return false;
            }
            e != Engine::Codex || codex_reach
        }
        None => false,
    }
}

// ---------------------------------------------------------------- shared walks
// `ids.includes(id)`
fn has_id(ids: &[String], id: &str) -> bool {
    let mut k = 0;
    while k < ids.len() {
        if ids[k] == id {
            return true;
        }
        k += 1;
    }
    false
}

// childResultOf: the first child result with the id
fn find_child(children: &[ChildResult], id: &str) -> Option<usize> {
    let mut k = 0;
    while k < children.len() {
        if children[k].id == id {
            return Some(k);
        }
        k += 1;
    }
    None
}

// `session.delegations?.find(entry => entry.id === id)`
fn find_delegation(delegations: &[Delegation], id: &str) -> Option<usize> {
    let mut k = 0;
    while k < delegations.len() {
        if delegations[k].id == id {
            return Some(k);
        }
        k += 1;
    }
    None
}

// `turns.some(turn => turn.id === turn_id && Boolean(turn.noParentReport) === want)`
fn turn_flag_some(turns: &[Turn], turn_id: &str, want: bool) -> bool {
    let mut i = 0;
    while i < turns.len() {
        let turn = &turns[i];
        if turn.no_parent_report == want && turn.id == turn_id {
            return true;
        }
        i += 1;
    }
    false
}

// `Boolean(item.delivery?.length) && item.delivery!.every(id => { d = find(id); d && turn_flag_some(d.turnId, want) })`
fn delivery_all(delivery: &[String], delegations: &[Delegation], turns: &[Turn], want: bool) -> bool {
    if delivery.is_empty() {
        return false;
    }
    let mut j = 0;
    while j < delivery.len() {
        match find_delegation(delegations, &delivery[j]) {
            Some(k) => {
                let item = &delegations[k];
                if !turn_flag_some(turns, &item.turn_id, want) {
                    return false;
                }
            }
            None => return false,
        }
        j += 1;
    }
    true
}

// ---------------------------------------------------------------- quietStart
// an absent fromQueue = no items
pub fn quiet_start(turns: &[Turn], delegations: &[Delegation], spec: Spec, queue: &[Queued]) -> bool {
    if queue.is_empty() {
        return spec.no_parent_report;
    }
    let mut i = 0;
    while i < queue.len() {
        let item = &queue[i];
        if !item.no_parent_report && !delivery_all(&item.delivery, delegations, turns, true) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- fromParent
// parent: session.parent?.sessionId. The chain ids compare as JS `===` (both absent is equal).
pub fn from_parent(parent: Option<&str>, turns: &[Turn], from: Option<&SentFrom>) -> bool {
    let p = match parent {
        Some(p) => p,
        None => return false,
    };
    let f = match from {
        Some(f) => f,
        None => return false,
    };
    if f.via != Via::Ai {
        return false;
    }
    if let Some(s) = &f.session_id {
        if s == p {
            return true;
        }
    }
    let mut i = 0;
    while i < turns.len() {
        let turn = &turns[i];
        if let Some(g) = &turn.sent_from {
            if g.via == Via::Ai {
                let same_session = match &g.session_id {
                    Some(s) => s == p,
                    None => false,
                };
                if same_session {
                    let same_chain = match &g.chain_id {
                        Some(a) => match &f.chain_id {
                            Some(b) => a == b,
                            None => false,
                        },
                        None => f.chain_id.is_none(),
                    };
                    if same_chain {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- childQuiet
pub fn child_quiet(parent: Option<&str>, turns: &[Turn], delegations: &[Delegation], spec: Spec, queue: &[Queued],
                   from: Option<&SentFrom>) -> bool {
    if parent.is_none() || spec.parent_report || spec.recovery || spec.auto_continue {
        return false;
    }
    let mut i = 0;
    while i < queue.len() {
        let item = &queue[i];
        if item.parent_report || item.continuation {
            return false;
        }
        i += 1;
    }
    if from_parent(parent, turns, from) {
        return false;
    }
    if queue.is_empty() {
        return true;
    }
    let mut j = 0;
    while j < queue.len() {
        let item = &queue[j];
        if !delivery_all(&item.delivery, delegations, turns, false) {
            return true;
        }
        j += 1;
    }
    false
}

// ---------------------------------------------------------------- clearsOnSteer
pub fn clears_on_steer(parent: Option<&str>, turns: &[Turn], from: Option<&SentFrom>) -> bool {
    parent.is_none() || from_parent(parent, turns, from)
}

// ---------------------------------------------------------------- undelivered
pub fn undelivered(children: &[ChildResult], delegations: &[Delegation], turns: &[Turn], id: &str) -> bool {
    if let Some(c) = find_child(children, id) {
        let child = &children[c];
        return !child.delivered && !child.dropped && !in_flight_delivery(turns, id);
    }
    match find_delegation(delegations, id) {
        Some(k) => {
            let item = &delegations[k];
            delegation_undelivered(item, false) && !in_flight_delivery(turns, id)
        }
        None => false,
    }
}

// ---------------------------------------------------------------- delegationUndelivered
pub fn delegation_undelivered(item: &Delegation, in_flight: bool) -> bool {
    item.status != DelegationStatus::Running
        && (item.status != DelegationStatus::Interrupted || item.restart_notice)
        && delivery_pending(item) && !in_flight
}

// ---------------------------------------------------------------- steerLive
pub fn steer_live(status: TurnStatus) -> bool {
    status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping
}

// ---------------------------------------------------------------- inFlightDelivery
pub fn in_flight_delivery(turns: &[Turn], id: &str) -> bool {
    let mut t = 0;
    while t < turns.len() {
        let turn = &turns[t];
        if steer_live(turn.status) {
            let mut s = 0;
            while s < turn.steers.len() {
                let steer = &turn.steers[s];
                if steer.status != SteerStatus::Delivered && has_id(&steer.delivery, id) {
                    return true;
                }
                s += 1;
            }
        }
        t += 1;
    }
    false
}
