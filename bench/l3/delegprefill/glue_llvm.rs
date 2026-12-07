use super::*;

use sol::pruv_elements as pe;
use sol::pruv_owned::PruvOwned;

fn owned_strings(strings: &[String]) -> PruvOwned<PruvOwned<u8>> {
    let mut out = PruvOwned::with_capacity(strings.len());
    for s in strings { out.push(PruvOwned::from_slice(s.as_bytes())); }
    out
}

fn to_worker_mode(v: &WorkerMode) -> pe::WorkerMode {
    match v {
        WorkerMode::Research => pe::WorkerMode::Research,
        WorkerMode::Generate => pe::WorkerMode::Generate,
        WorkerMode::Write => pe::WorkerMode::Write,
        WorkerMode::Check => pe::WorkerMode::Check,
    }
}

fn to_deleg_mode(v: &DelegMode) -> pe::DelegMode {
    match v {
        DelegMode::Research => pe::DelegMode::Research,
        DelegMode::Generate => pe::DelegMode::Generate,
        DelegMode::Write => pe::DelegMode::Write,
        DelegMode::Check => pe::DelegMode::Check,
        DelegMode::Command => pe::DelegMode::Command,
    }
}

fn to_role(v: &Role) -> pe::Role {
    match v {
        Role::Research => pe::Role::Research,
        Role::Design => pe::Role::Design,
        Role::Implement => pe::Role::Implement,
        Role::Verify => pe::Role::Verify,
        Role::Review => pe::Role::Review,
        Role::Chores => pe::Role::Chores,
        Role::Debate => pe::Role::Debate,
        Role::Docs => pe::Role::Docs,
        Role::Translate => pe::Role::Translate,
    }
}

fn to_resolved_by(v: &ResolvedBy) -> pe::ResolvedBy {
    match v {
        ResolvedBy::Target => pe::ResolvedBy::Target,
        ResolvedBy::Role => pe::ResolvedBy::Role,
        ResolvedBy::ModeRole => pe::ResolvedBy::ModeRole,
        ResolvedBy::Auto => pe::ResolvedBy::Auto,
        ResolvedBy::Setting => pe::ResolvedBy::Setting,
    }
}

fn to_engine_state(v: &EngineState) -> pe::EngineState {
    match v {
        EngineState::Checking => pe::EngineState::Checking,
        EngineState::Ready => pe::EngineState::Ready,
        EngineState::Missing => pe::EngineState::Missing,
        EngineState::UnsupportedVersion => pe::EngineState::UnsupportedVersion,
        EngineState::LoginRequired => pe::EngineState::LoginRequired,
        EngineState::UsageLimit => pe::EngineState::UsageLimit,
        EngineState::Unknown => pe::EngineState::Unknown,
    }
}

