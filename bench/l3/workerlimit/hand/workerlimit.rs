// Lair fc7754176 worker limit and worker-account decisions. Classifiers and credentials stay in the host.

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

#[derive(PartialEq, Eq)]
pub enum Status { Ready, LoginRequired, Limited, Missing, Unsupported, Checking, Unknown }

pub struct Detail {
    pub ko: String,
    pub en: String,
}

pub struct Readiness {
    pub engine: String,
    pub name: String,
    pub blocked: bool,
    pub blocked_detail: Option<Detail>,
    pub status: Status,
    pub detail: Option<Detail>,
    pub credit_use: bool,
    pub blocks_without_credits: bool,
    pub blocks_with_credits: bool,
}

pub enum AccountDecision {
    Default,
    Missing(String, String),
    Unavailable(String, String, String),
    Picked(String, String),
    RefError,
}

fn unavailable(name: &str, detail: &Option<Detail>, fallback_ko: &str, fallback_en: &str) -> AccountDecision {
    match detail {
        Some(text) => AccountDecision::Unavailable(name.to_owned(), text.ko.clone(), text.en.clone()),
        None => AccountDecision::Unavailable(name.to_owned(), fallback_ko.to_owned(), fallback_en.to_owned()),
    }
}

fn limited(name: &str) -> AccountDecision {
    AccountDecision::Unavailable(name.to_owned(), "사용 한도에 도달했습니다".to_owned(), "usage limit reached".to_owned())
}

pub fn resolve_account_verdict(account_id: &str, engine: &str, label: &str, removed: bool, use_credits: bool,
    default_credit_use: bool, default_blocks_without: bool, default_blocks_with: bool,
    readiness: &Option<Readiness>, main_account: &str, turn: &str) -> AccountDecision {
    if account_id.is_empty() {
        if removed {
            return AccountDecision::Unavailable(label.to_owned(), "엔진 로그인이 제거되었습니다".to_owned(), "engine login was removed".to_owned());
        }
        if (use_credits && default_credit_use && default_blocks_with)
            || (!(use_credits && default_credit_use) && default_blocks_without) {
            return limited(label);
        }
        return AccountDecision::Default;
    }
    match readiness {
        Some(ready) => {
            if ready.engine != engine {
                return AccountDecision::Missing(account_id.to_owned(), engine.to_owned());
            }
            let name = &ready.name;
            if ready.blocked {
                return unavailable(name, &ready.blocked_detail, "계정이 차단되었습니다", "account blocked");
            }
            if ready.status == Status::LoginRequired {
                return AccountDecision::Unavailable(name.clone(), "로그인이 필요합니다".to_owned(), "login required".to_owned());
            }
            if (use_credits && ready.credit_use && ready.blocks_with_credits)
                || (!(use_credits && ready.credit_use) && ready.blocks_without_credits) {
                return limited(name);
            }
            if ready.status == Status::Missing || ready.status == Status::Unsupported {
                return unavailable(name, &ready.detail, "엔진을 사용할 수 없습니다", "engine unavailable");
            }
            let pinned = main_account == account_id;
            if ::account_host::lookup_account_ref(account_id, turn, pinned) {
                return AccountDecision::Picked(account_id.to_owned(), name.clone());
            }
            AccountDecision::RefError
        }
        None => AccountDecision::Missing(account_id.to_owned(), engine.to_owned()),
    }
}
