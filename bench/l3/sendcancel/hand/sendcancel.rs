// LMAP-FJ hand Rust (written first): the decision half of Lair d4ba65e3 src/backend/send-cancel.ts (withdrawStopped,
// planEngineRewind, markSteerCut, markSteerCancelled, sendCancelWay, titleOf, planSentCancel, markDeliveryCanceled,
// pruneDeliveryQueue, stillTarget, cancelSent, completeSendCancel, afterSendCancel, adoptCancel). No IO, no clone of
// the session: the host reads the records, passes bools / codes / columns and rebuilds `next` from the answers.
// root.pruv has the same fns in the same order (README.md has the table).
// Codes: engine = the ENGINE_IDS position (codex 0 .. cursor 9); capability 0 none, 1 'message', 2 'turn';
// receipt state 0 other, 1 dispatching, 2 running, 3 completed; steer status 0 other, 1 'sending', 2 'delivered';
// cut kind 0 undefined, 1 'unconfirmed', 2 a SteerCut; refusal codes 1 sessionNotFound, 2 savePending, 3 notTarget,
// 4 tooLong, 5 stop (handed to the run), 6 cancelUnknown, 7 draftChanged.
#![allow(dead_code)]
use std::collections::HashSet;

// ---------------------------------------------------------------- copied unchanged from bench/l3/turns/hand/turns.rs
// (l7-20, l44-67: same, same_steer, same_send_cancel_target)
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// `(a.steerId ?? '') === (b.steerId ?? '')`: a missing steer id is the empty string.
fn same_steer(a_has: bool, a_steer: &str, b_has: bool, b_steer: &str) -> bool {
    if a_has && b_has {
        return same(a_steer, b_steer);
    }
    if a_has {
        return a_steer.len() == 0;
    }
    if b_has {
        return b_steer.len() == 0;
    }
    true
}

/// `sameSendCancelTarget(a, b)`: both present, the same turn, and the same steer id (missing = "").
pub fn same_send_cancel_target(a_present: bool, a_turn: &str, a_has_steer: bool, a_steer: &str,
                               b_present: bool, b_turn: &str, b_has_steer: bool, b_steer: &str) -> bool {
    if !a_present || !b_present {
        return false;
    }
    same(a_turn, b_turn) && same_steer(a_has_steer, a_steer, b_has_steer, b_steer)
}

// ---------------------------------------------------------------- copied unchanged from bench/l3/threadslot/hand/
// threadslot.rs (l15-18, l57-71: engine_id, copied_turn, thread_slot)
// ENGINE_IDS[k]
pub fn engine_id(k: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    String::from(names[k as usize])
}

// Boolean(turn.copiedFrom || turn.imported): the host passes the JS truthiness of each `unknown` field
pub fn copied_turn(has_copied_from: bool, has_imported: bool) -> bool {
    has_copied_from || has_imported
}

// `account ? `${engine}:${account}` : engine` (an empty account is falsy and adds no suffix)
pub fn thread_slot(engine: i64, account: &Option<String>) -> String {
    let mut s = engine_id(engine);
    if let Some(a) = account {
        if !a.is_empty() {
            s.push(':');
            s.push_str(a);
        }
    }
    s
}

// ---------------------------------------------------------------- withdrawStopped (36)
/// The guard chain before the plan: live, not closing, storage ok, the turn interrupted and not sent, the last turn, no
/// pending result, and no receipt already dispatching / running / completed.
pub fn withdraw_ok(has_live: bool, closing: bool, storage_failed: bool, interrupted: bool, sent: bool, is_last: bool,
                   pending: bool, states: &[i64]) -> bool {
    if !has_live || closing || storage_failed || !interrupted || sent || !is_last || pending {
        return false;
    }
    let mut k = 0;
    while k < states.len() {
        if states[k] >= 1 && states[k] <= 3 {
            return false;
        }
        k += 1;
    }
    true
}

