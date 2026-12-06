#[derive(Default)]
pub struct Segs {
    pub sessions: Vec<String>,
    pub turns: Vec<String>,
    pub started: Vec<i64>,
    pub delegations: Vec<i64>,
    pub ended: Vec<i64>,
    pub noticed: Vec<i64>,
    pub timers: Vec<i64>,
    pub generations: Vec<i64>,
    pub dropped: Vec<i64>,
    pub generation: i64,
    pub code: i64,
}

pub fn segs_new() -> Segs {
    Segs::default()
}

fn find(turns: &[String], turn: &str) -> usize {
    turns.iter().position(|id| id == turn).unwrap_or(turns.len())
}

fn write_int(mut values: Vec<i64>, i: usize, value: i64) -> Vec<i64> {
    values[i] = value;
    values
}

fn copy_text(text: &str) -> String {
    text.to_owned()
}

fn selected(s: &Segs, i: usize, slot: usize, session: &str, mode: i64) -> bool {
    let matches = s.sessions[i] == session;
    i == slot || mode == 3 || (mode == 2 && matches)
        || (mode == 1 && matches && s.ended[i] != 0 && s.timers[i] == 0)
}

fn sweep(mut s: Segs, slot: usize, session: &str, mode: i64) -> Segs {
    if !(0..s.turns.len()).any(|i| selected(&s, i, slot, session, mode)) {
        return s;
    }
    let mut out = Segs {
        generation: s.generation, code: s.code,
        dropped: std::mem::take(&mut s.dropped),
        ..segs_new()
    };
    for i in 0..s.turns.len() {
        if selected(&s, i, slot, session, mode) {
            if s.timers[i] != 0 {
                out.dropped.push(s.generations[i]);
            }
        } else {
            out.sessions.push(copy_text(&s.sessions[i]));
            out.turns.push(copy_text(&s.turns[i]));
            out.started.push(s.started[i]);
            out.delegations.push(s.delegations[i]);
            out.ended.push(s.ended[i]);
            out.noticed.push(s.noticed[i]);
            out.timers.push(s.timers[i]);
            out.generations.push(s.generations[i]);
        }
    }
    out
}

pub fn begin(mut s: Segs, session: &str, turn: &str, now_ms: i64) -> Segs {
    let i = find(&s.turns, turn);
    if i < s.turns.len() {
        s = sweep(s, i, "", 0);
    }
    s = sweep(s, usize::MAX, session, 1);
    s.generation += 1;
    s.sessions.push(copy_text(session));
    s.turns.push(copy_text(turn));
    s.started.push(now_ms);
    s.delegations.push(0);
    s.ended.push(0);
    s.noticed.push(0);
    s.timers.push(1);
    s.generations.push(s.generation);
    s.code = s.generation;
    s
}

pub fn limit_reached(started: i64, now_ms: i64, delegations: i64) -> bool {
    delegations >= 24 || (started <= i64::MAX - 7_200_000 && now_ms >= started + 7_200_000)
}

pub fn timer_fire(mut s: Segs, turn: &str, generation: i64) -> Segs {
    let i = find(&s.turns, turn);
    s.code = 0;
    if i < s.turns.len() && s.generations[i] == generation {
        s.timers = write_int(s.timers, i, 0);
        if s.noticed[i] == 0 {
            s.noticed = write_int(s.noticed, i, 1);
            s.ended = write_int(s.ended, i, 1);
            s.code = 1;
        }
    }
    s
}

pub fn over(mut s: Segs, turn: &str, now_ms: i64) -> Segs {
    let i = find(&s.turns, turn);
    s.code = 0;
    if i < s.turns.len() {
        if s.ended[i] == 0 && limit_reached(s.started[i], now_ms, s.delegations[i]) {
            s.ended = write_int(s.ended, i, 1);
        }
        s.code = s.ended[i];
    }
    s
}

pub fn refused(mut s: Segs, turn: &str) -> Segs {
    let i = find(&s.turns, turn);
    s.code = 0;
    if i < s.turns.len() {
        s.noticed = write_int(s.noticed, i, 1);
    }
    s
}

pub fn counted(mut s: Segs, turn: &str) -> Segs {
    let i = find(&s.turns, turn);
    s.code = 0;
    if i < s.turns.len() && s.delegations[i] < i64::MAX {
        let next = s.delegations[i] + 1;
        s.delegations = write_int(s.delegations, i, next);
    }
    s
}

pub fn release(mut s: Segs, turn: &str) -> Segs {
    let i = find(&s.turns, turn);
    s.code = 0;
    if i < s.turns.len() {
        if s.ended[i] == 0 {
            s = sweep(s, i, "", 0);
        } else {
            if s.timers[i] != 0 {
                s.dropped.push(s.generations[i]);
            }
            s.timers = write_int(s.timers, i, 0);
        }
    }
    s
}

pub fn take(mut s: Segs, turn: &str) -> Segs {
    let i = find(&s.turns, turn);
    s.code = 0;
    if i < s.turns.len() {
        s.code = s.ended[i];
        s = sweep(s, i, "", 0);
    }
    s
}

pub fn forget(mut s: Segs, session: &str) -> Segs {
    s.code = 0;
    sweep(s, usize::MAX, session, 2)
}

pub fn dispose(mut s: Segs) -> Segs {
    s.code = 0;
    sweep(s, usize::MAX, "", 3)
}

pub fn seg_code(s: &Segs) -> i64 {
    s.code
}

pub fn dropped_count(s: &Segs) -> i64 {
    s.dropped.len() as i64
}

pub fn dropped_handle(s: &Segs, index: i64) -> i64 {
    s.dropped[index as usize]
}

pub fn take_dropped(mut s: Segs) -> Segs {
    s.dropped.clear();
    s
}

pub fn notice_ok(has_target: bool, turn_matches: bool, is_claude: bool, steers: usize) -> bool {
    has_target && turn_matches && !(is_claude && steers + 2 > 32)
}

pub fn continue_code(ended: bool, busy: bool, completed: bool, has_execution: bool, plan: bool, copied: bool, imported: bool, temporary: bool, run_as: bool, unavailable: bool, last_turn: bool, request_scoped: bool, engine_same: bool, mode_same: bool, has_budget: bool, budget_found: bool, budget_open: bool, budget_stopped: bool, waiting: bool) -> i64 {
    if !ended || busy { return 1; }
    if !completed || !has_execution || plan { return 2; }
    if copied || imported || temporary || run_as || unavailable { return 3; }
    if !last_turn { return 4; }
    if !request_scoped && (!engine_same || !mode_same) { return 5; }
    if has_budget && (!budget_found || !budget_open || budget_stopped) { return 6; }
    if waiting { return 7; }
    0
}

pub fn spec_codes(ko: bool, budget: bool, sent_from: bool, request_scoped: bool, effort: bool, account: bool, mode: bool, no_parent_report: bool) -> i64 {
    let flag_english = if !ko { 1 } else { 0 };
    let flag_budget = if budget { 2 } else { 0 };
    let flag_sent_from = if sent_from { 4 } else { 0 };
    let flag_request_scoped = if request_scoped { 8 } else { 0 };
    let flag_effort = if request_scoped && effort { 16 } else { 0 };
    let flag_account = if request_scoped && account { 32 } else { 0 };
    let flag_mode = if request_scoped && mode { 64 } else { 0 };
    let flag_no_parent_report = if no_parent_report { 128 } else { 0 };
    flag_english + flag_budget + flag_sent_from + flag_request_scoped + flag_effort + flag_account + flag_mode + flag_no_parent_report
}
