use std::collections::HashSet;

#[derive(Clone, Copy)]
pub struct Span { pub start: usize, pub end: usize }
#[derive(Clone, Copy)]
pub enum TimedKind { Once, Hourly, Daily, Weekdays, Weekly }
#[derive(Clone, Copy)]
pub enum Event { PrOpened, ChecksFailed, IssueLabeled }
#[derive(Clone, Copy)]
pub enum Load { Ready, Loading, Failed }
#[derive(Clone, Copy)]
pub enum Tier { Cheap, Mid, Strong }
#[derive(Clone, Copy)]
pub enum Account { Unset, Auto, Login, Extra }
#[derive(Clone, Copy)]
pub enum Fallback { Inherit, On, Off }
#[derive(Clone, Copy)]
pub enum ChatPick { New, Nothing, Missing, Prefixed, Same }
#[derive(Clone, Copy)]
pub enum DraftError {
    NameRequired, Folder, DateTime, Minute, Time, Interval, Timeout, LocalLoading, ScriptLoading, CommandFailed,
    Command, OneLine, TooLong, Prompt, GhNoGit, Labels, PickProblem, Account, PrecheckLoading, PrecheckFailed,
    PrecheckOneLine, PrecheckTooLong, StopMaxRuns, StopUntil, StopWhen, EngineAnySameChat,
}

fn space_width(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    let a = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle = b[i + 1];
        let c = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    return 0;
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    return 0;
}

fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start = lo;
    while start < hi {
        let width = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start = start + width;
    }
    return start;
}

fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end = hi;
    while end > lo {
        let width = space_before(text, lo, end);
        if width == 0 { break; }
        end = end - width;
    }
    return end;
}

fn trim_span(text: &str, lo: usize, hi: usize) -> Span {
    let start = trim_start(text, lo, hi);
    let end = trim_end(text, start, hi);
    return Span { start, end };
}

fn has_text(text: &str) -> bool {
    let span = trim_span(text, 0, text.len());
    return span.start < span.end;
}

fn list(text: &str, authors: bool) -> Vec<Span> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut seen = HashSet::<&str>::new();
    let mut lo: usize = 0;
    let mut hi: usize = 0;
    let mut done = false;
    while !done {
        if hi == b.len() || b[hi] == 44 {
            let span = trim_span(text, lo, hi);
            if span.start < span.end {
                let fresh = seen.insert(&text[span.start..span.end]);
                if fresh {
                    let mut start = span.start;
                    if authors && b[start] == 64 { start = start + 1; }
                    out.push(Span { start, end: span.end });
                }
            }
            if hi == b.len() {
                done = true;
            } else {
                hi = hi + 1;
                lo = hi;
            }
        } else {
            hi = hi + 1;
        }
    }
    return out;
}

pub fn split_list(text: &str) -> Vec<Span> { return list(text, false); }
pub fn author_list(text: &str) -> Vec<Span> { return list(text, true); }

fn decimal(b: &[u8], span: &Span, limit: usize) -> Option<i64> {
    let mut i = span.start;
    let mut n: usize = 0;
    while i < span.end {
        let byte = b[i];
        if byte < 48 || byte > 57 { return None; }
        n = n * 10 + usize::from(byte - 48);
        if n > limit { return None; }
        i = i + 1;
    }
    if n == 0 { return None; }
    return Some(n as i64);
}

fn line_error(b: &[u8], span: &Span, strict: bool) -> bool {
    let mut i = span.start;
    while i < span.end {
        let byte = b[i];
        if byte == 10 || byte == 13 { return true; }
        if strict {
            if (byte < 32 && byte != 9) || byte == 127 { return true; }
            if byte == 194 && span.end - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return true; }
            if byte == 226 && span.end - i >= 3 && b[i + 1] == 128
                && (b[i + 2] == 168 || b[i + 2] == 169) { return true; }
        }
        i = i + 1;
    }
    return false;
}

fn exceeds(b: &[u8], span: &Span, limit: usize, utf16: bool) -> bool {
    let mut i = span.start;
    let mut count: usize = 0;
    while i < span.end {
        let byte = b[i];
        if byte < 128 || byte >= 192 {
            count = count + 1;
            if utf16 && byte >= 240 { count = count + 1; }
            if count > limit { return true; }
        }
        i = i + 1;
    }
    return false;
}

pub fn timed_check(kind: TimedKind, date: &str, time: &str, minute: Option<i64>) -> Option<DraftError> {
    match kind {
        TimedKind::Once => {
            if date.is_empty() || time.is_empty() { return Some(DraftError::DateTime); }
        }
        TimedKind::Hourly => {
            match minute {
                Some(value) => { if value < 0 || value > 59 { return Some(DraftError::Minute); } }
                None => { return Some(DraftError::Minute); }
            }
        }
        _ => {
            if time.is_empty() { return Some(DraftError::Time); }
        }
    }
    return None;
}

