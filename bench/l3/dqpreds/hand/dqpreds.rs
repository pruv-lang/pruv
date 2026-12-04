// LMAP-CY hand Rust (written first): Lair a5814a70 src/backend/delivery-queue.ts delivery predicates (appActionToolsOn,
// canReadMoreOn, quietStart, fromParent, childQuiet, clearsOnSteer, undelivered, delegationUndelivered, steerLive,
// inFlightDelivery) with src/backend/run-record.ts deliveryPending and src/logic/engines.ts isAcpEngine (the
// src/shared/contracts.ts ACP_ENGINE_IDS table as a fn, LMAPAL-G2). Records come as per-field slices the host
// flattens once per call (LMAPAM-P1); nested steer / queue `delivery` id lists are one flat id list split by n+1
// offsets. README.md has the codes and the rows.
// Codes: engine = the ENGINE_IDS position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7,
// copilot 8, cursor 9), -1 undefined / not an id; TurnStatus running 0, waiting-approval 1, stopping 2, completed 3,
// failed 4, interrupted 5, unknown 6; DelegationStatus running 0, completed 1, failed 2, timeout 3, stopped 4,
// interrupted 5, unknown 6; Steer status sending 0, accepted 1, delivered 2, unknown 3; SentFrom via local 0,
// remote 1, ai 2, -1 absent.
#![allow(dead_code)]

const CODEX: i64 = 0;
const CLAUDE: i64 = 1;
const GROK: i64 = 3;
const VIA_AI: i64 = 2;
const T_RUNNING: i64 = 0;
const T_WAITING: i64 = 1;
const T_STOPPING: i64 = 2;
const D_RUNNING: i64 = 0;
const D_INTERRUPTED: i64 = 5;
const S_DELIVERED: i64 = 2;

// ---------------------------------------------------------------- run-record.ts deliveryPending
// one delegation's fields: deliveryCanceled, Boolean(deliveredTurnId), correctedAt !== undefined,
// correctionDeliveredTurnId !== undefined
pub fn delivery_pending(canceled: bool, delivered: bool, corrected: bool, correction_delivered: bool) -> bool {
    if canceled {
        return false;
    }
    !delivered || (corrected && !correction_delivered)
}

// ---------------------------------------------------------------- contracts.ts ACP_ENGINE_IDS, engines.ts isAcpEngine
// ACP_ENGINE_IDS[k] as an engine code
pub fn acp_engine_id(k: i64) -> i64 {
    let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];
    codes[k as usize]
}

// ACP_ENGINE_IDS.length
pub fn acp_engine_count() -> i64 {
    6
}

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

// ---------------------------------------------------------------- appActionToolsOn
// session flags: Boolean(temporary), Boolean(settingsAssistant), Boolean(runAs)
pub fn app_action_tools_on(app_actions_on: bool, temporary: bool, settings_assistant: bool, run_as: bool, engine: i64) -> bool {
    if !app_actions_on || temporary || settings_assistant || run_as {
        return false;
    }
    engine == CLAUDE || engine == CODEX || engine == GROK || is_acp_engine(engine)
}

// ---------------------------------------------------------------- canReadMoreOn
// codex_reach: the host's codexAppToolsReach({ readOnly: codexReadOnly(run.mode), resumed, appTools }), read only for codex
pub fn can_read_more_on(app_actions_on: bool, temporary: bool, settings_assistant: bool, run_as: bool, engine: i64,
                        codex_reach: bool) -> bool {
    if !app_action_tools_on(app_actions_on, temporary, settings_assistant, run_as, engine) {
        return false;
    }
    engine != CODEX || codex_reach
}

