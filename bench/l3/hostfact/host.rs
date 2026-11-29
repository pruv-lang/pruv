//! Host side of the P10H bundle (crate `hostfact_host`): synchronous G6 host facts for budget and req.
//! The host only answers or performs side effects; every decision stays in Pruv.
//! Test setup (`reset`, `set_*`, `take_trace`) is thread-local state; the facts append to a trace unless
//! `set_trace(false)` (perf lanes: a plain call with no bookkeeping beyond one flag read).
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicPtr, Ordering};

/// One trace entry: (tag, a, b).
pub type Event = (i64, i64, i64);

pub const T_RUNNING: i64 = 1; // running_ids(session = a, settled = b)
pub const T_REENTRY: i64 = 2; // result of the reenter callback (a)
pub const T_QUIET: i64 = 3; // is_quiet(session = a)
pub const T_RELEASE: i64 = 4; // release_held(session = a)
pub const T_TITLE: i64 = 5; // title_obs(s = a)
pub const T_NEXT: i64 = 6; // next_item(s = a, m = b)
pub const T_TEMP: i64 = 7; // is_temporary(item = a)

thread_local! {
    static TRACE_ON: Cell<bool> = const { Cell::new(true) };
    static TRACE: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static RUNNING: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
    static QUIET: Cell<i64> = const { Cell::new(0) };
    static RELEASE: Cell<i64> = const { Cell::new(0) };
    // req grid: the item of (s, m) answers ANSWER from is_temporary, every other item answers 0
    static TARGET: Cell<i64> = const { Cell::new(-1) };
    static ANSWER: Cell<i64> = const { Cell::new(0) };
    static REENTER: Cell<Option<fn() -> i64>> = const { Cell::new(None) };
}

#[inline(always)]
fn log(tag: i64, a: i64, b: i64) {
    if TRACE_ON.with(|t| t.get()) {
        TRACE.with(|t| t.borrow_mut().push((tag, a, b)));
    }
}

/// The item id `next_item(s, m)` returns (fresh observation per item; m < 16).
pub fn item_id(s: i64, m: i64) -> i64 {
    s * 16 + m + 1
}

