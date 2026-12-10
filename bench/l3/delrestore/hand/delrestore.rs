// LMAP-EE / LMAP-ZH hand Rust: Lair dc75b4738 src/backend/delegation-restore.ts (decision half), the `lastAttemptRun` of
// src/backend/delegation/runs.ts, the `attemptLive` of src/backend/delegation-write.ts, `redactedCommandTail`
// (src/backend/command-run.ts) and `redactProviderKeys` (src/backend/provider-accounts.ts), written as a Rust programmer
// would: enums for statuses / reasons / verdicts, records, index lists, Option. The redact part is bench/l3/keyredact's
// (LMAP-AY) with its flat [start, end) list re-shaped to `Vec<Run>`. `run_end_of` follows bench/l3/reportframe's, with
// enums here (reportframe is not changed). Same pub items in the same order as root.pruv.

const MAX_TEXT: usize = 1073741824;
const TAIL_UNITS: usize = 20000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown, Preparing }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunEnd { Ok, Failed, Timeout, Stopped, Interrupted, Unknown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Worker, Write, Command }
// the hold groups of recoverDelegationsAtBoot; Quiet: the item is in none
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notice { Interrupted, Restored, Unknown, Corrected, Quiet }
// the result file's stopReason (null is None)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StopReason { Stop, Disconnect }
// the item's recorded stopReason
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemStop { Other, Closing, Timeout }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnknownReason { FileMissingGone, FileMissingUnchecked, NotReaped, Worker, WorkerGone, WorkerUnchecked }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcessState { Gone, Unchecked }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending { ExitCode, Signal, UnknownSignal }
// what happens to the translation meta of an output file error
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireKeep { Keep, Redact, Drop }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MainApply { Absent, Scheduled, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApplyBy { User, Auto, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpStage { Other, Preparing, Writing }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpChange { Keep, WasPreparing, WasWriting }

// the fields of one delegation the boot filters read
#[derive(Clone, Copy)]
pub struct Item {
    pub status: Status,
    pub mode: Mode,
    pub delivered: bool,
    pub restart_queued: bool,
    pub restart_notice: bool,
    pub interruption: bool,
    pub corrected: bool,
    pub corr_delivered: bool,
}

// what restoreCommandEnd reads; `pid_gone` is the host's processExists probe, `stop` and later need a result file
pub struct EndFacts {
    pub has_result: bool,
    pub pid_present: bool,
    pub pid_gone: bool,
    pub stop: Option<StopReason>,
    pub reaped: bool,
    pub item_stop: ItemStop,
    pub code_zero: bool,
}

#[derive(Clone, Copy)]
pub struct CommandEnd {
    pub status: Status,
    pub app_exit: bool,
    pub reason: Option<UnknownReason>,
    pub process: Option<ProcessState>,
}

#[derive(Clone, Copy)]
pub struct EndError {
    pub ending: Option<Ending>,
    pub not_reaped: bool,
}

#[derive(Clone, Copy)]
pub struct ApplyFacts {
    pub state: MainApply,
    pub by: ApplyBy,
}

// one [start, end) byte run to mask
struct Run {
    start: usize,
    end: usize,
}

// text.indexOf(form, from) over bytes (form not empty)
fn index_of(text: &[u8], form: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + form.len() <= text.len() {
        if text[i] == form[0] {
            let mut k: usize = 1;
            while k < form.len() && text[i + k] == form[k] {
                k += 1;
            }
            if k == form.len() {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

// failureTable over the bytes of the pattern; fail[i] is written in order, so a push per i
fn failure_table(pattern: &str) -> Vec<usize> {
    let p = pattern.as_bytes();
    let mut fail: Vec<usize> = Vec::with_capacity(p.len());
    if !p.is_empty() {
        fail.push(0);
    }
    let mut k: usize = 0;
    let mut i: usize = 1;
    while i < p.len() {
        while k > 0 && p[i] != p[k] {
            k = fail[k - 1];
        }
        if p[i] == p[k] {
            k += 1;
        }
        fail.push(k);
        i += 1;
    }
    fail
}

// occurrenceRuns: every occurrence (overlapping ones too) of form, touching / overlapping ones merged
fn occurrence_runs(text: &str, form: &str) -> Vec<Run> {
    let t = text.as_bytes();
    let f = form.as_bytes();
    let mut runs: Vec<Run> = Vec::new();
    let Some(first) = index_of(t, f, 0) else { return runs };
    let mut i = first;
    let fail = failure_table(form);
    let mut q: usize = 0;
    let mut open = false;
    let mut begin: usize = 0;
    let mut end: usize = 0;
    while i < t.len() {
        if q == 0 {
            let Some(next) = index_of(t, f, i) else { break };
            i = next;
        }
        while q > 0 && f[q] != t[i] {
            q = fail[q - 1];
        }
        if f[q] == t[i] {
            q += 1;
        }
        i += 1;
        if q == f.len() {
            let start = i - f.len();
            if open && end >= start {
                end = i;
            } else {
                if open {
                    runs.push(Run { start: begin, end });
                }
                open = true;
                begin = start;
                end = i;
            }
            q = fail[q - 1];
        }
    }
    if open {
        runs.push(Run { start: begin, end });
    }
    runs
}

// mergeRunLists: two start-sorted run lists, overlapping or touching runs become one
fn merge_run_lists(a: &[Run], b: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut x: usize = 0;
    let mut y: usize = 0;
    let mut open = false;
    let mut lo: usize = 0;
    let mut hi: usize = 0;
    while x < a.len() || y < b.len() {
        let start: usize;
        let end: usize;
        if y >= b.len() || (x < a.len() && a[x].start <= b[y].start) {
            start = a[x].start;
            end = a[x].end;
            x += 1;
        } else {
            start = b[y].start;
            end = b[y].end;
            y += 1;
        }
        if open && start <= hi {
            if end > hi {
                hi = end;
            }
        } else {
            if open {
                out.push(Run { start: lo, end: hi });
            }
            open = true;
            lo = start;
            hi = end;
        }
    }
    if open {
        out.push(Run { start: lo, end: hi });
    }
    out
}

// one step of the loop of redactFoundValues: a non-empty form's runs merged into runs
fn form_runs(text: &str, form: &str, mut runs: Vec<Run>) -> Vec<Run> {
    if !form.is_empty() && form.len() <= MAX_TEXT {
        let next = occurrence_runs(text, form);
        if !next.is_empty() {
            if !runs.is_empty() && runs.len() <= MAX_TEXT && next.len() <= MAX_TEXT {
                runs = merge_run_lists(&runs, &next);
            } else {
                runs = next;
            }
        }
    }
    runs
}

fn runs_of(text: &str, forms: &[String], mut runs: Vec<Run>) -> Vec<Run> {
    for form in forms {
        runs = form_runs(text, form, runs);
    }
    runs
}

fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && out.len() + (b - a) <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    out
}

// replaceRuns
fn replace_runs(text: &str, runs: &[Run], mark: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last: usize = 0;
    for r in runs {
        out = push_span(out, text, last, r.start);
        if out.len() + mark.len() <= MAX_TEXT {
            out.push_str(mark);
        }
        last = r.end;
    }
    push_span(out, text, last, text.len())
}

// redactProviderKeys: keys = everKeys, escaped = everKeysEscaped
pub fn redact_provider_keys(text: &str, keys: &[String], escaped: &[String]) -> String {
    if keys.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let runs = runs_of(text, keys, Vec::new());
    let all = runs_of(text, escaped, runs);
    if all.is_empty() {
        return text.to_string();
    }
    replace_runs(text, &all, "<redacted>")
}

// UTF-16 units of one UTF-8 byte: 4-byte lead 2, other lead 1, continuation 0
fn byte_units(c: u8) -> usize {
    if c >= 240 {
        2
    } else if c < 128 || c >= 192 {
        1
    } else {
        0
    }
}

// text.length in UTF-16 units
fn units_of(text: &str) -> usize {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        n += byte_units(c);
        k += 1;
    }
    n
}

// the `.slice(0, limit)` cuts: byte end of the first `limit` UTF-16 units; a pair cut in two is left out whole (KD-1)
fn error_cut(text: &str, limit: usize) -> usize {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        let u = byte_units(c);
        if u > limit - n {
            return k;
        }
        n += u;
        k += 1;
    }
    b.len()
}

// the `.slice(skip)` of redactedCommandTail: byte start of the first char at or after `skip` units (KD-3: a pair cut in
// two is left out whole)
fn skip_units(text: &str, skip: usize) -> usize {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        let u = byte_units(c);
        if u > 0 && n >= skip {
            return k;
        }
        n += u;
        k += 1;
    }
    b.len()
}

// `clean.slice(0, 4096).indexOf('\n')`: the byte after that newline
fn after_newline(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() && n < 4096 {
        let c = b[k];
        if c == 10 {
            return Some(k + 1);
        }
        n += byte_units(c);
        k += 1;
    }
    None
}

// text[from..] as an owned String
fn rest_of(text: &str, from: usize) -> String {
    push_span(String::new(), text, from, text.len())
}

fn cleared(x: Item) -> bool {
    x.status != Status::Running && !x.delivered && (x.corrected || x.corr_delivered)
}

// clearUnconfirmedCorrection over every non-running item: the cleared item indices
pub fn clear_corrections(items: &[Item]) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..items.len() {
        if cleared(items[i]) {
            out.push(i);
        }
    }
    out
}

// the readCommandResult shape check: usable or undefined
pub fn result_usable(has_output_file: bool, is_object: bool, id_match: bool, attempt_match: bool, code_ok: bool, reaped_bool: bool) -> bool {
    has_output_file && is_object && id_match && attempt_match && code_ok && reaped_bool
}

fn ended(status: Status, app_exit: bool) -> CommandEnd {
    CommandEnd { status, app_exit, reason: None, process: None }
}

// markUnknown
fn unknown_end(reason: UnknownReason, process: ProcessState) -> CommandEnd {
    CommandEnd { status: Status::Unknown, app_exit: false, reason: Some(reason), process: Some(process) }
}

fn app_closed(stop: Option<StopReason>, item_stop: ItemStop) -> bool {
    match stop {
        None => false,
        Some(s) => s == StopReason::Disconnect || item_stop == ItemStop::Closing,
    }
}

// restoreCommandEnd with markUnknown
pub fn command_end(f: &EndFacts) -> CommandEnd {
    if !f.has_result {
        if f.pid_present && f.pid_gone {
            return unknown_end(UnknownReason::FileMissingGone, ProcessState::Gone);
        }
        return unknown_end(UnknownReason::FileMissingUnchecked, ProcessState::Unchecked);
    }
    if app_closed(f.stop, f.item_stop) {
        if f.reaped {
            return ended(Status::Interrupted, true);
        }
        return unknown_end(UnknownReason::NotReaped, ProcessState::Unchecked);
    }
    match f.stop {
        Some(_) => {
            if f.item_stop == ItemStop::Timeout {
                return ended(Status::Timeout, false);
            }
            ended(Status::Stopped, false)
        }
        None => {
            if f.code_zero {
                return ended(Status::Completed, false);
            }
            ended(Status::Failed, false)
        }
    }
}

fn ending_of(has_code: bool, has_signal: bool) -> Ending {
    if has_code {
        Ending::ExitCode
    } else if has_signal {
        Ending::Signal
    } else {
        Ending::UnknownSignal
    }
}

// recordCommandEndError as restoreCommandEnd calls it (no failure text, folderHeld false): which sentences are written
pub fn end_error(failed: bool, has_code: bool, has_signal: bool, reaped: bool) -> EndError {
    if failed {
        return EndError { ending: Some(ending_of(has_code, has_signal)), not_reaped: !reaped };
    }
    EndError { ending: None, not_reaped: !reaped }
}

fn redact_cut(raw: &str, keys: &[String], escaped: &[String], limit: usize) -> String {
    let clean = redact_provider_keys(raw, keys, escaped);
    let end = error_cut(&clean, limit);
    push_span(String::new(), &clean, 0, end)
}

// recordOutputFileError / readCommandResult fileError: redacted, then the first 1000 units
pub fn output_file_error(raw: &str, keys: &[String], escaped: &[String]) -> String {
    redact_cut(raw, keys, escaped, 1000)
}

// recordCommandEndError's error / reason / reasonEn (the host joins the parts): redacted, then the first 4000 units
pub fn end_error_text(joined: &str, keys: &[String], escaped: &[String]) -> String {
    redact_cut(joined, keys, escaped, 4000)
}

// recordOutputFileError's meta rule: `raw_units` is raw.length, `clean_same` is clean === raw
pub fn wire_keep(has_i18n: bool, raw_units: usize, clean_same: bool) -> WireKeep {
    if !has_i18n || raw_units > 1000 {
        return WireKeep::Drop;
    }
    if clean_same {
        return WireKeep::Keep;
    }
    WireKeep::Redact
}

// the `tailCut` fallback of readCommandResult: `units` is tail.length
pub fn tail_cut(tail_cut: Option<bool>, units: usize) -> bool {
    match tail_cut {
        None => units >= TAIL_UNITS,
        Some(b) => b,
    }
}

// redactedCommandTail
pub fn command_tail(tail: &str, cut: bool, keys: &[String], escaped: &[String]) -> String {
    let clean = redact_provider_keys(tail, keys, escaped);
    let mut from: usize = 0;
    if cut {
        match after_newline(&clean) {
            Some(k) => from = k,
            None => from = skip_units(&clean, 256),
        }
    }
    let kept = rest_of(&clean, from);
    let units = units_of(&kept);
    if units <= TAIL_UNITS {
        return kept;
    }
    rest_of(&kept, skip_units(&kept, units - TAIL_UNITS))
}

// markWorkerUnknown
pub fn worker_unknown(pid_present: bool, pid_gone: bool) -> CommandEnd {
    if !pid_present {
        return unknown_end(UnknownReason::Worker, ProcessState::Unchecked);
    }
    if pid_gone {
        return unknown_end(UnknownReason::WorkerGone, ProcessState::Gone);
    }
    unknown_end(UnknownReason::WorkerUnchecked, ProcessState::Unchecked)
}

// runEndOf; `running` (and the attempt-only `preparing`) is Unknown
pub fn run_end_of(status: Status) -> RunEnd {
    match status {
        Status::Completed => RunEnd::Ok,
        Status::Failed => RunEnd::Failed,
        Status::Timeout => RunEnd::Timeout,
        Status::Stopped => RunEnd::Stopped,
        Status::Interrupted => RunEnd::Interrupted,
        Status::Running | Status::Unknown | Status::Preparing => RunEnd::Unknown,
    }
}

// the B-253 run closing rule: the end endRunOnly writes, or None to leave the run
pub fn close_last_run(status: Status, has_run: bool, run_ended: bool) -> Option<RunEnd> {
    if has_run && !run_ended && (status == Status::Unknown || status == Status::Interrupted) {
        return Some(run_end_of(status));
    }
    None
}

// the stale filter: the running non-write item indices
pub fn stale(items: &[Item]) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..items.len() {
        if items[i].status == Status::Running && items[i].mode != Mode::Write {
            out.push(i);
        }
    }
    out
}