pub struct TaskDraft {
    pub name: String,
    pub project: String,
    pub woken: bool,
    // None: the "every N seconds" repeat.
    pub kind: Option<TimedKind>,
    pub date: String,
    pub time: String,
    pub minute: Option<i64>,
    pub every: String,
    pub local: bool,
    pub timeout: String,
    pub command_state: Load,
    pub saved_script: bool,
    pub command: String,
}

pub struct TaskOk { pub every: Option<i64>, pub timeout: Option<i64> }

pub fn task_check(draft: &TaskDraft) -> Result<TaskOk, DraftError> {
    if !has_text(&draft.name) { return Err(DraftError::NameRequired); }
    if draft.project.is_empty() { return Err(DraftError::Folder); }
    let mut every_seconds: Option<i64> = None;
    if !draft.woken {
        match draft.kind {
            None => {
                let every: &str = &draft.every;
                let bytes = every.as_bytes();
                let span = trim_span(every, 0, bytes.len());
                every_seconds = decimal(bytes, &span, 86400);
                if every_seconds.is_none() { return Err(DraftError::Interval); }
            }
            Some(timed) => {
                if let Some(error) = timed_check(timed, &draft.date, &draft.time, draft.minute) { return Err(error); }
            }
        }
    }
    let mut timeout_seconds: Option<i64> = None;
    if draft.local {
        let timeout: &str = &draft.timeout;
        let bytes = timeout.as_bytes();
        let span = trim_span(timeout, 0, bytes.len());
        if span.start == span.end {
            timeout_seconds = Some(60);
        } else {
            timeout_seconds = decimal(bytes, &span, 3600);
            if timeout_seconds.is_none() { return Err(DraftError::Timeout); }
        }
    }
    match draft.command_state {
        Load::Loading => {
            if draft.saved_script { return Err(DraftError::ScriptLoading); }
            return Err(DraftError::LocalLoading);
        }
        Load::Failed => { return Err(DraftError::CommandFailed); }
        Load::Ready => {}
    }
    let command: &str = &draft.command;
    let bytes = command.as_bytes();
    let span = trim_span(command, 0, bytes.len());
    if span.start == span.end { return Err(DraftError::Command); }
    if line_error(bytes, &span, true) { return Err(DraftError::OneLine); }
    if exceeds(bytes, &span, 2000, true) { return Err(DraftError::TooLong); }
    return Ok(TaskOk { every: every_seconds, timeout: timeout_seconds });
}

pub struct AiDraft {
    pub name: String,
    pub prompt: String,
    pub project: String,
    // None: the GitHub event repeat.
    pub kind: Option<TimedKind>,
    pub is_git: bool,
    pub event: Event,
    pub labels: String,
    pub branch: String,
    pub drafts: bool,
    pub date: String,
    pub time: String,
    pub minute: Option<i64>,
    pub pick_problem: bool,
    pub tier: Option<Tier>,
    pub account: Account,
    pub check_locked: bool,
    pub precheck_state: Load,
    pub precheck: String,
    pub attach: bool,
    pub editing: bool,
    pub stop_max: String,
    pub stop_date: String,
    pub stop_time: String,
    pub saved_until: bool,
    pub saved_date: String,
    pub saved_time: String,
    pub stop_when: String,
    pub chat: String,
    pub fallback: Fallback,
    pub saved_fixed_account: bool,
    pub saved_engine_any: bool,
    pub saved_fallback: bool,
}

#[derive(Clone, Copy)]
pub enum PrecheckOut { Omit, Send, Clear }
#[derive(Clone, Copy)]
pub enum Until { Omit, Saved, Built }
#[derive(Clone, Copy)]
pub enum EngineAny { Omit, Set(Tier), Clear }
#[derive(Clone, Copy)]
pub enum AccountOut { Auto, Saved, Login, Draft }
#[derive(Clone, Copy)]
pub enum FallbackOut { Omit, Set(bool), Clear }

pub struct AiOk {
    pub max_runs: Option<i64>,
    pub branch: bool,
    pub drafts: bool,
    pub precheck: PrecheckOut,
    pub attach: bool,
    pub until: Until,
    pub when: bool,
    pub engine_any: EngineAny,
    pub account: AccountOut,
    pub fallback: FallbackOut,
}

fn account_out(draft: &AiDraft, chat: ChatPick) -> AccountOut {
    if draft.tier.is_some() { return AccountOut::Auto; }
    let picked = match chat { ChatPick::Prefixed => draft.chat.len() > 2, _ => false };
    if !picked { return AccountOut::Draft; }
    if let Account::Auto = draft.account { return AccountOut::Auto; }
    if draft.saved_fixed_account { return AccountOut::Saved; }
    return AccountOut::Login;
}

