use super::*;

fn to_worker_mode(v: &WorkerMode) -> sol::WorkerMode {
    match v {
        WorkerMode::Research => sol::WorkerMode::Research,
        WorkerMode::Generate => sol::WorkerMode::Generate,
        WorkerMode::Write => sol::WorkerMode::Write,
        WorkerMode::Check => sol::WorkerMode::Check,
    }
}

fn to_deleg_mode(v: &DelegMode) -> sol::DelegMode {
    match v {
        DelegMode::Research => sol::DelegMode::Research,
        DelegMode::Generate => sol::DelegMode::Generate,
        DelegMode::Write => sol::DelegMode::Write,
        DelegMode::Check => sol::DelegMode::Check,
        DelegMode::Command => sol::DelegMode::Command,
    }
}

fn to_role(v: &Role) -> sol::Role {
    match v {
        Role::Research => sol::Role::Research,
        Role::Design => sol::Role::Design,
        Role::Implement => sol::Role::Implement,
        Role::Verify => sol::Role::Verify,
        Role::Review => sol::Role::Review,
        Role::Chores => sol::Role::Chores,
        Role::Debate => sol::Role::Debate,
        Role::Docs => sol::Role::Docs,
        Role::Translate => sol::Role::Translate,
    }
}

fn to_resolved_by(v: &ResolvedBy) -> sol::ResolvedBy {
    match v {
        ResolvedBy::Target => sol::ResolvedBy::Target,
        ResolvedBy::Role => sol::ResolvedBy::Role,
        ResolvedBy::ModeRole => sol::ResolvedBy::ModeRole,
        ResolvedBy::Auto => sol::ResolvedBy::Auto,
        ResolvedBy::Setting => sol::ResolvedBy::Setting,
    }
}

fn to_engine_state(v: &EngineState) -> sol::EngineState {
    match v {
        EngineState::Checking => sol::EngineState::Checking,
        EngineState::Ready => sol::EngineState::Ready,
        EngineState::Missing => sol::EngineState::Missing,
        EngineState::UnsupportedVersion => sol::EngineState::UnsupportedVersion,
        EngineState::LoginRequired => sol::EngineState::LoginRequired,
        EngineState::UsageLimit => sol::EngineState::UsageLimit,
        EngineState::Unknown => sol::EngineState::Unknown,
    }
}