fn noticed(x: Item, stale: bool) -> bool {
    if x.mode == Mode::Write || x.status == Status::Running || x.delivered || x.restart_queued {
        return false;
    }
    if stale {
        return true;
    }
    if !x.restart_notice {
        return false;
    }
    if x.status == Status::Interrupted {
        return x.interruption;
    }
    x.status == Status::Unknown
}

// the three groups of one noticed item (holdRestored is the Restored one)
fn group_of(noticed: bool, s: Status) -> Notice {
    if !noticed {
        return Notice::Quiet;
    }
    if s == Status::Interrupted {
        return Notice::Interrupted;
    }
    if s == Status::Unknown {
        return Notice::Unknown;
    }
    Notice::Restored
}

// the notice filter and its three groups; `stale` is the ascending result of `stale`
pub fn notice_groups(items: &[Item], stale: &[usize]) -> Vec<Notice> {
    let mut out = Vec::with_capacity(items.len());
    let mut next: usize = 0;
    for i in 0..items.len() {
        let mut is_stale = false;
        if next < stale.len() && stale[next] == i {
            is_stale = true;
            next += 1;
        }
        out.push(group_of(noticed(items[i], is_stale), items[i].status));
    }
    out
}

// the correction group of one item
fn corrects(x: Item, notice: Notice) -> bool {
    x.mode != Mode::Write && x.status != Status::Running && x.delivered && x.corrected && !x.corr_delivered && notice == Notice::Quiet
}

