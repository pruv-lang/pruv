// Lair 8bd72631, inputs/delegation.ts.
pub fn digit(c: u8) -> bool { (b'0'..=b'9').contains(&c) }
pub fn lower_hex(c: u8) -> bool { digit(c) || (b'a'..=b'f').contains(&c) }
pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == b'-'; }
    lower_hex(c) || (b'A'..=b'F').contains(&c)
}
pub fn id_ok(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, c)| id_byte(i, c))
}
fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    1
}
pub fn utf16_fits(s: &str, max: i64) -> bool {
    let Ok(max) = usize::try_from(max) else { return false; };
    if s.len() <= max { return true; }
    let mut units = 0;
    for c in s.bytes() {
        let w = width(c);
        if w > max - units { return false; }
        units += w;
    }
    true
}

// delegation.ts:17.
pub fn decision_code(s: &str) -> i64 {
    if s == "accept" { return 1; }
    if s == "decline" { return 2; }
    0
}

// ROLE_IDS in shared/role-policy.ts:9 (LMAPLI-P1).
pub fn role_code(s: &str) -> i64 {
    if s == "research" { return 1; }
    if s == "design" { return 2; }
    if s == "implement" { return 3; }
    if s == "verify" { return 4; }
    if s == "review" { return 5; }
    if s == "chores" { return 6; }
    if s == "debate" { return 7; }
    if s == "docs" { return 8; }
    if s == "translate" { return 9; }
    0
}

// delegation.ts:80–86.
pub fn change_action_code(s: &str) -> i64 {
    if s == "apply" { return 1; }
    if s == "undo" { return 2; }
    if s == "discard" { return 3; }
    if s == "cancel-schedule" { return 4; }
    if s == "schedule-apply" { return 5; }
    0
}

// UTF-16 length in delegation.ts:23.
pub fn task_ok(s: &str) -> bool {
    utf16_fits(s, 20000)
}

// UTF-16 length in inputs/common.ts:42/119.
pub fn folder_ok(s: &str) -> bool {
    utf16_fits(s, 4096)
}

// UTF-16 length in delegation.ts:39.
pub fn version_ok(s: &str) -> bool {
    s.len() > 0 && utf16_fits(s, 200)
}

// Field states: 0 absent, 1 null, 2 expected type, 3 wrong type.
pub fn optional_ok(state: i64, valid: bool) -> bool {
    state == 0 || (state == 2 && valid)
}

pub fn keep(state: i64) -> i64 {
    if state == 0 { return 0; }
    1
}

// Skip states: 0 absent, 1 true, 2 false, 3 other.
pub fn skip_ok(skip: i64) -> bool {
    skip == 0 || skip == 1 || skip == 2
}

pub fn apply_code(skip: i64) -> i64 {
    if skip == 1 { return 2; }
    1
}

pub fn stop_verdict(session: &str, delegation: &str) -> i64 {
    if id_ok(session) && id_ok(delegation) { return 1; }
    0
}

pub fn retry_verdict(session: &str, delegation: &str) -> i64 {
    if id_ok(session) && id_ok(delegation) { return 1; }
    0
}

pub fn release_verdict(session: &str, delegation: &str) -> i64 {
    if id_ok(session) && id_ok(delegation) { return 1; }
    0
}

pub fn steer_verdict(session: &str, turn: &str, steer: &str) -> i64 {
    if id_ok(session) && id_ok(turn) && id_ok(steer) { return 1; }
    0
}

pub fn approval_verdict(session: &str, delegation: &str, approval: &str, decision: i64) -> i64 {
    if id_ok(session) && id_ok(delegation) && id_ok(approval) && (decision == 1 || decision == 2) { return decision; }
    0
}

pub fn view_verdict(session: &str, delegation: &str, action: i64, attempt: &str, skip: i64) -> i64 {
    if action == 1 && id_ok(session) && id_ok(delegation) && id_ok(attempt) && skip_ok(skip) { return apply_code(skip); }
    0
}

pub fn change_verdict(session: &str, delegation: &str, action: i64, attempt: &str, version: &str, skip: i64) -> i64 {
    if !id_ok(session) || !id_ok(delegation) { return 0; }
    if action == 1 {
        if id_ok(attempt) && version_ok(version) && skip_ok(skip) { return apply_code(skip); }
        return 0;
    }
    if action == 2 { return 3; }
    if action == 3 { return 4; }
    if action == 4 { return 5; }
    if action == 5 && id_ok(attempt) { return 6; }
    0
}

// Target codes: 0 absent, 1 retained, 2 plain error, 3 wire error.
// Result: shape error 1, target error 2/3, or 10 plus the keep mask (target adds 32).
pub fn direct_verdict(session: &str, client: &str, task_string: bool, task: &str, role_state: i64, role: i64,
                      mode: i64, folder_state: i64, folder: &str, continuation: i64, timeout: i64, target: i64) -> i64 {
    if !id_ok(session) || !id_ok(client) || !task_string || !task_ok(task)
        || !optional_ok(role_state, 1 <= role && role <= 9) || !optional_ok(mode, true)
        || !(folder_state == 0 || (folder_state == 2 && folder_ok(folder)))
        || !optional_ok(continuation, true) || !optional_ok(timeout, true) { return 1; }
    if target == 2 { return 2; }
    if target == 3 { return 3; }
    let code: i64 = 10 + keep(role_state) + 2 * keep(mode) + 4 * keep(folder_state) + 8 * keep(continuation) + 16 * keep(timeout);
    if target == 1 { return code + 32; }
    code
}