/// After planWithdraw / withdrawTurn: -1 the too-long report, 0 nothing (not saved), else 1 (+2 pendingAttachments,
/// +4 relocations) and the withdrawn report.
pub fn withdraw_apply(plan_ok: bool, saved: bool, has_attachments: bool, has_cleared: bool) -> i64 {
    if !plan_ok {
        return -1;
    }
    if !saved {
        return 0;
    }
    1 + if has_attachments { 2 } else { 0 } + if has_cleared { 4 } else { 0 }
}

/// `host && !live.temporary ? {...} : undefined`
pub fn tombstones(has_host: bool, temporary: bool) -> bool {
    has_host && !temporary
}

// ---------------------------------------------------------------- planEngineRewind (94)
/// The last earlier turn (index < before) that is not copied, was sent, and has the same slot (same engine code and the
/// same account, absent = ''), or -1.
pub fn previous_index(engines: &[i64], accounts: &[String], copied: &[bool], sent: &[bool], engine: i64, account: &str,
                      before: i64) -> i64 {
    let mut k = before;
    while k > 0 {
        k -= 1;
        let i = k as usize;
        if !copied[i] && sent[i] && engines[i] == engine && same(&accounts[i], account) {
            return k;
        }
    }
    -1
}

/// kind * 2 + fresh: kind 0 unchanged, 1 clear the slot (fresh = earlier turns exist), 2 set rewind.messageId =
/// previous.engineEndId + lastTurnId, 3 set rewind.beforeTurnId = turn.engineTurnId + lastTurnId, 4 set
/// rewind.messageId = turn.engineEndId, 5 set rewind.messageId = cut.messageId and engineEndId = cut.messageId.
pub fn rewind_plan(cut_kind: i64, capability: i64, sent: bool, temporary: bool, has_thread: bool, pending_rewind: bool,
                   has_previous: bool, previous_end: bool, engine_turn: bool, turn_end: bool, cut_message: bool,
                   earlier: bool) -> i64 {
    if temporary || !sent || !has_thread {
        return 0;
    }
    let clear = 2 + if earlier { 1 } else { 0 };
    if cut_kind == 0 {
        if !has_previous {
            return clear;
        }
        if capability == 1 {
            return if previous_end { 4 } else { clear };
        }
        if capability == 2 {
            return if engine_turn { 6 } else { clear };
        }
        return clear;
    }
    if pending_rewind {
        return clear;
    }
    let before_turn = if engine_turn && has_previous { 6 } else { clear };
    if cut_kind == 1 {
        if capability == 1 {
            return if turn_end { 8 } else { clear };
        }
        return if capability == 2 { before_turn } else { clear };
    }
    if capability == 1 {
        return if cut_message { 10 } else { clear };
    }
    if capability == 2 { before_turn } else { clear }
}

// ---------------------------------------------------------------- UTF-16 units over UTF-8 bytes
/// UTF-16 units of the char a byte starts: 2 for a 4-byte lead, 1 for any other lead, 0 for a continuation byte.
fn unit_size(c: i64) -> i64 {
    if c >= 240 {
        return 2;
    } else if c >= 128 && c < 192 {
        return 0;
    }
    1
}

/// `s.length <= cap` in UTF-16 units.
fn units_at_most(s: &str, cap: i64) -> bool {
    let b = s.as_bytes();
    let mut units = 0;
    let mut k = 0;
    while k < b.len() && units <= cap {
        units += unit_size(b[k] as i64);
        k += 1;
    }
    units <= cap
}

// ---------------------------------------------------------------- markSteerCut (134), markSteerCancelled (141)
/// -1 no cut, else 1 (+2 reply kept: at most 20,000 UTF-16 units, +4 messageId set). message kind 0 undefined, 1 '',
/// 2 non-empty.
pub fn steer_cut(message_kind: i64, has_execution: bool, capability: i64, reply: &str) -> i64 {
    if message_kind == 0 && !(has_execution && capability != 1) {
        return -1;
    }
    1 + if units_at_most(reply, 20000) { 2 } else { 0 } + if message_kind == 2 { 4 } else { 0 }
}

pub fn steer_cancel(found: bool, has_delivery: bool, delivered: bool, cancelled: bool) -> bool {
    found && !has_delivery && !delivered && !cancelled
}

