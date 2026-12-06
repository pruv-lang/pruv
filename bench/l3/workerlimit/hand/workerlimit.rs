// LMAP-OM: Lair ea9c703a src/backend/worker-limit.ts and src/backend/delegation/worker-account.ts, the pure ladders only.
// Hand Rust twin of root.pruv: same fns, same order. Codes and flags come from the host (see README).

// engine: 0 codex, 1 grok, 2 any other engine (claude text classifiers); err_kind: 0 EngineFailure, 1 not an Error /
// AbortError / WorkerTimeoutError, 2 any other Error; failure: 0 other, 1 usage-limit, 2 retry-later.
// result: 0 none, 1 usage-limit, 2 overloaded.
pub fn worker_limit_reason(engine: i64, err_kind: i64, failure: i64, cause_overloaded: bool, text_usage: bool, text_overloaded: bool) -> i64 {
    if err_kind == 0 {
        if failure == 1 {
            return 1;
        } else if failure == 2 && cause_overloaded {
            return 2;
        }
        return 0;
    }
    if err_kind == 1 {
        return 0;
    }
    if engine == 0 {
        return 0;
    }
    if text_usage {
        return 1;
    } else if text_overloaded {
        return 2;
    }
    0
}

// the credits triple compare of limitEventState (l30): any of hasCredits / unlimited / balance differs from the current ones
pub fn credits_changed(has_event: bool, ev_has: bool, ev_unlimited: bool, ev_balance: &str, ev_balance_present: bool,
    now_present: bool, now_has: bool, now_unlimited: bool, now_balance: &str, now_balance_present: bool) -> bool {
    if !has_event {
        return false;
    }
    if !now_present {
        return true;
    }
    if ev_has != now_has || ev_unlimited != now_unlimited {
        return true;
    }
    if ev_balance_present != now_balance_present {
        return true;
    }
    if !ev_balance_present {
        return false;
    }
    let a = ev_balance.as_bytes();
    let b = now_balance.as_bytes();
    if a.len() != b.len() {
        return true;
    }
    let mut i: usize = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return true;
        }
        i = i + 1;
    }
    false
}

// state: 0 ready, 1 usage-limit, 2 other; status: 0 none, 1 allowed, 2 allowed_warning, 3 rejected.
// result: 0 keep next, 1 rejected (usage-limit, no reset time), 2 rejected with limitResetsAt, 3 allowed release
// (usage-limit becomes ready), 4 allowed release (state kept).
pub fn limit_event_verdict(state: i64, status: i64, resets_at_present: bool, live_evidence: bool) -> i64 {
    if status == 3 {
        if resets_at_present {
            return 2;
        }
        return 1;
    }
    if status != 1 || (state != 1 && !live_evidence) {
        return 0;
    }
    if state == 1 {
        return 3;
    }
    4
}

// result: 0 undefined, 1 usage-limit without windows, 2 usage-limit with the error windows merged
pub fn worker_limit_state_verdict(has_previous: bool, previous_state: i64, engine: i64, reason: i64, has_windows: bool) -> i64 {
    if !has_previous || reason != 1 {
        return 0;
    }
    if engine == 1 && !has_windows {
        return 0;
    }
    if !has_windows {
        if previous_state == 1 {
            return 0;
        }
        return 1;
    }
    2
}

// state: 0 other, 1 login-required, 2 missing / unsupported-version; `blocks` is the host's limitBlocksPicked /
// limitBlocksNoCredits answer. result: 0 default account (no id), 1 login removed, 2 no such account, 3 account blocked,
// 4 login required, 5 limited, 6 engine unusable, 7 pick the ref, 8 pick the ref pinned by the main turn.
pub fn resolve_account_verdict(has_id: bool, login_blocked: bool, found: bool, engine_match: bool, blocked: bool, state: i64,
    blocks: bool, same_as_main: bool) -> i64 {
    if !has_id {
        if login_blocked {
            return 1;
        } else if blocks {
            return 5;
        }
        return 0;
    }
    if !found || !engine_match {
        return 2;
    }
    if blocked {
        return 3;
    }
    if state == 1 {
        return 4;
    }
    if blocks {
        return 5;
    }
    if state == 2 {
        return 6;
    }
    if same_as_main {
        return 8;
    }
    7
}