pub fn ai_check(draft: &AiDraft, chat: ChatPick) -> Result<AiOk, DraftError> {
    if !has_text(&draft.name) { return Err(DraftError::NameRequired); }
    if !has_text(&draft.prompt) { return Err(DraftError::Prompt); }
    if draft.project.is_empty() { return Err(DraftError::Folder); }
    let mut branch = false;
    let mut drafts = false;
    let mut github = false;
    let mut once = false;
    match draft.kind {
        None => {
            github = true;
            if !draft.is_git { return Err(DraftError::GhNoGit); }
            let labels = split_list(&draft.labels);
            match draft.event {
                Event::PrOpened => {
                    branch = has_text(&draft.branch);
                    drafts = draft.drafts;
                }
                Event::ChecksFailed => { branch = has_text(&draft.branch); }
                Event::IssueLabeled => {
                    if labels.is_empty() { return Err(DraftError::Labels); }
                }
            }
        }
        Some(timed) => {
            once = match timed { TimedKind::Once => true, _ => false };
            if let Some(error) = timed_check(timed, &draft.date, &draft.time, draft.minute) { return Err(error); }
        }
    }
    if draft.pick_problem { return Err(DraftError::PickProblem); }
    let any = draft.tier.is_some();
    let unset = match draft.account { Account::Unset => true, _ => false };
    if !any && unset { return Err(DraftError::Account); }
    let mut check = PrecheckOut::Omit;
    let mut attach = false;
    if !draft.check_locked && !github {
        match draft.precheck_state {
            Load::Loading => { return Err(DraftError::PrecheckLoading); }
            Load::Failed => { return Err(DraftError::PrecheckFailed); }
            Load::Ready => {}
        }
        let precheck: &str = &draft.precheck;
        let bytes = precheck.as_bytes();
        let span = trim_span(precheck, 0, bytes.len());
        if line_error(bytes, &span, false) { return Err(DraftError::PrecheckOneLine); }
        if exceeds(bytes, &span, 2000, true) { return Err(DraftError::PrecheckTooLong); }
        if span.start < span.end {
            check = PrecheckOut::Send;
            attach = draft.attach;
        } else if draft.editing {
            check = PrecheckOut::Clear;
        }
    }
    let mut max_runs: Option<i64> = None;
    let mut until = Until::Omit;
    let mut when = false;
    if !once {
        let stop_max: &str = &draft.stop_max;
        let max_bytes = stop_max.as_bytes();
        let max_span = trim_span(stop_max, 0, max_bytes.len());
        if max_span.start < max_span.end {
            max_runs = decimal(max_bytes, &max_span, 999);
            if max_runs.is_none() { return Err(DraftError::StopMaxRuns); }
        }
        if !draft.stop_date.is_empty() || !draft.stop_time.is_empty() {
            if draft.stop_date.is_empty() || draft.stop_time.is_empty() { return Err(DraftError::StopUntil); }
            if draft.saved_until && draft.saved_date == draft.stop_date && draft.saved_time == draft.stop_time {
                until = Until::Saved;
            } else {
                until = Until::Built;
            }
        }
        let stop_when: &str = &draft.stop_when;
        let when_bytes = stop_when.as_bytes();
        let when_span = trim_span(stop_when, 0, when_bytes.len());
        if when_span.start < when_span.end {
            if exceeds(when_bytes, &when_span, 500, false) { return Err(DraftError::StopWhen); }
            when = true;
        }
    }
    let same = match chat { ChatPick::New => false, ChatPick::Nothing => false, _ => true };
    if any && same { return Err(DraftError::EngineAnySameChat); }
    let engine_any = match draft.tier {
        Some(tier) => EngineAny::Set(tier),
        None => if draft.saved_engine_any { EngineAny::Clear } else { EngineAny::Omit },
    };
    let account = account_out(draft, chat);
    let fallback = match draft.fallback {
        Fallback::On => FallbackOut::Set(true),
        Fallback::Off => FallbackOut::Set(false),
        Fallback::Inherit => if draft.saved_fallback { FallbackOut::Clear } else { FallbackOut::Omit },
    };
    return Ok(AiOk { max_runs, branch, drafts, precheck: check, attach,
                     until, when, engine_any, account, fallback });
}

pub fn chat_choice(chat: &str, missing_id: &str) -> ChatPick {
    if chat == "new" { return ChatPick::New; }
    if chat == "none" { return ChatPick::Nothing; }
    if chat == "missing" && !missing_id.is_empty() { return ChatPick::Missing; }
    let bytes = chat.as_bytes();
    if bytes.len() >= 2 && bytes[0] == 115 && bytes[1] == 58 { return ChatPick::Prefixed; }
    return ChatPick::Same;
}