/// The first index whose id equals `id` among rows not skipped, or -1.
pub fn find_id(ids: &[String], skip: &[bool], id: &str) -> i64 {
    let mut k = 0;
    while k < ids.len() {
        if !skip[k] && same(&ids[k], id) {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- sendCancelWay (156)
/// -1 undefined, 0 turn, 1 queued from the queue item, 2 queued from the turn steer, 3 cut, 4 unconfirmed.
pub fn cancel_way(has_steer_id: bool, steer_found: bool, has_delivery: bool, status: i64, cut_reply: bool,
                  capability: i64, turn_end: bool, queue_found: bool) -> i64 {
    if !has_steer_id {
        return 0;
    }
    if !steer_found {
        return if queue_found { 1 } else { -1 };
    }
    if has_delivery {
        return -1;
    }
    if status == 1 {
        return 2;
    }
    if status == 2 {
        return if cut_reply { 3 } else { 0 };
    }
    if capability == 1 && !turn_end {
        return 0;
    }
    4
}

// ---------------------------------------------------------------- titleOf (174)
/// Whether the char starting at byte k is ECMAScript WhiteSpace or LineTerminator (what String.prototype.trim drops).
fn is_space(t: &str, k: i64) -> bool {
    let b = t.as_bytes();
    let n = b.len() as i64;
    let c = b[k as usize];
    if c == 9 || c == 10 || c == 11 || c == 12 || c == 13 || c == 32 {
        return true;
    }
    if c == 194 && k + 1 < n {
        return b[(k + 1) as usize] == 160;
    }
    if k + 2 >= n {
        return false;
    }
    let (c1, c2) = (b[(k + 1) as usize], b[(k + 2) as usize]);
    if c == 225 {
        return c1 == 154 && c2 == 128;
    }
    if c == 226 {
        return (c1 == 128 && ((c2 >= 128 && c2 <= 138) || c2 == 168 || c2 == 169 || c2 == 175)) || (c1 == 129 && c2 == 159);
    }
    if c == 227 {
        return c1 == 128 && c2 == 128;
    }
    if c == 239 {
        return c1 == 187 && c2 == 191;
    }
    false
}

/// The first line (split on '\n') that is not empty after trim, its first 80 UTF-16 units; '' when none. A pair across
/// unit 80 is dropped whole (the TS keeps a lone high surrogate, KD-1).
pub fn title_of(t: &str) -> String {
    let b = t.as_bytes();
    let n = b.len() as i64;
    let mut start: i64 = -1;
    let mut end: i64 = 0;
    let mut cut: i64 = -1;
    let mut units: i64 = 0;
    let mut prev_text = false;
    let mut k: i64 = 0;
    while k < n {
        let c = b[k as usize] as i64;
        if c == 10 {
            if start >= 0 {
                break;
            }
            k += 1;
            continue;
        }
        let size = unit_size(c);
        if size != 0 {
            if prev_text {
                end = k;
            }
            let space = is_space(t, k);
            if start < 0 && !space {
                start = k;
            }
            if start >= 0 {
                if cut < 0 && units + size > 80 {
                    cut = k;
                }
                units += size;
            }
            prev_text = !space;
        }
        k += 1;
    }
    if start < 0 {
        return String::new();
    }
    if prev_text {
        end = k;
    }
    if cut >= 0 && cut < end {
        end = cut;
    }
    String::from(&t[start as usize..end as usize])
}

/// Whether trim leaves some text.
fn has_text(t: &str) -> bool {
    let b = t.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if unit_size(b[k] as i64) != 0 && !is_space(t, k as i64) {
            return true;
        }
        k += 1;
    }
    false
}

/// `[prompt, ...steer texts].find(item => item.trim())`: the index, or -1.
pub fn first_filled(texts: &[String]) -> i64 {
    let mut k = 0;
    while k < texts.len() {
        if has_text(&texts[k]) {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- planSentCancel (195)
/// Bit 1: drop the previous lastCanceled id (truthy); bit 2: drop the turn itself (turn way, not sent).
pub fn drop_turns(has_previous_id: bool, way: i64, sent: bool) -> i64 {
    (if has_previous_id { 1 } else { 0 }) + if way == 0 && !sent { 2 } else { 0 }
}

/// lastCanceled.files of the turn way.
pub fn turn_files(sent: bool, changed_no: bool, files_len: i64, changes_len: i64) -> i64 {
    if !sent {
        return 0;
    }
    let f = if changed_no { 0 } else { files_len };
    if f > changes_len { f } else { changes_len }
}

/// `a >= b` over UTF-8 bytes (ISO times; LMAPDR-G1).
fn at_least(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut k = 0;
    while k < a.len() && k < b.len() {
        if a[k] != b[k] {
            return a[k] > b[k];
        }
        k += 1;
    }
    a.len() >= b.len()
}

/// 1 where `at[k] >= cut_at` (after the cut), else 0 (kept).
pub fn since_cut(at: &[String], cut_at: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < at.len() {
        out.push(if at_least(&at[k], cut_at) { 1 } else { 0 });
        k += 1;
    }
    out
}

/// file-change rows after the cut.
pub fn count_files(is_file: &[bool], since: &[i64]) -> i64 {
    let mut c = 0;
    let mut k = 0;
    while k < is_file.len() {
        if is_file[k] && since[k] == 1 {
            c += 1;
        }
        k += 1;
    }
    c
}

/// `steers.slice(0, Math.max(0, position))`: how many steers stay.
pub fn cut_keep(position: i64) -> i64 {
    if position > 0 { position } else { 0 }
}

/// Indices of the delegations of this turn created at or after `from` (any time when `has_from` is false).
pub fn delegations_since(turn_ids: &[String], created: &[String], turn: &str, has_from: bool, from: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < turn_ids.len() {
        if same(&turn_ids[k], turn) && (!has_from || at_least(&created[k], from)) {
            out.push(k as i64);
        }
        k += 1;
    }
    out
}

/// settingsProposals kept: another turn, or some item applied.
pub fn proposal_keep(turn_ids: &[String], applied: &[bool], turn: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < turn_ids.len() {
        out.push(if !same(&turn_ids[k], turn) || applied[k] { 1 } else { 0 });
        k += 1;
    }
    out
}

/// `filter(item => item.id !== id)`: 1 kept.
pub fn keep_not(ids: &[String], id: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < ids.len() {
        out.push(if same(&ids[k], id) { 0 } else { 1 });
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- markDeliveryCanceled (288), pruneDeliveryQueue (293)
/// An owned copy of a text (root.pruv needs it for the set keys; here the set borrows).
fn own(s: &str) -> String {
    s.to_string()
}

/// A set of the canceled ids.
fn gone_set(canceled: &[String]) -> HashSet<&str> {
    canceled.iter().map(|s| s.as_str()).collect()
}

/// `canceled.includes(id)` per id: 1 marked.
pub fn id_mask(ids: &[String], canceled: &[String]) -> Vec<i64> {
    let gone = gone_set(canceled);
    let mut out = Vec::new();
    let mut k = 0;
    while k < ids.len() {
        out.push(if gone.contains(ids[k].as_str()) { 1 } else { 0 });
        k += 1;
    }
    out
}

/// [0] when nothing is canceled (the TS returns early); else [1, per item 0 drop / 1 keep as is / 2 keep with the
/// filtered delivery, then per delivery id 1 kept / 0 gone]. Item i holds the ids `item_starts[i] .. item_starts[i+1]`;
/// an item without `delivery` (has_delivery false) is kept as is.
pub fn prune_queue(delivery_ids: &[String], item_starts: &[i64], has_delivery: &[bool], canceled: &[String]) -> Vec<i64> {
    let mut out = Vec::new();
    if canceled.is_empty() {
        out.push(0);
        return out;
    }
    let gone = gone_set(canceled);
    out.push(1);
    let mut i = 0;
    while i < has_delivery.len() {
        if !has_delivery[i] {
            out.push(1);
        } else {
            let (a, b) = (item_starts[i] as usize, item_starts[i + 1] as usize);
            let mut left = 0;
            let mut j = a;
            while j < b {
                if !gone.contains(delivery_ids[j].as_str()) {
                    left += 1;
                }
                j += 1;
            }
            out.push(if left == 0 { 0 } else if left == b - a { 1 } else { 2 });
        }
        i += 1;
    }
    let mut j = 0;
    while j < delivery_ids.len() {
        out.push(if gone.contains(delivery_ids[j].as_str()) { 0 } else { 1 });
        j += 1;
    }
    out
}

// ---------------------------------------------------------------- stillTarget (322)
/// The current target (from sendCancelTarget, host) is the asked one, or the asked steer went back to the queue.
pub fn still_target(now_present: bool, now_turn: &str, now_has_steer: bool, now_steer: &str, turn: &str,
                    has_steer: bool, steer: &str, last_has: bool, queue_has: bool) -> bool {
    if same_send_cancel_target(now_present, now_turn, now_has_steer, now_steer, true, turn, has_steer, steer) {
        return true;
    }
    has_steer && now_present && same(now_turn, turn) && !last_has && queue_has
}

// ---------------------------------------------------------------- cancelSent (335), completeSendCancel (359)
/// cancelSent's first checks: 0 go, 1 sessionNotFound, 2 savePending, 3 notTarget.
pub fn cancel_gate(has_live: bool, storage_failed: bool, pending: bool, turn_found: bool, is_last: bool, still: bool) -> i64 {
    if !has_live {
        return 1;
    }
    if storage_failed || pending {
        return 2;
    }
    if !turn_found || !is_last || !still {
        return 3;
    }
    0
}

/// The plan answer (0 a plan, 1 'too-long', 2 'gone') -> 0 go, 4 tooLong, 3 notTarget.
pub fn plan_refusal(plan: i64) -> i64 {
    if plan == 1 {
        return 4;
    }
    if plan == 2 {
        return 3;
    }
    0
}

/// cancelSent with a run: 0 none (complete now), 5 set cancelSent and stop, 3 notTarget.
pub fn cancel_active(has_active: bool, has_compaction: bool, active_turn: &str, turn: &str) -> i64 {
    if !has_active {
        return 0;
    }
    if has_compaction || !same(active_turn, turn) {
        return 3;
    }
    5
}

/// completeSendCancel's checks: -1 false without a report, 0 go, 3 notTarget, 6 cancelUnknown, 2 savePending. status 0
/// other, 1 'unknown', 2 one of RUNNING.
pub fn complete_gate(has_live: bool, closing: bool, has_last: bool, last_id: &str, target_turn: &str, turn_id: &str,
                     status: i64, storage_failed: bool, pending: bool, still: bool) -> i64 {
    if !has_live || closing {
        return -1;
    }
    if !has_last || !same(last_id, target_turn) || !same(last_id, turn_id) {
        return 3;
    }
    if status == 1 {
        return 6;
    }
    if storage_failed || pending {
        return 2;
    }
    if status == 2 || !still {
        return 3;
    }
    0
}

/// cancelSentTurn's answer: 0 saved, 7 draftChanged.
pub fn saved_code(saved: bool) -> i64 {
    if saved { 0 } else { 7 }
}

/// Per canceled delegation: 0 not in the live list, 1 mark, 2 mark and stop (running).
pub fn delegation_step(found: bool, running: bool) -> i64 {
    if !found {
        return 0;
    }
    if running { 2 } else { 1 }
}

// ---------------------------------------------------------------- afterSendCancel (421), adoptCancel (430)
pub fn after_report(closing: bool) -> bool {
    !closing
}

pub fn adopt_key_count() -> i64 {
    8
}

pub fn adopt_key(k: i64) -> String {
    let keys: [&str; 8] = ["turns", "pendingAttachments", "relocations", "queue", "engineThreads", "canceledUsage",
                           "lastCanceled", "settingsProposals"];
    String::from(keys[k as usize])
}
