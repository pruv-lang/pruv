#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Normal,
    Warn,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyKind {
    Present,
    Checking,
    Failed,
    Unknown,
    Extra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Win {
    pub used_pct: u32,
    pub passed: bool,
    pub has_scope: bool,
    pub pct_order: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipSummary {
    pub empty: EmptyKind,
    pub worst: Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcctCode {
    Login,
    NeedLogin,
    Checking,
    Failed,
    NoValue,
    Window(Level),
    EmptyWindows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcctFacts {
    pub logging_in: bool,
    pub needs_login: bool,
    pub top_found: bool,
    pub top_pct: u32,
    pub checking: bool,
    pub error: bool,
    pub has_windows: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopWindow {
    pub found: bool,
    pub index: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunRow {
    pub id: u64,
    pub at_ms: u64,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Stopping,
    Running,
    WaitingApproval,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Stopping,
    Summarizing,
    Compacting,
    Replying,
    Asking,
    Approval,
    Inactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunFacts {
    pub status: SessionStatus,
    pub summarizing: bool,
    pub compacting: bool,
    pub asking: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtxNext {
    Cap,
    Off,
    Over,
    OverNoCompact,
    Normal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CtxView {
    pub warn: bool,
    pub danger: bool,
    pub next: CtxNext,
}

pub fn limit_level(used_pct: u32) -> Level {
    if used_pct >= 100 {
        Level::Danger
    } else if used_pct >= 80 {
        Level::Warn
    } else {
        Level::Normal
    }
}

fn empty_kind(seen: bool, base: bool, checking: bool, error: bool) -> EmptyKind {
    if seen {
        EmptyKind::Present
    } else if !base {
        EmptyKind::Extra
    } else if checking {
        EmptyKind::Checking
    } else if error {
        EmptyKind::Failed
    } else {
        EmptyKind::Unknown
    }
}

pub fn chip_view(wins: Vec<Win>, base: bool, checking: bool, error: bool) -> ChipSummary {
    let mut seen = false;
    let mut worst = Level::Normal;
    if base {
        for win in wins {
            if !win.has_scope {
                seen = true;
                if !win.passed {
                    worst = worst.max(limit_level(win.used_pct));
                }
            }
        }
    }
    ChipSummary {
        empty: empty_kind(seen, base, checking, error),
        worst,
    }
}

pub fn acct_code(f: AcctFacts) -> AcctCode {
    if f.logging_in {
        AcctCode::Login
    } else if f.needs_login {
        AcctCode::NeedLogin
    } else if f.top_found {
        AcctCode::Window(limit_level(f.top_pct))
    } else if f.checking {
        AcctCode::Checking
    } else if f.error {
        AcctCode::Failed
    } else if f.has_windows {
        AcctCode::EmptyWindows
    } else {
        AcctCode::NoValue
    }
}

pub fn top_window(wins: Vec<Win>) -> TopWindow {
    let mut best: Option<(u32, Win)> = None;
    for (index, win) in wins.into_iter().enumerate() {
        if !win.passed
            && best.is_none_or(|(_, previous)| {
                (!win.has_scope, win.pct_order) > (!previous.has_scope, previous.pct_order)
            })
        {
            best = Some((index as u32, win));
        }
    }
    match best {
        Some((index, _)) => TopWindow { found: true, index },
        None => TopWindow { found: false, index: 0 },
    }
}

pub fn running_rows(mut rows: Vec<RunRow>) -> Vec<RunRow> {
    rows.retain(|row| row.active);
    rows.sort_by(|a, b| b.at_ms.cmp(&a.at_ms));
    rows
}

pub fn base_status(f: RunFacts) -> RunStatus {
    if f.status == SessionStatus::Stopping {
        RunStatus::Stopping
    } else if f.summarizing {
        RunStatus::Summarizing
    } else if f.compacting {
        RunStatus::Compacting
    } else if f.status == SessionStatus::Running {
        RunStatus::Replying
    } else if f.status == SessionStatus::WaitingApproval {
        if f.asking {
            RunStatus::Asking
        } else {
            RunStatus::Approval
        }
    } else {
        RunStatus::Inactive
    }
}

pub fn context_view(tokens: u64, limit_known: bool, limit: u64, can_compact: bool) -> CtxView {
    let warn = limit_known && tokens >= limit;
    let danger = tokens >= 250000;
    let next = if danger {
        CtxNext::Cap
    } else if !limit_known {
        CtxNext::Off
    } else if warn {
        if can_compact {
            CtxNext::Over
        } else {
            CtxNext::OverNoCompact
        }
    } else {
        CtxNext::Normal
    };
    CtxView { warn, danger, next }
}