// ---------------------------------------------------------------- shared walks
// `list.find(entry => entry.id === id)`: the first index, -1 when none
fn find_id(ids: &[String], id: &str) -> i64 {
    let mut k = 0;
    while k < ids.len() {
        if ids[k] == id {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// `turns.some(turn => turn.id === turn_id && Boolean(turn.noParentReport) === want)`
fn turn_flag_some(t_id: &[String], t_no_parent: &[bool], turn_id: &str, want: bool) -> bool {
    let mut i = 0;
    while i < t_id.len() {
        if t_no_parent[i] == want && t_id[i] == turn_id {
            return true;
        }
        i += 1;
    }
    false
}

// `Boolean(item.delivery?.length) && item.delivery!.every(id => { d = find(id); d && turn_flag_some(d.turnId, want) })`
// for the ids q_ids[a..b]
fn delivery_all(q_ids: &[String], a: i64, b: i64, d_id: &[String], d_turn: &[String], t_id: &[String],
                    t_no_parent: &[bool], want: bool) -> bool {
    if a >= b {
        return false;
    }
    let mut j = a as usize;
    while j < b as usize {
        let k = find_id(d_id, &q_ids[j]);
        if k < 0 || !turn_flag_some(t_id, t_no_parent, &d_turn[k as usize], want) {
            return false;
        }
        j += 1;
    }
    true
}

// ---------------------------------------------------------------- quietStart
// spec.noParentReport === true; spec.fromQueue as q_no_parent (noParentReport === true) and its delivery ids
// q_ids[q_off[i]..q_off[i + 1]] (absent fromQueue = no items)
pub fn quiet_start(t_id: &[String], t_no_parent: &[bool], d_id: &[String], d_turn: &[String], spec_no_parent: bool,
                   q_no_parent: &[bool], q_off: &[i64], q_ids: &[String]) -> bool {
    if q_no_parent.is_empty() {
        return spec_no_parent;
    }
    let mut i = 0;
    while i < q_no_parent.len() {
        if !q_no_parent[i] && !delivery_all(q_ids, q_off[i], q_off[i + 1], d_id, d_turn, t_id, t_no_parent, true) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- fromParent
// parent: session.parent?.sessionId; turn i's sentFrom as (t_from_via, t_from_session, t_from_chain) ('' unless ai);
// from as (from_via, from_session, from_chain), the two texts Some only when via is ai
pub fn from_parent(parent: Option<&str>, t_from_via: &[i64], t_from_session: &[String], t_from_chain: &[String],
                   from_via: i64, from_session: Option<&str>, from_chain: Option<&str>) -> bool {
    let p = match parent {
        Some(p) => p,
        None => return false,
    };
    if from_via != VIA_AI {
        return false;
    }
    if let Some(s) = from_session {
        if s == p {
            return true;
        }
    }
    let chain = match from_chain {
        Some(c) => c,
        None => return false,
    };
    let mut i = 0;
    while i < t_from_via.len() {
        if t_from_via[i] == VIA_AI && t_from_session[i] == p && t_from_chain[i] == chain {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- childQuiet
// spec flags: Boolean(parentReport), Boolean(recovery), Boolean(autoContinue); q_continuation: Boolean(item.continuation)
pub fn child_quiet(parent: Option<&str>, t_id: &[String], t_no_parent: &[bool], t_from_via: &[i64],
                   t_from_session: &[String], t_from_chain: &[String], d_id: &[String], d_turn: &[String],
                   spec_parent_report: bool, spec_recovery: bool, spec_auto_continue: bool, q_continuation: &[bool],
                   q_off: &[i64], q_ids: &[String], from_via: i64, from_session: Option<&str>, from_chain: Option<&str>) -> bool {
    if parent.is_none() || spec_parent_report || spec_recovery || spec_auto_continue {
        return false;
    }
    let mut i = 0;
    while i < q_continuation.len() {
        if q_continuation[i] {
            return false;
        }
        i += 1;
    }
    if from_parent(parent, t_from_via, t_from_session, t_from_chain, from_via, from_session, from_chain) {
        return false;
    }
    if q_continuation.is_empty() {
        return true;
    }
    let mut j = 0;
    while j < q_continuation.len() {
        if !delivery_all(q_ids, q_off[j], q_off[j + 1], d_id, d_turn, t_id, t_no_parent, false) {
            return true;
        }
        j += 1;
    }
    false
}

// ---------------------------------------------------------------- clearsOnSteer
pub fn clears_on_steer(parent: Option<&str>, t_from_via: &[i64], t_from_session: &[String], t_from_chain: &[String],
                       from_via: i64, from_session: Option<&str>, from_chain: Option<&str>) -> bool {
    parent.is_none() || from_parent(parent, t_from_via, t_from_session, t_from_chain, from_via, from_session, from_chain)
}

// ---------------------------------------------------------------- undelivered
// child results (c_id, c_delivered: Boolean(deliveredTurnId), c_dropped: Boolean(droppedAt)), delegations
// (d_id, d_status, d_restart_notice: restartNotice === true, the four deliveryPending fields), turn statuses and the
// flat steer list for inFlightDelivery
pub fn undelivered(c_id: &[String], c_delivered: &[bool], c_dropped: &[bool], d_id: &[String], d_status: &[i64],
                   d_restart_notice: &[bool], d_canceled: &[bool], d_delivered: &[bool], d_corrected: &[bool],
                   d_correction_delivered: &[bool], t_status: &[i64], s_turn: &[i64], s_status: &[i64], s_off: &[i64],
                   s_ids: &[String], id: &str) -> bool {
    let c = find_id(c_id, id);
    if c >= 0 {
        let c = c as usize;
        return !c_delivered[c] && !c_dropped[c] && !in_flight_delivery(t_status, s_turn, s_status, s_off, s_ids, id);
    }
    let k = find_id(d_id, id);
    if k < 0 {
        return false;
    }
    let k = k as usize;
    delegation_undelivered(d_status[k], d_restart_notice[k], d_canceled[k], d_delivered[k], d_corrected[k],
                           d_correction_delivered[k], false)
        && !in_flight_delivery(t_status, s_turn, s_status, s_off, s_ids, id)
}

// ---------------------------------------------------------------- delegationUndelivered
pub fn delegation_undelivered(status: i64, restart_notice: bool, canceled: bool, delivered: bool, corrected: bool,
                              correction_delivered: bool, in_flight: bool) -> bool {
    status != D_RUNNING && (status != D_INTERRUPTED || restart_notice)
        && delivery_pending(canceled, delivered, corrected, correction_delivered) && !in_flight
}

// ---------------------------------------------------------------- steerLive
pub fn steer_live(status: i64) -> bool {
    status == T_RUNNING || status == T_WAITING || status == T_STOPPING
}

// ---------------------------------------------------------------- inFlightDelivery
// steer s belongs to turn s_turn[s]; its delivery ids are s_ids[s_off[s]..s_off[s + 1]]
pub fn in_flight_delivery(t_status: &[i64], s_turn: &[i64], s_status: &[i64], s_off: &[i64], s_ids: &[String], id: &str) -> bool {
    let mut s = 0;
    while s < s_turn.len() {
        if s_status[s] != S_DELIVERED && steer_live(t_status[s_turn[s] as usize]) {
            let mut j = s_off[s] as usize;
            while j < s_off[s + 1] as usize {
                if s_ids[j] == id {
                    return true;
                }
                j += 1;
            }
        }
        s += 1;
    }
    false
}
