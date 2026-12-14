#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Hardware,
    OneSecond,
    Disks,
}
#[derive(Clone, Copy)]
pub struct Cache {
    pub value: Option<i64>,
    pub at: f64,
    pub retry: f64,
    pub pending: bool,
    pub stale: bool,
}
pub struct Read {
    pub started: bool,
    pub value: Option<i64>,
}
pub fn empty() -> Cache {
    Cache {
        value: None,
        at: 0.0,
        retry: 0.0,
        pending: false,
        stale: false,
    }
}
pub fn invalidate(c: &mut Cache) {
    c.at = 0.0;
    c.retry = 0.0;
    c.stale = c.pending;
}
pub fn get(c: &mut Cache, kind: Kind, now: f64, matches: bool, warm: bool) -> bool {
    if c.pending {
        return false;
    }
    let age = now - c.at;
    if kind == Kind::Hardware && now < c.retry {
        return false;
    }
    if c.value.is_some()
        && match kind {
            Kind::Disks => warm || age < 60000.0,
            Kind::OneSecond => age < 1000.0,
            Kind::Hardware => matches && age < 86400000.0,
        }
    {
        return false;
    }
    c.pending = true;
    true
}
pub fn finish(c: &mut Cache, kind: Kind, now: f64, next: Option<i64>, matches: bool) {
    c.pending = false;
    if c.stale {
        c.stale = false;
        return;
    }
    if let Some(value) = next {
        c.value = Some(value);
        c.at = now;
        c.retry = if kind == Kind::Hardware && !matches {
            now + 30000.0
        } else {
            0.0
        };
    } else if kind == Kind::Hardware {
        c.retry = now + 30000.0;
    } else if kind == Kind::Disks {
        c.at = now;
        if c.value.is_none() {
            c.value = Some(0);
        }
    } else {
        c.value = None;
    }
}
fn accepts(expected: Option<i64>, value: Option<i64>) -> bool {
    expected.is_none() || expected == value
}
pub fn read(
    c: &mut Cache,
    kind: Kind,
    now: f64,
    next: Option<i64>,
    expected: Option<i64>,
    reset: bool,
    race: bool,
    warm: bool,
) -> Read {
    if reset {
        invalidate(c);
    }
    let old = c.value;
    let started = get(c, kind, now, accepts(expected, old), warm);
    if started {
        if race {
            invalidate(c);
        }
        finish(c, kind, now, next, accepts(expected, next));
    }
    Read {
        started,
        value: if warm {
            None
        } else if kind == Kind::Disks && old.is_some() {
            old
        } else {
            c.value
        },
    }
}
