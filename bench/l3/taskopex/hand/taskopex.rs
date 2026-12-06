// LMAP-ON: Lair ea9c703a src/backend/automation/task-browser.ts, the pure call plan, sent values and refusal ladders only.
// Hand Rust twin of root.pruv: same fns, same order. Ops, sent values and refusals are codes (see README).

// op: 0 read, 1 click, 2 fill, 3 press, 4 goto, 5 screenshot, 6 handoff-show, 7 evaluate, 8 fetch, 9 wait, 10 windows,
// 11 clipboard, 12 hotkey, 13 cookies, 14 clear-site-data. TASK_OP_MUTATES as a fn (any other code: false).
pub fn op_mutates(op: i64) -> bool {
    op == 1 || op == 2 || op == 3 || op == 4 || op == 7 || op == 8 || op == 14
}

// TASK_NATIVE_OPS: windows, clipboard, hotkey.
pub fn op_native(op: i64) -> bool {
    op == 10 || op == 11 || op == 12
}

// l66: a wait with an expression runs in the page world, so it counts as mutating.
pub fn op_mutating(op: i64, has_expression: bool) -> bool {
    op_mutates(op) || (op == 9 && has_expression)
}

// l68-69: wait = (timeoutMs ?? waitMs) + grace; goto / handoff-show 60 s; any other op 30 s.
pub fn op_ms(op: i64, has_timeout: bool, timeout_ms: usize) -> usize {
    if op == 9 {
        if has_timeout {
            return timeout_ms + 5000;
        }
        return 65000;
    }
    if op == 4 || op == 6 {
        return 60000;
    }
    30000
}

// l80: the timer waits ms plus the reply grace for a mutating op.
pub fn timer_ms(op: i64, has_expression: bool, has_timeout: bool, timeout_ms: usize) -> usize {
    if op_mutating(op, has_expression) {
        return op_ms(op, has_timeout, timeout_ms) + 5000;
    }
    op_ms(op, has_timeout, timeout_ms)
}

// l62-63: 0 send the call, 1 no-desktop, 2 closing.
pub fn call_refusal(has_sender: bool, aborted: bool) -> i64 {
    if !has_sender {
        return 1;
    }
    if aborted {
        return 2;
    }
    0
}

// sent values: 0 false, 1 true, 2 'unknown'. l27: unknown only for a mutating op that was already posted.
pub fn cancel_sent(mutating: bool, posted: bool) -> i64 {
    if mutating && posted {
        return 2;
    }
    0
}

// l73-76: 0 finish now with closing / sent false, 3 keep waiting for the desktop's answer (mutating).
pub fn abort_action(mutating: bool) -> i64 {
    if mutating {
        return 3;
    }
    0
}

// l79: the timeout answer's sent value.
pub fn timeout_sent(mutating: bool) -> i64 {
    if mutating {
        return 2;
    }
    0
}

// l56: a result is taken only with kind task-op-result, a string callId and a boolean ok.
pub fn receive_accepts(is_result: bool, call_id_string: bool, ok_boolean: bool) -> bool {
    is_result && call_id_string && ok_boolean
}

// l57: kind 0 sent === true, 1 sent === false, 2 'unknown', 3 anything else (read as 'unknown').
pub fn receive_sent(kind: i64) -> i64 {
    if kind == 0 {
        return 1;
    }
    if kind == 1 {
        return 0;
    }
    2
}

// l116-120: 0 send, 1 closing, 2 not-found, 3 waiting-human. `has_target` is deps.target(..) !== undefined.
pub fn op_refusal(aborted: bool, has_target: bool, op: i64, held: bool) -> i64 {
    if aborted {
        return 1;
    }
    if !has_target && !op_native(op) {
        return 2;
    }
    if held {
        return 3;
    }
    0
}
