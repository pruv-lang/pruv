#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerMode { Research, Generate, Write, Check }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegMode { Research, Generate, Write, Check, Command }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role { Research, Design, Implement, Verify, Review, Chores, Debate, Docs, Translate }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedBy { Target, Role, ModeRole, Auto, Setting }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenBlock { Participant, InputClosed, NoChat, Temporary }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineState { Checking, Ready, Missing, UnsupportedVersion, LoginRequired, UsageLimit, Unknown }

#[derive(Clone, Debug, Default)]
pub struct Target {
    pub engine: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub account: Option<String>,
    pub speed: Option<String>
}

#[derive(Clone, Debug)]
pub struct Requested {
    pub mode: Option<WorkerMode>,
    pub role: Option<Role>,
    pub target: Option<Target>,
    pub folder: Option<String>,
    pub timeout: Option<i64>
}

#[derive(Clone, Debug)]
pub struct Direct {
    pub task: String,
    pub mode: Option<WorkerMode>,
    pub role: Option<Role>,
    pub target: Option<Target>,
    pub folder: Option<String>,
    pub timeout: Option<i64>
}

#[derive(Clone, Debug)]
pub struct StoredDelegation {
    pub task: String,
    pub mode: DelegMode,
    pub directory: String,
    pub engine: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub speed: Option<String>,
    pub account_id: Option<String>,
    pub timeout_minutes: Option<i64>,
    pub resolved_by: Option<ResolvedBy>,
    pub requested: Option<Requested>,
    pub direct: Option<Direct>
}

#[derive(Clone, Debug)]
pub struct Prefill {
    pub task: Option<String>,
    pub mode: Option<WorkerMode>,
    pub role: Option<Role>,
    pub target: Option<Target>,
    pub folder: Option<String>,
    pub timeout: Option<i64>,
    pub from_run: bool
}

#[derive(Clone, Debug)]
pub struct BlockFacts {
    pub participant: bool,
    pub input_open: bool,
    pub has_chat: bool,
    pub temporary: bool
}

#[derive(Clone, Debug)]
pub struct Install {
    pub action_update: bool,
    pub waiting: bool
}

#[derive(Clone, Debug)]
pub struct EngineFacts {
    pub worker: bool,
    pub state: EngineState,
    pub install: Option<Install>
}

#[derive(Clone, Debug)]
pub struct AccountModels {
    pub id: String,
    pub models: Vec<String>
}

#[derive(Clone, Debug)]
pub struct ModeChange {
    pub target: Target,
    pub timeout: Option<i64>
}

pub fn timeout_default(mode: WorkerMode) -> i64 {
    match mode {
        WorkerMode::Write => 30,
        WorkerMode::Check => 30,
        _ => 15,
    }
}

fn nonempty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

pub fn prefill_of(item: &StoredDelegation) -> Prefill {
    let requested = item.requested.as_ref();
    let direct = item.direct.as_ref();
    let task = Some(direct.map_or(&item.task, |record| &record.task).clone());
    if requested.is_none() && direct.is_none() {
        let mode = match item.mode {
            DelegMode::Research => Some(WorkerMode::Research),
            DelegMode::Generate => Some(WorkerMode::Generate),
            DelegMode::Write => Some(WorkerMode::Write),
            DelegMode::Check => Some(WorkerMode::Check),
            DelegMode::Command => None,
        };
        let target = if item.resolved_by == Some(ResolvedBy::Target) {
            item.engine.as_deref().and_then(nonempty).map(|engine| Target {
                engine: Some(engine),
                model: item.model.as_deref().and_then(nonempty),
                effort: item.effort.as_deref().and_then(nonempty),
                speed: item.speed.as_deref().and_then(nonempty),
                account: item.account_id.clone(),
            })
        } else {
            None
        };
        return Prefill {
            task, mode, role: None, target, folder: nonempty(&item.directory),
            timeout: item.timeout_minutes, from_run: true,
        };
    }
    Prefill {
        task,
        mode: requested.and_then(|r| r.mode).or_else(|| direct.and_then(|d| d.mode)),
        role: requested.and_then(|r| r.role).or_else(|| direct.and_then(|d| d.role)),
        target: requested.and_then(|r| r.target.as_ref()).or_else(|| direct.and_then(|d| d.target.as_ref())).cloned(),
        folder: requested.and_then(|r| r.folder.as_ref()).or_else(|| direct.and_then(|d| d.folder.as_ref())).cloned(),
        timeout: requested.and_then(|r| r.timeout).or_else(|| direct.and_then(|d| d.timeout)),
        from_run: false,
    }
}

pub fn open_block(f: &BlockFacts) -> Option<OpenBlock> {
    if f.participant { return Some(OpenBlock::Participant); }
    if !f.input_open { return Some(OpenBlock::InputClosed); }
    if !f.has_chat { return Some(OpenBlock::NoChat); }
    if f.temporary { return Some(OpenBlock::Temporary); }
    None
}

fn install_busy(install: Option<&Install>) -> bool {
    install.is_some_and(|i| !(i.action_update && i.waiting))
}

pub fn engine_ready(f: &EngineFacts) -> bool {
    f.worker && !matches!(f.state, EngineState::Missing | EngineState::UnsupportedVersion)
        && !install_busy(f.install.as_ref())
}

pub fn models_of(account: Option<&str>, accounts: &[AccountModels], engine_models: &[String]) -> Vec<String> {
    let own = account.filter(|a| *a != "default")
        .and_then(|a| accounts.iter().find(|record| record.id == a));
    own.filter(|record| !record.models.is_empty()).map_or(engine_models, |record| &record.models)
        .iter().filter(|id| *id != "default").cloned().collect()
}

pub fn mode_changed(t: &Target, supported: bool, touched: bool, mode: WorkerMode) -> ModeChange {
    let timeout = (!touched).then(|| timeout_default(mode));
    let target = if t.engine.is_some() && !supported { Target::default() } else { t.clone() };
    ModeChange { target, timeout }
}