// the correction group: the item indices in it (`notices` is notice_groups' result)
pub fn correction_ids(items: &[Item], notices: &[Notice]) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..items.len() {
        if corrects(items[i], notices[i]) {
            out.push(i);
        }
    }
    out
}

fn drops_apply(a: ApplyFacts) -> bool {
    a.state == MainApply::Scheduled && a.by != ApplyBy::User && a.by != ApplyBy::Auto
}

// the main-apply clear rule: the indices of the scheduled main applies not by user / auto
pub fn clear_main_apply(applies: &[ApplyFacts]) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..applies.len() {
        if drops_apply(applies[i]) {
            out.push(i);
        }
    }
    out
}

fn op_change(s: OpStage) -> OpChange {
    match s {
        OpStage::Preparing => OpChange::WasPreparing,
        OpStage::Writing => OpChange::WasWriting,
        OpStage::Other => OpChange::Keep,
    }
}

// the write op interrupt rule: per op
pub fn interrupt_ops(stages: &[OpStage]) -> Vec<OpChange> {
    let mut out = Vec::with_capacity(stages.len());
    for &s in stages {
        out.push(op_change(s));
    }
    out
}

// attemptLive
pub fn attempt_live(status: Status) -> bool {
    status == Status::Preparing || status == Status::Running
}

// the live attempts of a write item: their indices, none unless the item is running
pub fn live_attempts(item: Status, attempts: &[Status]) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..attempts.len() {
        if item == Status::Running && attempt_live(attempts[i]) {
            out.push(i);
        }
    }
    out
}

// lastAttemptRun: the last run index with the attempt id
pub fn last_attempt_run(attempt_ids: &[String], id: &str) -> Option<usize> {
    let mut k = attempt_ids.len();
    while k > 0 {
        k -= 1;
        if attempt_ids[k] == id {
            return Some(k);
        }
    }
    None
}