// ---------------------------------------------------------------- test setup
pub fn reset() {
    TRACE_ON.with(|t| t.set(true));
    TRACE.with(|t| t.borrow_mut().clear());
    RUNNING.with(|t| *t.borrow_mut() = vec![0, 0]);
    QUIET.with(|t| t.set(0));
    RELEASE.with(|t| t.set(0));
    TARGET.with(|t| t.set(-1));
    ANSWER.with(|t| t.set(0));
    REENTER.with(|t| t.set(None));
}
/// The raw answer of running_ids: `[status, n, ids...]` (not validated here).
pub fn set_running(answer: Vec<i64>) {
    RUNNING.with(|t| *t.borrow_mut() = answer);
}
pub fn set_quiet(v: i64) {
    QUIET.with(|t| t.set(v));
}
pub fn set_release(v: i64) {
    RELEASE.with(|t| t.set(v));
}
/// The item of (s, m) answers `temp_pattern` from is_temporary (0 = no match anywhere, 1 = temporary,
/// anything else = an invalid answer); all other items answer 0.
pub fn set_req_grid(s: i64, m: i64, temp_pattern: i64) {
    TARGET.with(|t| t.set(item_id(s, m)));
    ANSWER.with(|t| t.set(temp_pattern));
}
/// Callback run (once, then cleared) inside running_ids; its return value is traced with T_REENTRY.
pub fn set_reenter(cb: Option<fn() -> i64>) {
    REENTER.with(|t| t.set(cb));
}
pub fn set_trace(on: bool) {
    TRACE_ON.with(|t| t.set(on));
}
pub fn take_trace() -> Vec<Event> {
    TRACE.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

// ---------------------------------------------------------------- host facts
#[inline(never)]
pub fn running_ids(session: i64, settled: i64) -> Vec<i64> {
    log(T_RUNNING, session, settled);
    if let Some(cb) = REENTER.with(|t| t.replace(None)) {
        let r = cb();
        log(T_REENTRY, r, 0);
    }
    RUNNING.with(|t| t.borrow().clone())
}

#[inline(never)]
pub fn is_quiet(session: i64) -> i64 {
    log(T_QUIET, session, 0);
    QUIET.with(|t| t.get())
}

#[inline(never)]
pub fn release_held(session: i64) -> i64 {
    log(T_RELEASE, session, 0);
    RELEASE.with(|t| t.get())
}

#[inline(never)]
pub fn next_item(s: i64, m: i64) -> i64 {
    log(T_NEXT, s, m);
    item_id(s, m)
}

#[inline(never)]
pub fn is_temporary(item: i64) -> i64 {
    log(T_TEMP, item, 0);
    if item == TARGET.with(|t| t.get()) {
        ANSWER.with(|t| t.get())
    } else {
        0
    }
}

#[inline(never)]
pub fn title_obs(s: i64) -> i64 {
    log(T_TITLE, s, 0);
    s + 1
}

// ---------------------------------------------------------------- req list/open grid (P10H)
// World of the synchronous req facts (grid.pruv): the host's own session and item lists, the host's isTemporary
// answers (by session index of the current list), and the recorded effects. `rg_observe` is one sessionList
// observation: it answers the count of the current list, which then stays unchanged until the next observation.
// Per-index facts read that list in place; the `ref str ... from(host)` views (R-6p-19) borrow its strings, and the
// checker kills every view at the next io call that is not a view fact, which is the only place the list changes.
// `set_rg_switch(k, list)` makes observation k + 1 and later see `list` (fresh-query gate). Counters always run;
// the trace only when on.
pub const T_SL: i64 = 8; // rg_observe (a = observation number, from 1)
pub const T_RGTEMP: i64 = 9; // rg_is_temporary(i = a)
pub const T_ITEMS: i64 = 10; // rg_items
pub const T_ROW: i64 = 11; // rg_row(j = a, b = 1 bound / 0 none)
pub const T_READ: i64 = 12; // rg_read
pub const T_CANCEL: i64 = 13; // rg_cancelled
pub const T_EXIST: i64 = 14; // rg_existing
pub const T_CREATE: i64 = 15; // rg_create(turns = a)

/// The external binding of a session: engine, thread, forks.
#[derive(Clone, Debug, Default)]
pub struct RgExt {
    pub engine: String,
    pub thread: String,
    pub forks: Vec<String>,
}

/// One session as the host keeps it (the req `Session` shape).
#[derive(Clone, Debug, Default)]
pub struct RgSession {
    pub id: String,
    pub title: String,
    pub temporary: bool,
    pub ext: Option<RgExt>,
    /// terminal cli: (engine, thread)
    pub cli: Option<(Option<String>, String)>,
    /// engine thread slots: (slot key, thread)
    pub slots: Vec<(String, String)>,
}

pub struct RgWorld {
    pub sessions: Vec<RgSession>,
    pub switch_after: Option<(u64, Vec<RgSession>)>,
    /// (thread, title)
    pub items: Vec<(String, String)>,
    pub temp: Vec<bool>,
    pub read_turns: i64,
    pub cancelled: bool,
    pub sessions_fail: bool,
    pub items_fail: bool,
    /// observations after this number fail
    pub fail_after: Option<u64>,
    pub sl_calls: u64,
    pub temp_calls: u64,
    /// (item index, bound session id, title)
    pub rows: Vec<(i64, Option<String>, String)>,
    pub existing: Option<String>,
    pub created: Option<(String, i64)>,
}

impl RgWorld {
    const EMPTY: RgWorld = RgWorld {
        sessions: Vec::new(), switch_after: None, items: Vec::new(), temp: Vec::new(), read_turns: 0,
        cancelled: false, sessions_fail: false, items_fail: false, fail_after: None, sl_calls: 0, temp_calls: 0,
        rows: Vec::new(), existing: None, created: None,
    };
}

thread_local! {
    static RG: RefCell<RgWorld> = const { RefCell::new(RgWorld::EMPTY) };
    static RG_REENTER: Cell<Option<fn() -> i64>> = const { Cell::new(None) };
}

// The grid runner is single-threaded. The view facts read the world through this cached address instead of a
// thread-local lookup per view (macOS TLS access is a call), the way the control reads `&self`.
static RG_PTR: AtomicPtr<RgWorld> = AtomicPtr::new(std::ptr::null_mut());

pub fn rg_reset(sessions: Vec<RgSession>, items: Vec<(String, String)>, temp: Vec<bool>, read_turns: i64) {
    RG.with(|w| {
        *w.borrow_mut() = RgWorld { sessions, items, temp, read_turns, ..RgWorld::EMPTY };
        RG_PTR.store(w.as_ptr(), Ordering::Relaxed);
    });
    RG_REENTER.with(|t| t.set(None));
}
pub fn set_rg_switch(after: u64, sessions: Vec<RgSession>) {
    RG.with(|w| w.borrow_mut().switch_after = Some((after, sessions)));
}
pub fn set_rg_cancelled(v: bool) {
    RG.with(|w| w.borrow_mut().cancelled = v);
}
/// Host failures: every observation, the item list, or every observation after the k-th.
pub fn set_rg_fail(sessions: bool, items: bool, after: Option<u64>) {
    RG.with(|w| {
        let mut w = w.borrow_mut();
        w.sessions_fail = sessions;
        w.items_fail = items;
        w.fail_after = after;
    });
}
/// Callback run (once, then cleared) inside the next rg_observe; its return value is traced with T_REENTRY.
pub fn set_rg_reenter(cb: Option<fn() -> i64>) {
    RG_REENTER.with(|t| t.set(cb));
}
pub fn rg_take() -> RgWorld {
    RG.with(|w| std::mem::replace(&mut *w.borrow_mut(), RgWorld::EMPTY))
}
pub fn rg_counts() -> (u64, u64) {
    RG.with(|w| {
        let w = w.borrow();
        (w.sl_calls, w.temp_calls)
    })
}
/// Clears the recorded effects and counters, keeping the world (perf rounds).
pub fn rg_clear_effects() {
    RG.with(|w| {
        let mut w = w.borrow_mut();
        w.rows.clear();
        w.existing = None;
        w.created = None;
        w.sl_calls = 0;
        w.temp_calls = 0;
    });
}

/// Read access to the world for the in-place facts. No RefCell borrow is held past the call: the facts that
/// change the world (`rg_observe`, effects, test setup) are io calls that end every view first (R-6p-19).
#[inline(always)]
fn world() -> &'static RgWorld {
    let p = RG_PTR.load(Ordering::Relaxed);
    if p.is_null() { RG.with(|w| unsafe { &*w.as_ptr() }) } else { unsafe { &*p } }
}
#[inline(always)]
fn session(i: i64) -> Option<&'static RgSession> {
    world().sessions.get(i as usize)
}
#[inline(always)]
fn view(s: Option<&'static String>) -> &'static str {
    s.map_or("", |s| s.as_str())
}

#[inline(never)]
pub fn rg_observe() -> i64 {
    let n = RG.with(|w| {
        let mut w = w.borrow_mut();
        w.sl_calls += 1;
        w.sl_calls
    });
    log(T_SL, n as i64, 0);
    if let Some(cb) = RG_REENTER.with(|t| t.replace(None)) {
        let r = cb();
        log(T_REENTRY, r, 0);
    }
    RG.with(|w| {
        let mut w = w.borrow_mut();
        if w.sessions_fail || w.fail_after.is_some_and(|k| n > k) {
            return -1;
        }
        if w.switch_after.as_ref().is_some_and(|(k, _)| n > *k) {
            let (_, next) = w.switch_after.take().unwrap();
            w.sessions = next;
        }
        w.sessions.len() as i64
    })
}

/// Bits: 1 temporary, 2 external, 4 terminal cli, 8 cli engine present.
#[inline]
pub fn rg_s_flags(i: i64) -> i64 {
    session(i).map_or(0, |s| {
        i64::from(s.temporary) | (i64::from(s.ext.is_some()) << 1) | (i64::from(s.cli.is_some()) << 2)
            | (i64::from(s.cli.as_ref().is_some_and(|c| c.0.is_some())) << 3)
    })
}
#[inline]
pub fn rg_s_id(i: i64) -> &'static str {
    view(session(i).map(|s| &s.id))
}
#[inline]
pub fn rg_s_title(i: i64) -> &'static str {
    view(session(i).map(|s| &s.title))
}
#[inline]
pub fn rg_ext_engine(i: i64) -> &'static str {
    view(session(i).and_then(|s| s.ext.as_ref()).map(|e| &e.engine))
}
#[inline]
pub fn rg_ext_thread(i: i64) -> &'static str {
    view(session(i).and_then(|s| s.ext.as_ref()).map(|e| &e.thread))
}
#[inline]
pub fn rg_fork_count(i: i64) -> i64 {
    session(i).and_then(|s| s.ext.as_ref()).map_or(0, |e| e.forks.len() as i64)
}
#[inline]
pub fn rg_fork(i: i64, k: i64) -> &'static str {
    view(session(i).and_then(|s| s.ext.as_ref()).and_then(|e| e.forks.get(k as usize)))
}
#[inline]
pub fn rg_cli_engine(i: i64) -> &'static str {
    view(session(i).and_then(|s| s.cli.as_ref()).and_then(|c| c.0.as_ref()))
}
#[inline]
pub fn rg_cli_thread(i: i64) -> &'static str {
    view(session(i).and_then(|s| s.cli.as_ref()).map(|c| &c.1))
}
#[inline]
pub fn rg_slot_count(i: i64) -> i64 {
    session(i).map_or(0, |s| s.slots.len() as i64)
}
#[inline]
pub fn rg_slot_key(i: i64, k: i64) -> &'static str {
    view(session(i).and_then(|s| s.slots.get(k as usize)).map(|p| &p.0))
}
#[inline]
pub fn rg_slot_thread(i: i64, k: i64) -> &'static str {
    view(session(i).and_then(|s| s.slots.get(k as usize)).map(|p| &p.1))
}

