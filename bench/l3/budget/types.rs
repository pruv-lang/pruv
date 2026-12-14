// Budget, session, turn and activity IDs that never need string operations use interned handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    Time,
    Delegations,
    Commands,
    Reviews,
    Checks,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    One,
    Two,
    Four,
    Eight,
    Unlimited,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Missing,
    Open,
    Halted,
    Closed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    User,
    Schedule,
    Direct,
    Release,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Quiet,
    UserEnd,
    UserMessage,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    time_minutes: i64,
    delegations: i64,
    commands: i64,
    reviews: i64,
    checks: i64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    active_ms: i64,
    delegations: i64,
    commands: i64,
    reviews: i64,
    checks: i64,
    tools: i64,
    failures: i64,
    retries: i64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    used: Usage,
    limits: Limits,
    unlimited: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charge {
    delegations: i64,
    commands: i64,
    reviews: i64,
    checks: i64,
    retries: i64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Auto {
    session: i64,
    turn: i64,
    count: i64,
    last: Option<i64>,
    stopped: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    id: i64,
    opened: i64,
    origin: Origin,
    state: State,
    meter: Meter,
    since: Option<i64>,
    active_since: Option<i64>,
    timer: Option<i64>,
    reason: Option<Counter>,
    halted_at: Option<i64>,
    ended: Option<End>,
    ended_at: Option<i64>,
    follows: Option<i64>,
    card: bool,
    working_by: Option<i64>,
    continuation: Option<Auto>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Attach,
    Replace,
    Reopen,
    Charge,
    Failure,
    Tool,
    Halt,
    Close,
    Raise,
    Extend,
    Finish,
    Refresh,
    Fire,
    Boot,
    Forget,
    Dispose,
    ClearAuto,
    RecordAuto,
    StopAuto,
    SetCard,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    No,
    NotFound,
    NotHalted,
    Refused,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Runs {
    changed: bool,
    any: bool,
    consuming: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    op: Op,
    owner: i64,
    target: i64,
    budget: i64,
    now: i64,
    uuid: i64,
    origin: Origin,
    size: Option<Size>,
    charge: Charge,
    reason: Counter,
    unit: Unit,
    quiet: bool,
    released: bool,
    runs: Runs,
    fresh: bool,
    actor: i64,
    record: Option<Auto>,
    working_by: Option<i64>,
}
// A halt is a single ordered batch of service calls (see actions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    save: bool,
    changed: bool,
    drop_clock: bool,
    halt: bool,
    carry: Option<i64>,
    drop_held: bool,
    release: bool,
    queue: Option<Counter>,
    wake: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reply {
    status: Status,
    refusal: Option<Counter>,
    effects: Effects,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    session: Session,
    reply: Reply,
}
