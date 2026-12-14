fn current(b: &Session, e: &Event) -> bool {
    b.state != State::Missing && e.owner == e.target && b.id == e.budget
}
fn is_halted(b: &Session, e: &Event) -> bool {
    current(b, e) && b.state == State::Halted
}
fn has_card(b: &Session, e: &Event) -> bool {
    current(b, e) && b.card
}

pub fn default_size(u: Option<Unit>) -> Size {
    if u.is_some_and(|u| u.default_unlimited) {
        Size::Unlimited
    } else {
        Size::One
    }
}
fn factor(s: Size) -> i64 {
    match s {
        Size::Two => 2,
        Size::Four => 4,
        Size::Eight => 8,
        _ => 1,
    }
}
fn scaled(l: Limits, s: Size) -> Limits {
    let n = factor(s);
    Limits {
        time_minutes: l.time_minutes * n,
        delegations: l.delegations * n,
        commands: l.commands * n,
        reviews: l.reviews * n,
        checks: l.checks * n,
    }
}
fn open(b: &mut Session, e: &Event, f: &mut Effects) {
    let size = e.size.unwrap_or_else(|| default_size(Some(e.unit)));
    f.drop_clock = b.state != State::Missing;
    f.changed = true;
    *b = Session {
        id: e.uuid,
        opened: e.now,
        origin: e.origin,
        state: State::Open,
        meter: Meter {
            used: Usage {
                active_ms: 0,
                delegations: 0,
                commands: 0,
                reviews: 0,
                checks: 0,
                tools: 0,
                failures: 0,
                retries: 0,
            },
            limits: scaled(e.unit.limits, size),
            unlimited: size == Size::Unlimited,
        },
        since: None,
        active_since: None,
        timer: None,
        reason: None,
        halted_at: None,
        ended: None,
        ended_at: None,
        follows: None,
        card: false,
        working_by: None,
        continuation: None,
    };
}
fn settle(b: &mut Session, now: i64) {
    b.timer = None;
    if let Some(since) = b.since.take() {
        b.active_since = None;
        b.meter.used.active_ms += (now - since).max(0);
    }
}
fn close(b: &mut Session, how: End, now: i64, f: &mut Effects) {
    settle(b, now);
    b.state = State::Closed;
    b.ended = Some(how);
    b.ended_at = Some(now);
    f.drop_clock = true;
    f.changed = true;
}
fn halt(b: &mut Session, reason: Counter, now: i64, f: &mut Effects) {
    if b.state != State::Open {
        return;
    }
    settle(b, now);
    b.state = State::Halted;
    b.reason = Some(reason);
    b.halted_at = Some(now);
    f.halt = true;
}
fn charge(b: &mut Session, q: Charge, now: i64, r: &mut Reply) {
    if b.state == State::Closed {
        return;
    }
    if b.state == State::Halted {
        r.status = Status::Refused;
        r.refusal = Some(b.reason.unwrap_or(Counter::Delegations));
        return;
    }
    let u = &mut b.meter.used;
    let l = &b.meter.limits;
    if !b.meter.unlimited {
        let reason = if q.delegations > 0 && u.delegations + q.delegations > l.delegations {
            Some(Counter::Delegations)
        } else if q.commands > 0 && u.commands + q.commands > l.commands {
            Some(Counter::Commands)
        } else if q.reviews > 0 && u.reviews + q.reviews > l.reviews {
            Some(Counter::Reviews)
        } else if q.checks > 0 && u.checks + q.checks > l.checks {
            Some(Counter::Checks)
        } else {
            None
        };
        if let Some(c) = reason {
            halt(b, c, now, &mut r.effects);
            r.status = Status::Refused;
            r.refusal = Some(c);
            return;
        }
    }
    u.delegations += q.delegations;
    u.commands += q.commands;
    u.reviews += q.reviews;
    u.checks += q.checks;
    u.retries += q.retries;
}
fn begin(b: &mut Session, now: i64, f: &mut Effects) {
    b.since = Some(now);
    b.active_since = Some(now);
    if b.meter.unlimited {
        return;
    }
    let left = b.meter.limits.time_minutes * 60000 - b.meter.used.active_ms;
    if left <= 0 {
        halt(b, Counter::Time, now, f)
    } else {
        b.timer = Some(now + left)
    }
}
fn refresh(b: &mut Session, e: &Event, f: &mut Effects) {
    let consuming = b.state == State::Open && e.runs.consuming;
    if consuming == b.since.is_some() {
        return;
    }
    if consuming {
        begin(b, e.now, f)
    } else {
        settle(b, e.now)
    }
}
fn fire(b: &mut Session, e: &Event, f: &mut Effects) {
    b.timer = None;
    if b.state != State::Open || b.meter.unlimited {
        return;
    }
    settle(b, e.now);
    if e.runs.any && b.meter.used.active_ms < b.meter.limits.time_minutes * 60000 {
        begin(b, e.now, f)
    } else {
        halt(b, Counter::Time, e.now, f)
    }
}
fn raise(b: &mut Session, e: &Event, r: &mut Reply) {
    let s = e.size.unwrap_or(Size::One);
    if b.state == State::Closed || s == Size::One {
        r.status = Status::No;
        return;
    }
    if s == Size::Unlimited {
        if b.meter.unlimited {
            r.status = Status::No;
            return;
        }
        b.meter.unlimited = true;
        b.timer = None;
    } else {
        let n = scaled(e.unit.limits, s);
        let l = &mut b.meter.limits;
        let time = n.time_minutes > l.time_minutes;
        if !time
            && n.delegations <= l.delegations
            && n.commands <= l.commands
            && n.reviews <= l.reviews
            && n.checks <= l.checks
        {
            r.status = Status::No;
            return;
        }
        l.time_minutes = l.time_minutes.max(n.time_minutes);
        l.delegations = l.delegations.max(n.delegations);
        l.commands = l.commands.max(n.commands);
        l.reviews = l.reviews.max(n.reviews);
        l.checks = l.checks.max(n.checks);
        if time && b.since.is_some() && !b.meter.unlimited {
            settle(b, e.now);
            refresh(b, e, &mut r.effects)
        }
    }
    r.effects.changed = true;
}
fn decide(b: &mut Session, e: &Event, r: &mut Reply) {
    if b.state != State::Halted {
        r.status = Status::NotHalted;
        return;
    }
    let f = &mut r.effects;
    f.save = true;
    f.changed = true;
    if e.op == Op::Finish {
        close(b, End::UserEnd, e.now, f);
        f.drop_held = true;
        return;
    }
    let s = e.size.unwrap_or(Size::One);
    if s == Size::Unlimited {
        b.meter.unlimited = true
    } else {
        let n = scaled(e.unit.limits, s);
        let l = &mut b.meter.limits;
        l.time_minutes += n.time_minutes;
        l.delegations += n.delegations;
        l.commands += n.commands;
        l.reviews += n.reviews;
        l.checks += n.checks;
    }
    f.queue = b.reason.take();
    b.halted_at = None;
    b.state = State::Open;
    refresh(b, e, f);
    f.release = true;
    f.wake = !e.released;
}
fn stop_auto(b: &mut Session, actor: i64, f: &mut Effects) {
    if b.state != State::Open {
        return;
    }
    if let Some(a) = &mut b.continuation {
        if a.session != actor || a.stopped {
            return;
        }
        a.stopped = true;
    } else if b.working_by == Some(actor) {
        b.continuation = Some(Auto {
            session: actor,
            turn: 0,
            count: 0,
            last: None,
            stopped: true,
        });
    } else {
        return;
    }
    f.save = true;
    f.changed = true;
}
fn apply(b: &mut Session, e: &Event) -> Reply {
    let mut r = Reply {
        status: Status::Ok,
        refusal: None,
        effects: Effects {
            save: false,
            changed: false,
            drop_clock: false,
            halt: false,
            carry: None,
            drop_held: false,
            release: false,
            queue: None,
            wake: false,
        },
    };
    let f = &mut r.effects;
    match e.op {
        Op::Attach | Op::Replace => {
            if e.op == Op::Replace && b.state == State::Halted {
                let old = b.id;
                close(b, End::UserMessage, e.now, f);
                open(b, e, f);
                if e.origin != Origin::Schedule {
                    b.follows = Some(old);
                    f.carry = Some(old)
                }
            } else if matches!(b.state, State::Missing | State::Closed) {
                open(b, e, f)
            }
        }
        Op::Close => {
            if b.state == State::Open && !e.runs.any && e.quiet {
                close(b, End::Quiet, e.now, f)
            } else {
                r.status = Status::No
            }
        }
        Op::Boot | Op::Forget | Op::Dispose => {
            b.since = None;
            if e.op == Op::Boot {
                b.active_since = None;
            }
            b.timer = None;
            f.drop_clock = true
        }
        Op::StopAuto => {
            if current(b, e) || e.owner == e.actor {
                stop_auto(b, e.actor, f)
            }
        }
        _ if !current(b, e) => {
            r.status = match e.op {
                Op::Finish | Op::Extend => Status::NotFound,
                Op::Raise | Op::Reopen | Op::RecordAuto | Op::SetCard => Status::No,
                _ => Status::Ok,
            }
        }
        Op::Charge => charge(b, e.charge, e.now, &mut r),
        Op::Failure => b.meter.used.failures += 1,
        Op::Tool => {
            if e.fresh {
                b.meter.used.tools += 1
            }
        }
        Op::Halt => halt(b, e.reason, e.now, f),
        Op::Reopen => {
            if b.state == State::Closed && b.ended == Some(End::Quiet) {
                b.state = State::Open;
                b.ended = None;
                b.ended_at = None;
                f.changed = true
            } else {
                r.status = Status::No
            }
        }
        Op::Raise => raise(b, e, &mut r),
        Op::Extend | Op::Finish => decide(b, e, &mut r),
        Op::Refresh => {
            if e.runs.changed {
                refresh(b, e, f)
            }
        }
        Op::Fire => fire(b, e, f),
        Op::ClearAuto => b.continuation = None,
        Op::RecordAuto => b.continuation = e.record,
        Op::SetCard => {
            if b.state != State::Closed {
                b.card = true;
                b.working_by = e.working_by;
                f.save = true;
                f.changed = true
            } else {
                r.status = Status::No
            }
        }
    }
    r
}
pub fn step(mut b: Session, e: &Event) -> Snapshot {
    let reply = apply(&mut b, e);
    Snapshot { session: b, reply }
}