fn to_target(s: &Target) -> sol::Target {
    sol::Target {
        engine: match &s.engine { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        model: match &s.model { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        effort: match &s.effort { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        account: match &s.account { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        speed: match &s.speed { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
    }
}

fn to_requested(s: &Requested) -> sol::Requested {
    sol::Requested {
        mode: match &s.mode { Option::Some(v) => Option::Some(sol::WorkerModeValue { value: to_worker_mode(v) }), Option::None => Option::None },
        role: match &s.role { Option::Some(v) => Option::Some(sol::RoleValue { value: to_role(v) }), Option::None => Option::None },
        target: match &s.target { Option::Some(v) => Option::Some(to_target(v)), Option::None => Option::None },
        folder: match &s.folder { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        timeout: match &s.timeout { Option::Some(v) => Option::Some(*v), Option::None => Option::None },
    }
}

fn to_direct(s: &Direct) -> sol::Direct {
    sol::Direct {
        task: (&s.task).to_string(),
        mode: match &s.mode { Option::Some(v) => Option::Some(sol::WorkerModeValue { value: to_worker_mode(v) }), Option::None => Option::None },
        role: match &s.role { Option::Some(v) => Option::Some(sol::RoleValue { value: to_role(v) }), Option::None => Option::None },
        target: match &s.target { Option::Some(v) => Option::Some(to_target(v)), Option::None => Option::None },
        folder: match &s.folder { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        timeout: match &s.timeout { Option::Some(v) => Option::Some(*v), Option::None => Option::None },
    }
}

fn to_stored_delegation(s: &StoredDelegation) -> sol::StoredDelegation {
    sol::StoredDelegation {
        task: (&s.task).to_string(),
        mode: to_deleg_mode(&s.mode),
        directory: (&s.directory).to_string(),
        engine: match &s.engine { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        model: match &s.model { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        effort: match &s.effort { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        speed: match &s.speed { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        account_id: match &s.account_id { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        timeout_minutes: match &s.timeout_minutes { Option::Some(v) => Option::Some(*v), Option::None => Option::None },
        resolved_by: match &s.resolved_by { Option::Some(v) => Option::Some(sol::ResolvedByValue { value: to_resolved_by(v) }), Option::None => Option::None },
        requested: match &s.requested { Option::Some(v) => Option::Some(to_requested(v)), Option::None => Option::None },
        direct: match &s.direct { Option::Some(v) => Option::Some(to_direct(v)), Option::None => Option::None },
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

fn to_install(s: &Install) -> sol::Install {
    sol::Install {
        action_update: s.action_update,
        waiting: s.waiting,
    }
}

fn to_engine_facts(s: &EngineFacts) -> sol::EngineFacts {
    sol::EngineFacts {
        worker: s.worker,
        state: to_engine_state(&s.state),
        install: match &s.install { Option::Some(v) => Option::Some(to_install(v)), Option::None => Option::None },
    }
}

fn to_account_models(s: &AccountModels) -> sol::AccountModels {
    sol::AccountModels {
        id: (&s.id).to_string(),
        models: s.models.clone(),
    }
}

fn from_worker_mode(v: &sol::WorkerMode) -> WorkerMode {
    match v {
        sol::WorkerMode::Research => WorkerMode::Research,
        sol::WorkerMode::Generate => WorkerMode::Generate,
        sol::WorkerMode::Write => WorkerMode::Write,
        sol::WorkerMode::Check => WorkerMode::Check,
    }
}

fn from_role(v: &sol::Role) -> Role {
    match v {
        sol::Role::Research => Role::Research,
        sol::Role::Design => Role::Design,
        sol::Role::Implement => Role::Implement,
        sol::Role::Verify => Role::Verify,
        sol::Role::Review => Role::Review,
        sol::Role::Chores => Role::Chores,
        sol::Role::Debate => Role::Debate,
        sol::Role::Docs => Role::Docs,
        sol::Role::Translate => Role::Translate,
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

fn from_target(s: &sol::Target) -> Target {
    Target {
        engine: match &s.engine { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        model: match &s.model { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        effort: match &s.effort { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        account: match &s.account { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        speed: match &s.speed { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
    }
}

fn from_prefill(s: &sol::Prefill) -> Prefill {
    Prefill {
        task: match &s.task { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        mode: match &s.mode { Option::Some(v) => Option::Some(from_worker_mode(&v.value)), Option::None => Option::None },
        role: match &s.role { Option::Some(v) => Option::Some(from_role(&v.value)), Option::None => Option::None },
        target: match &s.target { Option::Some(v) => Option::Some(from_target(v)), Option::None => Option::None },
        folder: match &s.folder { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        timeout: match &s.timeout { Option::Some(v) => Option::Some(*v), Option::None => Option::None },
        from_run: s.from_run,
    }
}

fn from_mode_change(s: &sol::ModeChange) -> ModeChange {
    ModeChange {
        target: Target {
            engine: match &s.engine { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
            model: match &s.model { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
            effort: match &s.effort { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
            account: match &s.account { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
            speed: match &s.speed { Option::Some(v) => Option::Some(v.to_string()), Option::None => Option::None },
        },
        timeout: match &s.timeout { Option::Some(v) => Option::Some(*v), Option::None => Option::None },
    }
}

pub(super) fn evaluate(case: &Case) -> Output {
    match case {
        Case::Timeout(mode) => Output::Timeout(sol::timeout_default(to_worker_mode(mode))),
        Case::Prefill(item) => Output::Prefill(from_prefill(&sol::prefill_of(&to_stored_delegation(item)))),
        Case::Block(facts) => Output::Block(sol::open_block(to_block_facts(facts)).as_ref().map(from_open_block)),
        Case::Engine(facts) => Output::Engine(sol::engine_ready(to_engine_facts(facts))),
        Case::Models(account, accounts, models) => {
            let rows: Vec<_> = accounts.iter().map(to_account_models).collect();
            Output::Models(sol::models_of(account, &rows, models))
        }
        Case::Change(target, supported, touched, mode) =>
            Output::Change(from_mode_change(&sol::mode_changed(&to_target(target), *supported, *touched, to_worker_mode(mode)))),
    }
}

// Perf inputs already in the port's types (built before the timed region); `call` keeps the port's own result.
pub(super) enum Input {
    Timeout(sol::WorkerMode), Prefill(sol::StoredDelegation), Block(sol::BlockFacts), Engine(sol::EngineFacts),
    Models(Option<String>, Vec<sol::AccountModels>, Vec<String>), Change(sol::Target, bool, bool, sol::WorkerMode),
}

pub(super) fn input(case: &Case) -> Input {
    match case {
        Case::Timeout(mode) => Input::Timeout(to_worker_mode(mode)),
        Case::Prefill(item) => Input::Prefill(to_stored_delegation(item)),
        Case::Block(facts) => Input::Block(to_block_facts(facts)),
        Case::Engine(facts) => Input::Engine(to_engine_facts(facts)),
        Case::Models(account, accounts, models) =>
            Input::Models(account.clone(), accounts.iter().map(to_account_models).collect(), models.clone()),
        Case::Change(target, supported, touched, mode) =>
            Input::Change(to_target(target), *supported, *touched, to_worker_mode(mode)),
    }
}

pub(super) fn call(input: &Input) {
    match input {
        Input::Timeout(mode) => { black_box(sol::timeout_default(*mode)); }
        Input::Prefill(item) => { black_box(sol::prefill_of(item)); }
        Input::Block(facts) => { black_box(sol::open_block(*facts)); }
        Input::Engine(facts) => { black_box(sol::engine_ready(facts.clone())); }
        Input::Models(account, accounts, models) => { black_box(sol::models_of(account, accounts, models)); }
        Input::Change(target, supported, touched, mode) => { black_box(sol::mode_changed(target, *supported, *touched, *mode)); }
    }
}
