//! LMAP-WQ hand Rust: Lair dc75b4738 src/backend/app-actions.ts hadRunningTurn (433-435), sendStopSummary (442-488), explainReply
//! (1010-1014) and the class method leftoverLine (2789-2804); describeReceived is src/backend/inputs/common.ts 60-64.
//! Same types, fns and loops as root.pruv. Entries write JSON text in one pass into one `String` (keys in a fixed order);
//! `leftover_line` returns the raw sentence. Host (not ported): `wire` / `wireLocal` rendering (the entries pick the wire key and
//! its count / place args; the host renders `message` and the `base` / `baseEn` args of `sendWithHeld` from the picked base),
//! `describeReceived`'s `typeof` reads (the host passes a `Recv`), the `typeof ... === 'string'` reads (`Option<String>`),
//! the `Session` object (`has_target`, `queue`, `turns`), the passthrough `result` / `reply` (the entries answer `{"unchanged":true}`).
//! Writer fns copied read-only from bench/l3/updview (LMAP-WP) / delegview (LMAP-WJ).


pub enum Name { Send, Stop, Other }
pub enum Lang { Ko, En }
pub enum MergeAction { Merge, SyncBase, Other }
pub enum Outcome { Partial, Conflict, Other }
pub enum RKind { Aborted, Timeout, Obj }
pub enum Recv { Str(String), Array(usize), Null, Kind(String) }
pub struct QItem { pub id: String, pub state: String }
pub struct Steer { pub id: String, pub status: String }
pub struct Turn { pub id: String, pub status: String, pub steers: Vec<Steer> }

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
}

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
}