fn to_target(s: &Target) -> pe::Target {
    pe::Target {
        engine: match &s.engine { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        model: match &s.model { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        effort: match &s.effort { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        account: match &s.account { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        speed: match &s.speed { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
    }
}

fn to_requested(s: &Requested) -> pe::Requested {
    pe::Requested {
        mode: match &s.mode { Option::Some(v) => pe::PruvOption::Some(pe::WorkerModeValue { value: to_worker_mode(v) }), Option::None => pe::PruvOption::None },
        role: match &s.role { Option::Some(v) => pe::PruvOption::Some(pe::RoleValue { value: to_role(v) }), Option::None => pe::PruvOption::None },
        target: match &s.target { Option::Some(v) => pe::PruvOption::Some(to_target(v)), Option::None => pe::PruvOption::None },
        folder: match &s.folder { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        timeout: match &s.timeout { Option::Some(v) => pe::PruvOption::Some(*v), Option::None => pe::PruvOption::None },
    }
}

fn to_direct(s: &Direct) -> pe::Direct {
    pe::Direct {
        task: PruvOwned::from_slice((&s.task).as_bytes()),
        mode: match &s.mode { Option::Some(v) => pe::PruvOption::Some(pe::WorkerModeValue { value: to_worker_mode(v) }), Option::None => pe::PruvOption::None },
        role: match &s.role { Option::Some(v) => pe::PruvOption::Some(pe::RoleValue { value: to_role(v) }), Option::None => pe::PruvOption::None },
        target: match &s.target { Option::Some(v) => pe::PruvOption::Some(to_target(v)), Option::None => pe::PruvOption::None },
        folder: match &s.folder { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        timeout: match &s.timeout { Option::Some(v) => pe::PruvOption::Some(*v), Option::None => pe::PruvOption::None },
    }
}

fn to_stored_delegation(s: &StoredDelegation) -> pe::StoredDelegation {
    pe::StoredDelegation {
        task: PruvOwned::from_slice((&s.task).as_bytes()),
        mode: to_deleg_mode(&s.mode),
        directory: PruvOwned::from_slice((&s.directory).as_bytes()),
        engine: match &s.engine { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        model: match &s.model { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        effort: match &s.effort { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        speed: match &s.speed { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        account_id: match &s.account_id { Option::Some(v) => pe::PruvOption::Some(PruvOwned::from_slice(v.as_bytes())), Option::None => pe::PruvOption::None },
        timeout_minutes: match &s.timeout_minutes { Option::Some(v) => pe::PruvOption::Some(*v), Option::None => pe::PruvOption::None },
        resolved_by: match &s.resolved_by { Option::Some(v) => pe::PruvOption::Some(pe::ResolvedByValue { value: to_resolved_by(v) }), Option::None => pe::PruvOption::None },
        requested: match &s.requested { Option::Some(v) => pe::PruvOption::Some(to_requested(v)), Option::None => pe::PruvOption::None },
        direct: match &s.direct { Option::Some(v) => pe::PruvOption::Some(to_direct(v)), Option::None => pe::PruvOption::None },
    }
}

fn to_block_facts(s: &BlockFacts) -> sol::BlockFacts {
    sol::BlockFacts {
        participant: s.participant,
        input_open: s.input_open,
        has_chat: s.has_chat,
        temporary: s.temporary,
    }
}

fn to_install(s: &Install) -> pe::Install {
    pe::Install {
        action_update: s.action_update,
        waiting: s.waiting,
    }
}

fn to_engine_facts(s: &EngineFacts) -> pe::EngineFacts {
    pe::EngineFacts {
        worker: s.worker,
        state: to_engine_state(&s.state),
        install: match &s.install { Option::Some(v) => pe::PruvOption::Some(to_install(v)), Option::None => pe::PruvOption::None },
    }
}

fn to_account_models(s: &AccountModels) -> pe::AccountModels {
    pe::AccountModels {
        id: PruvOwned::from_slice((&s.id).as_bytes()),
        models: owned_strings(&s.models),
    }
}

fn from_worker_mode(v: &pe::WorkerMode) -> WorkerMode {
    match v {
        pe::WorkerMode::Research => WorkerMode::Research,
        pe::WorkerMode::Generate => WorkerMode::Generate,
        pe::WorkerMode::Write => WorkerMode::Write,
        pe::WorkerMode::Check => WorkerMode::Check,
    }
}

fn from_role(v: &pe::Role) -> Role {
    match v {
        pe::Role::Research => Role::Research,
        pe::Role::Design => Role::Design,
        pe::Role::Implement => Role::Implement,
        pe::Role::Verify => Role::Verify,
        pe::Role::Review => Role::Review,
        pe::Role::Chores => Role::Chores,
        pe::Role::Debate => Role::Debate,
        pe::Role::Docs => Role::Docs,
        pe::Role::Translate => Role::Translate,
    }
}

fn from_open_block(v: &sol::OpenBlock) -> OpenBlock {
    match v {
        sol::OpenBlock::Participant => OpenBlock::Participant,
        sol::OpenBlock::InputClosed => OpenBlock::InputClosed,
        sol::OpenBlock::NoChat => OpenBlock::NoChat,
        sol::OpenBlock::Temporary => OpenBlock::Temporary,
    }
}

fn from_target(s: &pe::Target) -> Target {
    Target {
        engine: match &s.engine { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        model: match &s.model { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        effort: match &s.effort { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        account: match &s.account { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        speed: match &s.speed { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
    }
}

fn from_prefill(s: &pe::Prefill) -> Prefill {
    Prefill {
        task: match &s.task { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        mode: match &s.mode { pe::PruvOption::Some(v) => Option::Some(from_worker_mode(&v.value)), pe::PruvOption::None => Option::None },
        role: match &s.role { pe::PruvOption::Some(v) => Option::Some(from_role(&v.value)), pe::PruvOption::None => Option::None },
        target: match &s.target { pe::PruvOption::Some(v) => Option::Some(from_target(v)), pe::PruvOption::None => Option::None },
        folder: match &s.folder { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        timeout: match &s.timeout { pe::PruvOption::Some(v) => Option::Some(*v), pe::PruvOption::None => Option::None },
        from_run: s.from_run,
    }
}

fn from_mode_change(s: &pe::ModeChange) -> ModeChange {
    ModeChange {
        target: Target {
            engine: match &s.engine { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
            model: match &s.model { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
            effort: match &s.effort { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
            account: match &s.account { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
            speed: match &s.speed { pe::PruvOption::Some(v) => Option::Some(String::from_utf8(v.as_slice().to_vec()).unwrap()), pe::PruvOption::None => Option::None },
        },
        timeout: match &s.timeout { pe::PruvOption::Some(v) => Option::Some(*v), pe::PruvOption::None => Option::None },
    }
}

pub(super) fn evaluate(case: &Case) -> Output {
    match case {
        Case::Timeout(mode) => Output::Timeout(sol::timeout_default(plain_mode(mode))),
        Case::Prefill(item) => Output::Prefill(from_prefill(&sol::prefill_of(&to_stored_delegation(item)))),
        Case::Block(facts) => Output::Block(sol::open_block(to_block_facts(facts)).as_ref().map(from_open_block)),
        Case::Engine(facts) => Output::Engine(sol::engine_ready(&to_engine_facts(facts))),
        Case::Models(account, accounts, models) => {
            let mut rows = PruvOwned::with_capacity(accounts.len());
            for account in accounts { rows.push(to_account_models(account)); }
            Output::Models(sol::models_of(account, &rows, models))
        }
        Case::Change(target, supported, touched, mode) =>
            Output::Change(from_mode_change(&sol::mode_changed(&to_target(target), *supported, *touched, plain_mode(mode)))),
    }
}

fn plain_mode(v: &WorkerMode) -> sol::WorkerMode {
    match v {
        WorkerMode::Research => sol::WorkerMode::Research,
        WorkerMode::Generate => sol::WorkerMode::Generate,
        WorkerMode::Write => sol::WorkerMode::Write,
        WorkerMode::Check => sol::WorkerMode::Check,
    }
}

// Perf inputs already in the port's types (built before the timed region); `call` keeps the port's own result.
pub(super) enum Input {
    Timeout(sol::WorkerMode), Prefill(pe::StoredDelegation), Block(sol::BlockFacts), Engine(pe::EngineFacts),
    Models(Option<String>, PruvOwned<pe::AccountModels>, Vec<String>), Change(pe::Target, bool, bool, sol::WorkerMode),
}

pub(super) fn input(case: &Case) -> Input {
    match case {
        Case::Timeout(mode) => Input::Timeout(plain_mode(mode)),
        Case::Prefill(item) => Input::Prefill(to_stored_delegation(item)),
        Case::Block(facts) => Input::Block(to_block_facts(facts)),
        Case::Engine(facts) => Input::Engine(to_engine_facts(facts)),
        Case::Models(account, accounts, models) => {
            let mut rows = PruvOwned::with_capacity(accounts.len());
            for account in accounts { rows.push(to_account_models(account)); }
            Input::Models(account.clone(), rows, models.clone())
        }
        Case::Change(target, supported, touched, mode) =>
            Input::Change(to_target(target), *supported, *touched, plain_mode(mode)),
    }
}

pub(super) fn call(input: &Input) {
    match input {
        Input::Timeout(mode) => { black_box(sol::timeout_default(*mode)); }
        Input::Prefill(item) => { black_box(sol::prefill_of(item)); }
        Input::Block(facts) => { black_box(sol::open_block(*facts)); }
        Input::Engine(facts) => { black_box(sol::engine_ready(facts)); }
        Input::Models(account, accounts, models) => { black_box(sol::models_of(account, accounts, models)); }
        Input::Change(target, supported, touched, mode) => { black_box(sol::mode_changed(target, *supported, *touched, *mode)); }
    }
}
