//! Says what the verifier is working on when it takes long: one JSON line on stderr per interval for every function
//! still being verified after that long, naming the condition in progress, and one line when a condition that took at
//! least an interval is finished. Verdicts, stdout and exit codes do not depend on it: no proving thread writes to
//! stderr, and a line that cannot be written is lost.
//!
//! `PRUV_PROGRESS_SECONDS` sets the interval (default 60, fractions allowed, 0 turns the lines off, anything else that
//! is not a duration counts as unset).

use pruv_core::diagnostic::method_text;
use pruv_core::pyjson::{dumps_sorted, Json};
use std::io::Write;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

const DEFAULT_INTERVAL: Duration = Duration::from_secs(60);
/// How long the end of a verification waits for lines that are not written yet.
const DRAIN_WAIT: Duration = Duration::from_secs(1);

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
    *INTERVAL.get_or_init(|| parse_interval(std::env::var("PRUV_PROGRESS_SECONDS").ok().as_deref()))
}

/// The interval a value of `PRUV_PROGRESS_SECONDS` asks for; `None` turns the lines off.
fn parse_interval(value: Option<&str>) -> Option<Duration> {
    let every = value
        .and_then(|v| v.parse::<f64>().ok())
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .unwrap_or(DEFAULT_INTERVAL);
    Some(every).filter(|d| !d.is_zero())
}

/// Lines handed to the writer thread and not written yet.
static UNWRITTEN: Mutex<usize> = Mutex::new(0);
static WRITTEN: Condvar = Condvar::new();

fn unwritten() -> MutexGuard<'static, usize> {
    UNWRITTEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Hands a line to the writer thread without waiting. A full stderr pipe must stop neither a proof (its time counts
/// against the inference limit) nor the watcher thread (it enforces the solver memory limit); a line that finds the
/// queue full is dropped.
fn write_later(line: String) {
    static QUEUE: OnceLock<SyncSender<String>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (sender, lines) = sync_channel::<String>(256);
        // If no thread can be started the receiver is dropped with the closure and every line is lost.
        let _ = std::thread::Builder::new().spawn(move || {
            for line in lines {
                // `eprintln!` panics when stderr cannot be written (its reader is gone).
                let _ = std::io::stderr().write_all(format!("{line}\n").as_bytes());
                *unwritten() -= 1;
                WRITTEN.notify_all();
            }
        });
        sender
    });
    // Counted under the lock, so the writer cannot count the line down first.
    let mut count = unwritten();
    if queue.try_send(line).is_ok() {
        *count += 1;
    }
}

/// Dropped when a verification run returns: gives the writer thread a moment to write the last lines before the
/// process ends, and gives up on a stderr that takes none.
pub(crate) struct Drain;

impl Drop for Drain {
    fn drop(&mut self) {
        let _ = WRITTEN.wait_timeout_while(unwritten(), DRAIN_WAIT, |n| *n > 0);
    }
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
        let line = {
            let mut list = functions();
            let Some(f) = list.iter_mut().find(|f| f.thread == thread) else {
                return;
            };
            f.finished += 1;
            let Some(c) = f.current.take() else {
                return;
            };
            let took = c.since.elapsed();
            (took >= every).then(|| slow_line(&f.name, &c, took))
        };
        if let Some(line) = line {
            write_later(line);
        }
    }
}

/// Prints the lines that are due. Called from the solver's watcher thread (`sys::watch_memory`), which runs from the
/// first check on.
pub(crate) fn report_due() {
    let Some(every) = interval() else {
        return;
    };
    let mut lines = Vec::new();
    for f in functions().iter_mut() {
        let elapsed = f.since.elapsed();
        if elapsed >= f.due {
            f.due = elapsed + every;
            lines.push(still_line(f, elapsed));
        }
    }
    lines.into_iter().for_each(write_later);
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
        ("function".to_string(), Json::str(&method_text(&f.name))),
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
        ("function".to_string(), Json::str(&method_text(function))),
        ("condition_seconds".to_string(), seconds(took)),
    ];
    condition_keys(&mut kv, c);
    dumps_sorted(&Json::Obj(kv))
}

#[cfg(test)]
mod tests {
    use super::{parse_interval, DEFAULT_INTERVAL};
    use std::time::Duration;

    #[test]
    fn a_value_that_is_not_a_duration_counts_as_unset() {
        assert_eq!(parse_interval(None), Some(DEFAULT_INTERVAL));
        for value in ["", "soon", "-1", "nan", "inf", "1e30"] {
            assert_eq!(
                parse_interval(Some(value)),
                Some(DEFAULT_INTERVAL),
                "{value:?}"
            );
        }
        assert_eq!(parse_interval(Some("0")), None);
        assert_eq!(
            parse_interval(Some("0.5")),
            Some(Duration::from_millis(500))
        );
        assert_eq!(parse_interval(Some("7")), Some(Duration::from_secs(7)));
    }
}