#[inline(never)]
pub fn rg_is_temporary(i: i64) -> bool {
    log(T_RGTEMP, i, 0);
    RG.with(|w| {
        let mut w = w.borrow_mut();
        w.temp_calls += 1;
        w.temp.get(i as usize).copied().unwrap_or(false)
    })
}

#[inline(never)]
pub fn rg_items() -> i64 {
    log(T_ITEMS, 0, 0);
    let w = world();
    if w.items_fail { -1 } else { w.items.len() as i64 }
}
#[inline]
pub fn rg_item_thread(j: i64) -> &'static str {
    view(world().items.get(j as usize).map(|p| &p.0))
}
#[inline]
pub fn rg_item_title(j: i64) -> &'static str {
    view(world().items.get(j as usize).map(|p| &p.1))
}

#[inline(never)]
pub fn rg_row(j: i64, i: i64, ttl: &str) {
    log(T_ROW, j, (i >= 0) as i64);
    let id = if i < 0 { None } else { session(i).map(|s| s.id.clone()) };
    let title = ttl.to_string();
    RG.with(|w| w.borrow_mut().rows.push((j, id, title)));
}

#[inline(never)]
pub fn rg_read(_thread: &str) -> i64 {
    log(T_READ, 0, 0);
    RG.with(|w| w.borrow().read_turns)
}

#[inline(never)]
pub fn rg_cancelled() -> bool {
    log(T_CANCEL, 0, 0);
    RG.with(|w| w.borrow().cancelled)
}

#[inline(never)]
pub fn rg_existing(i: i64) {
    log(T_EXIST, 0, 0);
    let id = session(i).map(|s| s.id.clone());
    RG.with(|w| w.borrow_mut().existing = id);
}

#[inline(never)]
pub fn rg_create(thread: &str, turns: i64) {
    log(T_CREATE, turns, 0);
    RG.with(|w| w.borrow_mut().created = Some((thread.to_string(), turns)));
}
