#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Time,
    Delegations,
    Commands,
    Reviews,
    Checks,
    Tools,
    Failures,
    Retries,
}
#[derive(Debug, Clone, Copy)]
pub struct Part {
    kind: PartKind,
    used: i64,
    limit: Option<i64>,
}
pub struct Display {
    parts: Vec<Part>,
    hints: Vec<Part>,
}
fn minutes(active: i64, since: Option<i64>, now: i64) -> i64 {
    (active + since.map_or(0, |start| (now - start).max(0))) / 60000
}
fn part(kind: PartKind, used: i64, limit: i64, unlimited: bool) -> Part {
    Part {
        kind,
        used,
        limit: (!unlimited).then_some(limit),
    }
}
pub fn display(b: &Meter, since: Option<i64>, full: bool, now: i64) -> Display {
    use PartKind::*;
    let u = &b.used;
    let l = &b.limits;
    let mut parts = Vec::new();
    let mut hints = Vec::new();
    parts.push(part(
        Time,
        minutes(u.active_ms, since, now),
        l.time_minutes,
        b.unlimited,
    ));
    parts.push(part(Delegations, u.delegations, l.delegations, b.unlimited));
    parts.push(part(Commands, u.commands, l.commands, b.unlimited));
    parts.push(part(Reviews, u.reviews, l.reviews, b.unlimited));
    parts.push(part(Checks, u.checks, l.checks, b.unlimited));
    let tools = part(Tools, u.tools, 0, true);
    if full {
        parts.push(tools)
    } else {
        hints.push(tools)
    }
    if u.failures > 0 {
        parts.push(part(Failures, u.failures, 0, true))
    }
    if u.retries > 0 {
        let retries = part(Retries, u.retries, 0, true);
        if full {
            parts.push(retries)
        } else {
            hints.push(retries)
        }
    }
    Display { parts, hints }
}
