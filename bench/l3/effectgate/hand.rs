use std::fmt::Write;

pub enum Value {
    Other,
    Flag(bool),
    Number(f64),
    Text(String),
}
pub enum Scalar {
    Omit,
    Flag(bool),
    Number(f64),
}

pub struct Args {
    pub on: Value,
    pub seconds: Value,
    pub timeout_seconds: Value,
    pub exit_code: Value,
    pub idle_seconds: Value,
    pub retry_max: Value,
    pub retry_delay_seconds: Value,
    pub ai_daily_max: Value,
    pub depth: Value,
    pub max_depth: Value,
    pub max_per_root: Value,
    pub max_per_hour: Value,
    pub root_depth: Value,
    pub action: Value,
    pub repeat_kind: Value,
    pub limit: Value,
    pub has_precheck: Value,
}
pub struct Detail {
    pub on: Scalar,
    pub seconds: Scalar,
    pub timeout_seconds: Scalar,
    pub exit_code: Scalar,
    pub idle_seconds: Scalar,
    pub retry_max: Scalar,
    pub retry_delay_seconds: Scalar,
    pub ai_daily_max: Scalar,
    pub depth: Scalar,
    pub max_depth: Scalar,
    pub max_per_root: Scalar,
    pub max_per_hour: Scalar,
    pub root_depth: Scalar,
    pub action: Option<String>,
    pub repeat_kind: Option<String>,
    pub limit: Option<String>,
    pub has_precheck: Option<bool>,
}
pub enum Via {
    Window,
    Remote,
}
pub enum EffectActor {
    Person(Via, Option<String>),
    Ai(String, Option<String>, Option<String>),
    Task(String, Option<String>),
}
pub enum Outcome {
    Done,
    Failed,
    Unknown,
}
pub struct Effect {
    pub actor: EffectActor,
    pub action: String,
    pub target: String,
    pub outcome: Outcome,
    pub effect_key: Option<String>,
    pub args: Args,
}
pub struct EffectRow {
    pub id: String,
    pub at: String,
    pub actor: EffectActor,
    pub action: Vec<u16>,
    pub target: String,
    pub detail: Detail,
    pub outcome: Outcome,
    pub effect_key: Option<String>,
}

fn scalar(v: &Value) -> Scalar {
    match v {
        Value::Flag(b) => Scalar::Flag(*b),
        Value::Number(n) if n.is_finite() => Scalar::Number(*n),
        _ => Scalar::Omit,
    }
}

pub fn summarize(a: &Args) -> Detail {
    let mut action = None;
    let mut repeat_kind = None;
    let mut limit = None;
    let mut has_precheck = None;
    if let Value::Text(s) = &a.action {
        if matches!(s.as_str(), "pause" | "resume" | "run" | "delete" | "seen") {
            action = Some(s.to_owned());
        }
    }
    if let Value::Text(s) = &a.repeat_kind {
        if matches!(
            s.as_str(),
            "every" | "once" | "daily" | "weekdays" | "weekly" | "hourly" | "github"
        ) {
            repeat_kind = Some(s.to_owned());
        }
    }
    if let Value::Text(s) = &a.limit {
        if matches!(s.as_str(), "depth" | "root" | "hour") {
            limit = Some(s.to_owned());
        }
    }
    if let Value::Flag(b) = a.has_precheck {
        has_precheck = Some(b);
    }
    Detail {
        on: scalar(&a.on),
        seconds: scalar(&a.seconds),
        timeout_seconds: scalar(&a.timeout_seconds),
        exit_code: scalar(&a.exit_code),
        idle_seconds: scalar(&a.idle_seconds),
        retry_max: scalar(&a.retry_max),
        retry_delay_seconds: scalar(&a.retry_delay_seconds),
        ai_daily_max: scalar(&a.ai_daily_max),
        depth: scalar(&a.depth),
        max_depth: scalar(&a.max_depth),
        max_per_root: scalar(&a.max_per_root),
        max_per_hour: scalar(&a.max_per_hour),
        root_depth: scalar(&a.root_depth),
        action,
        repeat_kind,
        limit,
        has_precheck,
    }
}

