// LMAP-K hand Rust (written first): six backend policy flags of Lair 657ef63e. No IO, no settings reads: the
// settings and records come in as scalar records, with a JSON `null` and a missing field decoded into separate
// variants at the boundary (README.md). root.pruv has the same structure.
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helper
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

// ---------------------------------------------------------------- backend/first-run-route.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route { Local, Remote }

/// `FirstRunRecord.route`: the field is missing (old record), written as `null` (went back), or a route.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RouteField { Missing, Null, Set(Route) }

/// `firstRunRoute(record)`: a written route (null included) stands; only a record without the field is guessed from
/// the step, the trusted root and the first request (any present value of the two counts).
pub fn first_run_route(route: RouteField, step: i64, has_trusted_root: bool, has_first_request: bool) -> Option<Route> {
    match route {
        RouteField::Null => { return None; }
        RouteField::Set(r) => { return Some(r); }
        RouteField::Missing => {}
    }
    if step > 1 || has_trusted_root || has_first_request {
        return Some(Route::Local);
    }
    None
}

// ---------------------------------------------------------------- backend/schedules.ts
/// `runsReached(item)`: `max_runs` is `item.stop?.maxRuns` (None when stop or the field is missing),
/// `started_runs` is `item.startedRuns` (None when missing, counts as 0).
pub fn runs_reached(max_runs: Option<i64>, started_runs: Option<i64>) -> bool {
    match max_runs {
        Some(limit) => {
            let mut started = 0;
            match started_runs {
                Some(v) => { started = v; }
                None => {}
            }
            started >= limit
        }
        None => false,
    }
}

// ---------------------------------------------------------------- backend/recovery-turn.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RecoveryKind { Resume, LimitWait, Fallback, Overload, Account }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnLimit { Stop, Wait, Fallback }

/// The three scalar fields of `RecoverySettings` the decision reads (`order` is not read).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RecoverySettings { pub auto_resume: bool, pub on_limit: OnLimit, pub overload_fallback: bool }

/// `recoveryAllowed(kind, settings)`.
pub fn recovery_allowed(kind: RecoveryKind, settings: RecoverySettings) -> bool {
    match kind {
        RecoveryKind::Resume => settings.auto_resume,
        RecoveryKind::LimitWait => match settings.on_limit {
            OnLimit::Wait => true,
            OnLimit::Stop => false,
            OnLimit::Fallback => false,
        },
        RecoveryKind::Fallback => match settings.on_limit {
            OnLimit::Fallback => true,
            OnLimit::Stop => false,
            OnLimit::Wait => false,
        },
        RecoveryKind::Overload => settings.overload_fallback,
        RecoveryKind::Account => true,
    }
}

// ---------------------------------------------------------------- backend/codex-home.ts
/// A store value: missing (`undefined`), `null`, or a written string (any text, not only the four known words).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StoreField { Missing, Null, Set(String) }

/// `codexStoreBlocked(store)`: the effective setting is exactly `keyring` or `ephemeral`.
pub fn codex_store_blocked(store: &StoreField) -> bool {
    match store {
        StoreField::Set(s) => same(s, "keyring") || same(s, "ephemeral"),
        StoreField::Missing => false,
        StoreField::Null => false,
    }
}

/// `codexManagedStoreBlocked(store)`: a managed requirement that names anything but `file` blocks, `null` included;
/// only a missing requirement does not.
pub fn codex_managed_store_blocked(store: &StoreField) -> bool {
    match store {
        StoreField::Set(s) => !same(s, "file"),
        StoreField::Missing => false,
        StoreField::Null => true,
    }
}

// ---------------------------------------------------------------- backend/budget-ref.ts
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BudgetRef { pub session_id: String, pub budget_id: String }

/// `sameBudgetRef(a, b)`: both missing is the same; otherwise both present with byte-equal ids.
pub fn same_budget_ref(a: &Option<BudgetRef>, b: &Option<BudgetRef>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => same(&x.session_id, &y.session_id) && same(&x.budget_id, &y.budget_id),
            None => false,
        },
        None => match b {
            Some(_) => false,
            None => true,
        },
    }
}

// ---------------------------------------------------------------- harness drivers (codes in, code out)
fn route_field(code: i64, route: i64) -> RouteField {
    if code == 0 {
        return RouteField::Missing;
    }
    if code == 1 {
        return RouteField::Null;
    }
    if route == 0 { RouteField::Set(Route::Local) } else { RouteField::Set(Route::Remote) }
}

/// route code 0 missing, 1 null, else set (route 0 local, 1 remote). Result 0 null, 1 local, 2 remote.
pub fn first_run_test(code: i64, route: i64, step: i64, has_trusted_root: bool, has_first_request: bool) -> i64 {
    match first_run_route(route_field(code, route), step, has_trusted_root, has_first_request) {
        Some(Route::Local) => 1,
        Some(Route::Remote) => 2,
        None => 0,
    }
}

/// Presence flags carry the missing fields; the value is read only when present.
pub fn runs_test(has_max: bool, max_runs: i64, has_started: bool, started_runs: i64) -> bool {
    let mut limit: Option<i64> = None;
    if has_max {
        limit = Some(max_runs);
    }
    let mut started: Option<i64> = None;
    if has_started {
        started = Some(started_runs);
    }
    runs_reached(limit, started)
}

/// kind 0..4 resume, limit-wait, fallback, overload, account; on_limit 0..2 stop, wait, fallback.
pub fn recovery_test(kind: i64, auto_resume: bool, on_limit: i64, overload_fallback: bool) -> bool {
    let mut k = RecoveryKind::Account;
    if kind == 0 { k = RecoveryKind::Resume; } else if kind == 1 { k = RecoveryKind::LimitWait; }
    else if kind == 2 { k = RecoveryKind::Fallback; } else if kind == 3 { k = RecoveryKind::Overload; }
    let mut l = OnLimit::Fallback;
    if on_limit == 0 { l = OnLimit::Stop; } else if on_limit == 1 { l = OnLimit::Wait; }
    recovery_allowed(k, RecoverySettings { auto_resume, on_limit: l, overload_fallback })
}

fn store_field(code: i64, text: &str) -> StoreField {
    if code == 0 {
        return StoreField::Missing;
    }
    if code == 1 {
        return StoreField::Null;
    }
    StoreField::Set(String::from(text))
}

/// store code 0 missing, 1 null, else the text. Result store*10 + managed (each 0/1).
pub fn codex_test(code: i64, text: &str) -> i64 {
    let f = store_field(code, text);
    let mut v = 0;
    if codex_store_blocked(&f) {
        v = 10;
    }
    if codex_managed_store_blocked(&f) {
        v += 1;
    }
    v
}

pub fn budget_test(has_a: bool, a_session: &str, a_budget: &str, has_b: bool, b_session: &str, b_budget: &str) -> bool {
    let mut a: Option<BudgetRef> = None;
    if has_a {
        a = Some(BudgetRef { session_id: String::from(a_session), budget_id: String::from(a_budget) });
    }
    let mut b: Option<BudgetRef> = None;
    if has_b {
        b = Some(BudgetRef { session_id: String::from(b_session), budget_id: String::from(b_budget) });
    }
    same_budget_ref(&a, &b)
}
