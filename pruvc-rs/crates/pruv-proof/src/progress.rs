//! Says what the verifier is working on when it takes long: one JSON line on stderr per interval for every function
//! still being verified after that long, naming the condition in progress, and one line when a condition that took at
//! least an interval is finished. Verdicts, stdout and exit codes do not depend on it.
//!
//! `PRUV_PROGRESS_SECONDS` sets the interval (default 60, fractions allowed, 0 turns the lines off).

use pruv_core::pyjson::{dumps_sorted, Json};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

const DEFAULT_SECONDS: f64 = 60.0;

#[derive(Clone)]
struct Condition {
    line: u32,
    col: u32,
    code: String,
    file: Option<String>,
    since: Instant,
}

struct Function {
    thread: ThreadId,
    name: String,
    since: Instant,
    /// Elapsed time at which the next "still proving" line is due.
    due: Duration,
    finished: u64,
    current: Option<Condition>,
}

static FUNCTIONS: Mutex<Vec<Function>> = Mutex::new(Vec::new());

fn functions() -> MutexGuard<'static, Vec<Function>> {
    // A panicking worker leaves the list usable: every entry is a plain record.
    FUNCTIONS.lock().unwrap_or_else(|e| e.into_inner())
}

fn interval() -> Option<Duration> {
    static INTERVAL: OnceLock<Option<Duration>> = OnceLock::new();
    *INTERVAL.get_or_init(|| {
        let seconds = std::env::var("PRUV_PROGRESS_SECONDS")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(DEFAULT_SECONDS);
        Duration::try_from_secs_f64(seconds)
            .ok()
            .filter(|d| !d.is_zero())
    })
}

/// One function being verified on this thread; dropping it ends the report for it.
pub(crate) struct FunctionGuard(Option<ThreadId>);

pub(crate) fn function(name: &str) -> FunctionGuard {
    let Some(every) = interval() else {
        return FunctionGuard(None);
    };
    let thread = std::thread::current().id();
    functions().push(Function {
        thread,
        name: name.to_string(),
        since: Instant::now(),
        due: every,
        finished: 0,
        current: None,
    });
    FunctionGuard(Some(thread))
}

impl Drop for FunctionGuard {
    fn drop(&mut self) {
        if let Some(thread) = self.0 {
            functions().retain(|f| f.thread != thread);
        }
    }
}

/// One condition being proved, with all of its attempts.
pub(crate) struct ConditionGuard(Option<ThreadId>);

pub(crate) fn condition(
    line: u32,
    col: u32,
    code: &str,
    file: impl FnOnce() -> Option<String>,
) -> ConditionGuard {
    if interval().is_none() {
        return ConditionGuard(None);
    }
    let thread = std::thread::current().id();
    let mut list = functions();
    let Some(f) = list.iter_mut().find(|f| f.thread == thread) else {
        return ConditionGuard(None);
    };
    f.current = Some(Condition {
        line,
        col,
        code: code.to_string(),
        file: file(),
        since: Instant::now(),
    });
    ConditionGuard(Some(thread))
}

impl Drop for ConditionGuard {
    fn drop(&mut self) {
        let (Some(thread), Some(every)) = (self.0, interval()) else {
            return;
        };
        let mut list = functions();
        let Some(f) = list.iter_mut().find(|f| f.thread == thread) else {
            return;
        };
        f.finished += 1;
        let Some(c) = f.current.take() else {
            return;
        };
        let took = c.since.elapsed();
        if took >= every {
            eprintln!("{}", slow_line(&f.name, &c, took));
        }
    }
}

/// Prints the lines that are due. Called from the solver's watcher thread (`sys::watch_memory`), which runs from the
/// first check on.
pub(crate) fn report_due() {
    let Some(every) = interval() else {
        return;
    };
    for f in functions().iter_mut() {
        let elapsed = f.since.elapsed();
        if elapsed >= f.due {
            f.due = elapsed + every;
            eprintln!("{}", still_line(f, elapsed));
        }
    }
}

fn seconds(d: Duration) -> Json {
    Json::int(d.as_secs() as i64)
}

fn condition_keys(kv: &mut Vec<(String, Json)>, c: &Condition) {
    kv.push(("line".to_string(), Json::int(c.line as i64)));
    kv.push(("col".to_string(), Json::int(c.col as i64)));
    kv.push(("code".to_string(), Json::str(&c.code)));
    if let Some(file) = &c.file {
        kv.push(("file".to_string(), Json::str(file)));
    }
}

fn still_line(f: &Function, elapsed: Duration) -> String {
    let mut kv = vec![
        ("status".to_string(), Json::str("still_proving")),
        ("function".to_string(), Json::str(&f.name)),
        ("seconds".to_string(), seconds(elapsed)),
        ("conditions_done".to_string(), Json::int(f.finished as i64)),
    ];
    // Between two conditions the verifier is outside the solver: there is no line to name.
    if let Some(c) = &f.current {
        condition_keys(&mut kv, c);
        kv.push(("condition_seconds".to_string(), seconds(c.since.elapsed())));
    }
    dumps_sorted(&Json::Obj(kv))
}

fn slow_line(function: &str, c: &Condition, took: Duration) -> String {
    let mut kv = vec![
        ("status".to_string(), Json::str("slow_condition")),
        ("function".to_string(), Json::str(function)),
        ("condition_seconds".to_string(), seconds(took)),
    ];
    condition_keys(&mut kv, c);
    dumps_sorted(&Json::Obj(kv))
}