fn clip_action(s: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for u in s.encode_utf16() {
        if out.len() == 120 {
            break;
        }
        out.push(u);
    }
    out
}

fn space(c: i64) -> bool {
    matches!(c, 9..=13 | 32 | 160 | 5760 | 8192..=8202 | 8232 | 8233 | 8239 | 8287 | 12288 | 65279)
}

fn clip(s: &str, limit: usize, collapse: bool) -> String {
    let mut out = String::new();
    let mut units = 0;
    let mut pending = false;
    for c in s.chars() {
        if units == limit {
            break;
        }
        if collapse && space(c as i64) {
            pending = units > 0;
            continue;
        }
        if pending {
            out.push(' ');
            units += 1;
            pending = false;
        }
        if units + c.len_utf16() > limit {
            break;
        }
        units += c.len_utf16();
        out.push(c);
    }
    out
}

// Shift by 700 Gregorian cycles before the March-based civil date conversion.
fn iso(ms: i64) -> String {
    let shifted = ms + 8835946560000000;
    let days = shifted / 86400000;
    let rem = shifted % 86400000;
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp >= 10 { mp - 9 } else { mp + 3 };
    let mut y = yoe + era * 400 - 280000;
    if m <= 2 {
        y += 1;
    }
    let h = rem / 3600000;
    let mi = rem / 60000 % 60;
    let sec = rem / 1000 % 60;
    let f = rem % 1000;
    let mut out = String::with_capacity(27);
    if !(0..=9999).contains(&y) {
        if y < 0 {
            out.push('-');
            y = -y;
        } else {
            out.push('+');
        }
        write!(out, "{y:06}").unwrap();
    } else {
        write!(out, "{y:04}").unwrap();
    }
    write!(out, "-{m:02}-{d:02}T{h:02}:{mi:02}:{sec:02}.{f:03}Z").unwrap();
    out
}

pub fn prepare_effect(e: Effect, id: String, now: i64) -> EffectRow {
    EffectRow {
        id,
        at: iso(now),
        actor: e.actor,
        action: clip_action(&e.action),
        target: clip(&e.target, 160, false),
        detail: summarize(&e.args),
        outcome: e.outcome,
        effect_key: e.effect_key,
    }
}

const LABEL_LIMIT: usize = 60;
pub enum Append {
    Ok,
    Refused,
    Threw,
}
#[derive(Clone, Copy)]
pub struct Recorder {
    pub reported: bool,
}
pub struct Intent {
    pub id: Option<String>,
    pub settled: bool,
}
pub struct Attempt {
    pub row: EffectRow,
    pub intent: Intent,
    pub log: bool,
}
pub enum Update {
    Skip,
    Call(String, Outcome, Option<String>, bool),
}

impl Recorder {
    fn report(&mut self) -> bool {
        let first = !self.reported;
        self.reported = true;
        first
    }

    pub fn record(
        &mut self,
        mut e: Effect,
        id: String,
        now: i64,
        answer: Append,
        before: bool,
    ) -> Attempt {
        if before {
            e.outcome = Outcome::Unknown;
        }
        let row = prepare_effect(e, id, now);
        let mut pending = None;
        let mut log = false;
        if let Append::Ok = answer {
            if before {
                pending = Some(row.id.to_owned());
            }
        }
        if let Append::Threw = answer {
            log = self.report();
        }
        Attempt {
            row,
            intent: Intent {
                id: pending,
                settled: false,
            },
            log,
        }
    }
}

impl Intent {
    pub fn settle(
        &mut self,
        recorder: &mut Recorder,
        outcome: Outcome,
        label: &Option<String>,
        threw: bool,
    ) -> Update {
        if self.settled {
            return Update::Skip;
        }
        let Some(id) = self.id.take() else {
            return Update::Skip;
        };
        self.settled = true;
        if let Outcome::Unknown = outcome {
            return Update::Skip;
        }
        let mut text = None;
        if let Some(raw) = label {
            let s = clip(raw, LABEL_LIMIT, true);
            if !s.is_empty() {
                text = Some(s);
            }
        }
        let log = threw && recorder.report();
        Update::Call(id, outcome, text, log)
    }
}