// Decimal digits of a count through a 20-byte stack buffer.
fn uint_val(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

const UNCHANGED: &str = "{\"unchanged\":true}";

// hadRunningTurn: a turn that is running, waiting for approval or stopping.
pub fn had_running_turn(turns: &[Turn]) -> bool {
    for t in turns {
        if t.status == "running" || t.status == "waiting-approval" || t.status == "stopping" { return true; }
    }
    false
}

fn count_state(queue: &[QItem], state: &str) -> usize {
    let mut n = 0;
    for q in queue { if q.state == state { n += 1; } }
    n
}

// The picked wire text `{key[, args:{name:n}]}`; `arg` is the arg name, empty for none.
fn push_wire(out: &mut String, suffix: &str, arg: &str, n: usize) {
    lit(out, "{\"key\":\"wireWork.appAction.");
    lit(out, suffix);
    lit(out, "\"");
    if !arg.is_empty() {
        lit(out, ",\"args\":{\"");
        lit(out, arg);
        lit(out, "\":");
        uint_val(out, n);
        lit(out, "}");
    }
    lit(out, "}");
}

// withHeld: when other items are held the sentence is `sendWithHeld{held}` around the picked base.
fn push_said(out: &mut String, wrap: bool, held: usize, suffix: &str, arg: &str, n: usize) {
    lit(out, "},\"i18n\":");
    if wrap {
        push_wire(out, "sendWithHeld", "held", held);
        lit(out, ",\"base\":");
    }
    push_wire(out, suffix, arg, n);
    lit(out, "}");
}

fn push_held_count(out: &mut String, held: usize) {
    if held > 0 { lit(out, ",\"heldCount\":"); uint_val(out, held); }
}

// First queue entry with the id: Lair's `queue.find`, whose `indexOf` is the same entry.
fn queue_index(queue: &[QItem], id: &str) -> Option<usize> {
    for (i, q) in queue.iter().enumerate() { if q.id == id { return Some(i); } }
    None
}

fn turn_index(turns: &[Turn], id: &str) -> Option<usize> {
    for (i, t) in turns.iter().enumerate() { if t.id == id { return Some(i); } }
    None
}

fn steer_index(steers: &[Steer], id: &str) -> Option<usize> {
    for (i, s) in steers.iter().enumerate() { if s.id == id { return Some(i); } }
    None
}

// The first turn that has a steer with the id.
fn steered_index(turns: &[Turn], id: &str) -> Option<usize> {
    for (i, t) in turns.iter().enumerate() { if steer_index(&t.steers, id).is_some() { return Some(i); } }
    None
}

fn push_stop(out: &mut String, queue: &[QItem], was_running: bool) {
    let (pending, held, waiting) = (count_state(queue, "pending"), count_state(queue, "held"), count_state(queue, "waiting"));
    let queue_held = held > 0 || (was_running && pending > 0);
    let held_after = held + if was_running { pending } else { 0 };
    lit(out, if was_running { ",\"stopped\":true" } else { ",\"stopped\":false" });
    lit(out, ",\"queue\":{\"pending\":");
    uint_val(out, pending);
    lit(out, ",\"held\":");
    uint_val(out, held);
    lit(out, ",\"waiting\":");
    uint_val(out, waiting);
    lit(out, if queue_held { "},\"queueHeld\":true" } else { "},\"queueHeld\":false" });
    if was_running {
        if queue_held { push_said(out, false, 0, "stopDoneHeld", "count", held_after); } else { push_said(out, false, 0, "stopDone", "", 0); }
    } else if held > 0 {
        push_said(out, false, 0, "stopNoneHeld", "count", held);
    } else {
        push_said(out, false, 0, "stopNone", "", 0);
    }
}

fn push_send(out: &mut String, queue: &[QItem], turns: &[Turn], request_id: &str) {
    let held = count_state(queue, "held");
    let wrap = held > 0;
    if !request_id.is_empty() {
        if let Some(i) = queue_index(queue, request_id) {
            let item = &queue[i];
            lit(out, ",\"status\":\"queued\",\"queueItemId\":");
            text_val(out, &item.id);
            lit(out, ",\"queueState\":");
            text_val(out, &item.state);
            lit(out, ",\"queueLength\":");
            uint_val(out, queue.len());
            push_held_count(out, held);
            if item.state == "waiting" { push_said(out, wrap, held, "sendWaiting", "", 0); }
            else if item.state == "held" { push_said(out, false, held, "sendHeld", "", 0); }
            else { push_said(out, wrap, held, "sendPending", "place", i + 1); }
            return;
        }
        if let Some(i) = turn_index(turns, request_id) {
            lit(out, ",\"status\":\"started\",\"turnId\":");
            text_val(out, &turns[i].id);
            push_held_count(out, held);
            push_said(out, wrap, held, "sendStarted", "", 0);
            return;
        }
        if let Some(i) = steered_index(turns, request_id) {
            let turn = &turns[i];
            let state = &turn.steers[steer_index(&turn.steers, request_id).unwrap()].status;
            lit(out, ",\"status\":\"steered\",\"turnId\":");
            text_val(out, &turn.id);
            if !state.is_empty() { lit(out, ",\"steerState\":"); text_val(out, state); }
            push_held_count(out, held);
            if state == "unknown" { push_said(out, wrap, held, "sendSteerUnknown", "", 0); }
            else if state == "accepted" || state == "delivered" { push_said(out, wrap, held, "sendSteerAdded", "", 0); }
            else { push_said(out, wrap, held, "sendSteerSending", "", 0); }
            return;
        }
    }
    lit(out, ",\"status\":\"unknown\"");
    push_held_count(out, held);
    push_said(out, wrap, held, "sendUnknown", "", 0);
}

// sendStopSummary: `{"unchanged":true}`, or `{"result":{ok,sessionId,...},"i18n":wire[,"base":wire]}` (the host adds `message`).
pub fn send_stop_summary(has_target: bool, queue: &[QItem], turns: &[Turn], name: &Name, session_id: &Option<String>, request_id: &Option<String>,
                         fallback_id: &str, was_running: bool) -> String {
    let stop = match name { Name::Stop => true, Name::Send => false, Name::Other => return UNCHANGED.to_string() };
    if !has_target { return UNCHANGED.to_string(); }
    let mut out = String::with_capacity(512 + 64 * queue.len());
    lit(&mut out, "{\"result\":{\"ok\":true,\"sessionId\":");
    match session_id { Some(s) => text_val(&mut out, s), None => text_val(&mut out, fallback_id) }
    if stop {
        push_stop(&mut out, queue, was_running);
    } else {
        match request_id { Some(r) => push_send(&mut out, queue, turns, r), None => push_send(&mut out, queue, turns, "") }
    }
    out
}

// describeReceived as a JSON string value.
fn push_received(out: &mut String, r: &Recv) {
    match r {
        Recv::Str(t) => { lit(out, "\"string("); uint_val(out, units(t)); lit(out, ")\""); }
        Recv::Array(n) => { lit(out, "\"array("); uint_val(out, *n); lit(out, ")\""); }
        Recv::Null => lit(out, "\"null\""),
        Recv::Kind(k) => text_val(out, k),
    }
}

fn key_is(key: &Option<String>, want: &str) -> bool {
    match key { Some(k) => k == want, None => false }
}

// explainReply: `{"unchanged":true}`, or the `delegationGoneDetail` wire text for a finished / unknown delegation stop.
pub fn explain_reply(name: &str, session_id: &Recv, delegation_id: &Recv, kind: &RKind, ok: bool, key: &Option<String>) -> String {
    let obj = match kind { RKind::Obj => true, RKind::Aborted => false, RKind::Timeout => false };
    if !obj || ok || name != "request.stop-delegation" || !key_is(key, "wireWork.stop.delegationGone") { return UNCHANGED.to_string(); }
    let mut out = String::with_capacity(160);
    lit(&mut out, "{\"key\":\"wireWork.aiResult.delegationGoneDetail\",\"args\":{\"sessionId\":");
    push_received(&mut out, session_id);
    lit(&mut out, ",\"delegationId\":");
    push_received(&mut out, delegation_id);
    lit(&mut out, "}}");
    out
}

fn tx(lang: &Lang, ko: &str, en: &str) -> String {
    match lang { Lang::Ko => ko.to_string(), Lang::En => en.to_string() }
}

// leftoverLine: the state line left after a failed plan step; raw text.
pub fn leftover_line(merge: &MergeAction, dirty: usize, outcome: &Outcome, entry_name: &str, backup_dir: &Option<String>, lang: &Lang) -> Option<String> {
    match merge {
        MergeAction::Merge => {
            let kept = if dirty > 0 { tx(lang, " 합치기 전 자동 커밋은 작업트리에 남아 있을 수 있습니다.", " The automatic commit made in the worktree before merging may remain.") } else { String::new() };
            let mut out = match outcome {
                Outcome::Partial => tx(lang, "원본에 복구가 필요합니다. 결과의 status 를 확인하세요.", "The source needs recovery; see status in the result."),
                Outcome::Conflict => tx(lang, "원본은 합치기 전 상태로 돌렸습니다.", "The source was restored to its state before merging."),
                Outcome::Other => tx(lang, "원본은 합치기 전 상태로 돌렸습니다.", "The source was restored to its state before merging."),
            };
            out.push_str(&kept);
            Some(out)
        }
        MergeAction::SyncBase => Some(match outcome {
            Outcome::Conflict => tx(lang, "기준 받기 충돌이 그 작업트리에 남아 있습니다. 충돌을 풀고 커밋해야 합니다.", "The sync conflict remains in that worktree; resolve and commit it."),
            Outcome::Partial => tx(lang, "그 작업트리는 기준 받기 전 상태입니다.", "That worktree is in its state before syncing."),
            Outcome::Other => tx(lang, "그 작업트리는 기준 받기 전 상태입니다.", "That worktree is in its state before syncing."),
        }),
        MergeAction::Other => {
            if entry_name != "request.copy-change" { return None; }
            match backup_dir {
                Some(dir) => Some(match lang {
                    Lang::Ko => format!("이미 쓴 파일은 그대로 남고 백업은 {dir} 에 있습니다."),
                    Lang::En => format!("Files already written stay; the backup is at {dir}."),
                }),
                None => None,
            }
        }
    }
}
