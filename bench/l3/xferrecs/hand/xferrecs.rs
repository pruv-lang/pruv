// LMAP-XV hand Rust (written first): Lair dc75b4738 src/backend/transfer/records.ts, the decision half of the chat copy
// record allow-lists. Each table is an enum value and each field a Spec (check + required); the host reads every own
// field of the `unknown` record into a FieldVal (README.md "Entries") and builds the output objects from the flags.

#[derive(Clone, Copy)]
pub enum Table {
    Attachment, Execution, TurnDelivery, AutoContinue, Steer, SteerCut, Turn, Target, Requested, Direct, PriorUsage, Run,
    Launch, Contract, Times, Delegation,
}

// the checks of records.ts 11-18; OneOf(n) is `oneOf` over n values
#[derive(Clone, Copy)]
pub enum Check {
    IsString, IsNumber, IsBoolean, IsTrue, IsObject, OneOf(usize), ListOfString, ListOfObject, ListOfActivity,
    OrNullString, OrNullObject, OrNullNumber,
}

#[derive(Clone, Copy)]
pub struct Spec { pub check: Check, pub required: bool }

// the type of one host value; Absent is a missing or undefined field, NonFinite a NaN / infinite number
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Absent, Str, Num, NonFinite, Bool, Obj, Arr, Null }

// one_of: a string's index in the field's oneOf list; is_true: the boolean true; all_*: what every element of an array
// is (all three true for an empty array)
#[derive(Clone, Copy)]
pub struct FieldVal {
    pub kind: Kind, pub one_of: Option<usize>, pub is_true: bool, pub all_str: bool, pub all_obj: bool, pub all_act: bool,
}

// a nested record: its keep flags and whether the output keeps it
pub struct Group { pub keep: bool, pub flags: Vec<bool> }

// transferTurn; valid false = 'transfer-invalid-record' (everything else empty)
pub struct TurnPlan {
    pub valid: bool, pub turn: Vec<bool>, pub progress_default: bool, pub usage_default: bool, pub execution: Group,
    pub delivery: Group, pub auto_continue: Group,
}

// transferDelegation; valid false = 'transfer-invalid-record'
pub struct DelegationPlan {
    pub valid: bool, pub delegation: Vec<bool>, pub requested: Group, pub requested_target: Group, pub direct: Group,
    pub direct_target: Group,
}

// one kept element of pickEach: its index in the list and its keep flags
pub struct Kept { pub index: usize, pub keep: Vec<bool> }

// ENGINE_IDS (src/shared/contracts.ts:466): codex, claude, agy, grok, opencode, kiro, qwen, gemini, copilot, cursor
pub fn engine_count() -> usize {
    10
}

// WORKER_MODE (records.ts:119): research, generate, write, check
pub fn worker_mode_count() -> usize {
    4
}

pub fn table_count() -> usize {
    16
}

pub fn field_count(t: Table) -> usize {
    match t {
        Table::Attachment => 9,
        Table::Execution => 13,
        Table::TurnDelivery => 4,
        Table::AutoContinue => 2,
        Table::Steer => 9,
        Table::SteerCut => 3,
        Table::Turn => 59,
        Table::Target => 4,
        Table::Requested => 5,
        Table::Direct => 11,
        Table::PriorUsage => 5,
        Table::Run => 22,
        Table::Launch => 2,
        Table::Contract => 4,
        Table::Times => 5,
        Table::Delegation => 61,
    }
}

fn req(check: Check) -> Spec {
    Spec { check, required: true }
}

fn opt(check: Check) -> Spec {
    Spec { check, required: false }
}

// one table per fn, one arm per field in the TS key order
fn attachment_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // id
        1 => req(Check::IsString), // name
        2 => req(Check::IsString), // path
        3 => req(Check::OneOf(2)), // mode
        4 => req(Check::IsNumber), // size
        5 => opt(Check::IsString), // sha256
        6 => req(Check::IsString), // createdAt
        7 => opt(Check::IsNumber), // durationMs
        _ => opt(Check::IsObject), // scene
    }
}

fn execution_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::OneOf(10)), // engine
        1 => req(Check::IsString), // model
        2 => req(Check::IsString), // projectPath
        3 => req(Check::OneOf(1)), // approvalPolicy
        4 => req(Check::OneOf(4)), // sandbox
        5 => opt(Check::IsString), // approval
        6 => opt(Check::OrNullString), // effort
        7 => opt(Check::IsString), // speed
        8 => opt(Check::IsString), // mode
        9 => opt(Check::IsTrue), // requestScoped
        10 => opt(Check::IsString), // modeLimits
        11 => opt(Check::IsObject), // modeLimitsI18n
        _ => opt(Check::ListOfString), // folders
    }
}

fn turn_delivery_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::ListOfString), // delegationIds
        1 => req(Check::IsNumber), // chars
        2 => opt(Check::IsString), // text
        _ => opt(Check::ListOfString), // childIds
    }
}

fn auto_continue_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // of
        _ => req(Check::IsNumber), // round
    }
}

fn steer_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // id
        1 => req(Check::IsString), // text
        2 => req(Check::IsString), // createdAt
        3 => req(Check::OneOf(4)), // status
        4 => opt(Check::ListOfString), // delivery
        5 => opt(Check::IsBoolean), // deliveryCut
        6 => opt(Check::ListOfObject), // attachments
        7 => opt(Check::IsObject), // cut
        _ => opt(Check::IsTrue), // cancelled
    }
}

fn steer_cut_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // at
        1 => opt(Check::IsString), // reply
        _ => opt(Check::IsString), // messageId
    }
}

fn turn_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // id
        1 => req(Check::OneOf(4)), // status
        2 => req(Check::IsString), // prompt
        3 => req(Check::IsString), // reply
        4 => req(Check::IsString), // createdAt
        5 => opt(Check::IsString), // progress
        6 => opt(Check::OrNullObject), // usage
        7 => opt(Check::IsString), // completedAt
        8 => opt(Check::IsString), // error
        9 => opt(Check::IsObject), // errorI18n
        10 => opt(Check::IsObject), // progressI18n
        11 => opt(Check::OneOf(7)), // failure
        12 => opt(Check::OneOf(2)), // failureCause
        13 => opt(Check::OneOf(1)), // interruption
        14 => opt(Check::IsString), // unknownResolvedAt
        15 => opt(Check::IsString), // persistenceError
        16 => opt(Check::OneOf(2)), // dispatch
        17 => opt(Check::IsString), // dispatchedAt
        18 => opt(Check::ListOfObject), // approvals
        19 => opt(Check::ListOfObject), // appActions
        20 => opt(Check::ListOfObject), // asyncQuestions
        21 => opt(Check::IsObject), // browser
        22 => opt(Check::ListOfObject), // attachments
        23 => opt(Check::ListOfObject), // resultFiles
        24 => opt(Check::ListOfObject), // generated
        25 => opt(Check::IsObject), // execution
        26 => opt(Check::IsObject), // restartAsk
        27 => opt(Check::IsTrue), // noParentReport
        28 => opt(Check::IsObject), // answerLanguage
        29 => opt(Check::IsObject), // copiedFrom
        30 => opt(Check::IsObject), // imported
        31 => opt(Check::IsObject), // plan
        32 => opt(Check::IsString), // planOf
        33 => opt(Check::IsString), // reviseOf
        34 => opt(Check::ListOfString), // engineModels
        35 => opt(Check::IsNumber), // costUsd
        36 => opt(Check::IsObject), // handoff
        37 => opt(Check::IsObject), // relocated
        38 => opt(Check::IsObject), // delivery
        39 => opt(Check::IsObject), // rules
        40 => opt(Check::IsObject), // context
        41 => opt(Check::IsObject), // evidence
        42 => opt(Check::ListOfObject), // chatRefs
        43 => opt(Check::ListOfObject), // merged
        44 => opt(Check::ListOfObject), // steers
        45 => opt(Check::ListOfActivity), // activity
        46 => opt(Check::ListOfObject), // nativeAgents
        47 => opt(Check::IsNumber), // activityDropped
        48 => opt(Check::IsObject), // recovery
        49 => opt(Check::IsObject), // autoContinue
        50 => opt(Check::IsString), // recoveryEnd
        51 => opt(Check::ListOfObject), // changes
        52 => opt(Check::IsNumber), // changesDropped
        53 => opt(Check::ListOfString), // suggestions
        54 => opt(Check::IsObject), // report
        55 => opt(Check::IsObject), // memory
        56 => opt(Check::ListOfObject), // memoryCandidates
        57 => opt(Check::IsString), // settingsTopic
        _ => opt(Check::ListOfObject), // autoCompactions
    }
}

fn target_spec(i: usize) -> Spec {
    match i {
        0 => opt(Check::OneOf(10)), // engine
        1 => opt(Check::IsString), // model
        2 => opt(Check::IsString), // effort
        _ => opt(Check::IsString), // speed
    }
}

fn requested_spec(i: usize) -> Spec {
    match i {
        0 => opt(Check::IsObject), // target
        1 => opt(Check::IsString), // role
        2 => opt(Check::OneOf(4)), // mode
        3 => opt(Check::IsString), // folder
        _ => opt(Check::IsNumber), // timeoutMinutes
    }
}

fn direct_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // requestId
        1 => req(Check::IsString), // clientRequestId
        2 => req(Check::IsString), // task
        3 => req(Check::IsString), // at
        4 => req(Check::IsString), // approval
        5 => opt(Check::IsObject), // target
        6 => opt(Check::IsString), // role
        7 => opt(Check::OneOf(4)), // mode
        8 => opt(Check::IsString), // folder
        9 => opt(Check::IsNumber), // timeoutMinutes
        _ => opt(Check::IsString), // continueOf
    }
}

fn prior_usage_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::OneOf(10)), // engine
        1 => req(Check::IsString), // model
        2 => opt(Check::OrNullObject), // usage
        3 => opt(Check::ListOfString), // engineModels
        _ => opt(Check::IsNumber), // costUsd
    }
}

fn run_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // id
        1 => req(Check::OneOf(4)), // kind
        2 => opt(Check::IsString), // attemptId
        3 => req(Check::IsString), // turnId
        4 => req(Check::IsObject), // contract
        5 => req(Check::OneOf(10)), // engine
        6 => req(Check::IsString), // model
        7 => opt(Check::IsString), // effort
        8 => opt(Check::IsString), // speed
        9 => opt(Check::IsString), // end
        10 => opt(Check::IsString), // reportState
        11 => opt(Check::IsObject), // report
        12 => opt(Check::IsBoolean), // contractMet
        13 => req(Check::IsObject), // times
        14 => req(Check::ListOfObject), // launches
        15 => opt(Check::OrNullObject), // usage
        16 => opt(Check::IsObject), // subUsage
        17 => opt(Check::IsString), // usageScope
        18 => opt(Check::IsNumber), // costUsd
        19 => opt(Check::IsObject), // boundary
        20 => opt(Check::ListOfString), // rulesLoaded
        _ => opt(Check::IsNumber), // modelCalls
    }
}

fn launch_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // at
        _ => req(Check::OneOf(2)), // reason
    }
}

fn contract_spec(i: usize) -> Spec {
    match i {
        0 => opt(Check::IsString), // task
        1 => req(Check::ListOfString), // done
        2 => req(Check::OneOf(2)), // doneSource
        _ => opt(Check::IsString), // returns
    }
}

fn times_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // assignedAt
        1 => opt(Check::IsString), // launchedAt
        2 => opt(Check::IsString), // firstToolAt
        3 => opt(Check::IsString), // endedAt
        _ => opt(Check::IsString), // queuedAt
    }
}

fn delegation_spec(i: usize) -> Spec {
    match i {
        0 => req(Check::IsString), // id
        1 => req(Check::IsString), // turnId
        2 => req(Check::OneOf(6)), // status
        3 => req(Check::OneOf(5)), // mode
        4 => req(Check::IsString), // directory
        5 => req(Check::IsString), // task
        6 => req(Check::IsString), // createdAt
        7 => opt(Check::OneOf(10)), // engine
        8 => opt(Check::IsString), // model
        9 => opt(Check::IsString), // command
        10 => opt(Check::IsString), // description
        11 => opt(Check::IsNumber), // timeoutMinutes
        12 => opt(Check::OrNullNumber), // exitCode
        13 => opt(Check::IsBoolean), // outputTruncated
        14 => opt(Check::IsString), // outputFileError
        15 => opt(Check::IsObject), // outputFileErrorI18n
        16 => opt(Check::IsString), // resultFileError
        17 => opt(Check::IsString), // unknownReason
        18 => opt(Check::IsObject), // unknownReasonI18n
        19 => opt(Check::OneOf(3)), // unknownProcess
        20 => opt(Check::IsString), // unknownReleasedAt
        21 => opt(Check::IsNumber), // attempt
        22 => opt(Check::IsString), // retryOf
        23 => opt(Check::IsString), // followupOf
        24 => opt(Check::IsNumber), // followupCount
        25 => opt(Check::OneOf(4)), // stopReason
        26 => opt(Check::IsString), // completedAt
        27 => opt(Check::IsString), // result
        28 => opt(Check::IsBoolean), // resultTruncated
        29 => opt(Check::IsBoolean), // hasResult
        30 => opt(Check::IsObject), // archived
        31 => opt(Check::IsString), // partialResult
        32 => opt(Check::ListOfObject), // toolFailures
        33 => opt(Check::IsString), // error
        34 => opt(Check::IsObject), // errorI18n
        35 => opt(Check::OrNullObject), // usage
        36 => opt(Check::ListOfString), // engineModels
        37 => opt(Check::IsNumber), // costUsd
        38 => opt(Check::IsString), // deliveredTurnId
        39 => opt(Check::IsString), // correctedAt
        40 => opt(Check::IsString), // correctionDeliveredTurnId
        41 => opt(Check::IsString), // role
        42 => opt(Check::IsString), // policySource
        43 => opt(Check::IsString), // effort
        44 => opt(Check::IsString), // speed
        45 => opt(Check::IsString), // fallback
        46 => opt(Check::IsObject), // fallbackI18n
        47 => opt(Check::IsObject), // startChoice
        48 => opt(Check::IsObject), // requested
        49 => opt(Check::IsTrue), // deliveryCanceled
        50 => opt(Check::OneOf(1)), // interruption
        51 => opt(Check::OneOf(2)), // origin
        52 => opt(Check::IsObject), // direct
        53 => opt(Check::IsString), // deadlineAt
        54 => opt(Check::IsObject), // resolved
        55 => opt(Check::ListOfObject), // priorUsage
        56 => opt(Check::IsString), // leftover
        57 => opt(Check::IsObject), // activitySummary
        58 => opt(Check::ListOfObject), // activity
        59 => opt(Check::ListOfObject), // runs
        _ => opt(Check::OneOf(5)), // outcome
    }
}
// field i of a table (i < field_count(t))
fn field_spec(t: Table, i: usize) -> Spec {
    match t {
        Table::Attachment => attachment_spec(i),
        Table::Execution => execution_spec(i),
        Table::TurnDelivery => turn_delivery_spec(i),
        Table::AutoContinue => auto_continue_spec(i),
        Table::Steer => steer_spec(i),
        Table::SteerCut => steer_cut_spec(i),
        Table::Turn => turn_spec(i),
        Table::Target => target_spec(i),
        Table::Requested => requested_spec(i),
        Table::Direct => direct_spec(i),
        Table::PriorUsage => prior_usage_spec(i),
        Table::Run => run_spec(i),
        Table::Launch => launch_spec(i),
        Table::Contract => contract_spec(i),
        Table::Times => times_spec(i),
        Table::Delegation => delegation_spec(i),
    }
}

// `value !== undefined && check(value)`
fn check_ok(check: Check, v: &FieldVal) -> bool {
    match check {
        Check::IsString => v.kind == Kind::Str,
        Check::IsNumber => v.kind == Kind::Num,
        Check::IsBoolean => v.kind == Kind::Bool,
        Check::IsTrue => v.kind == Kind::Bool && v.is_true,
        Check::IsObject => v.kind == Kind::Obj,
        Check::OneOf(n) => v.kind == Kind::Str && matches!(v.one_of, Some(m) if m < n),
        Check::ListOfString => v.kind == Kind::Arr && v.all_str,
        Check::ListOfObject => v.kind == Kind::Arr && v.all_obj,
        Check::ListOfActivity => v.kind == Kind::Arr && v.all_act,
        Check::OrNullString => v.kind == Kind::Null || v.kind == Kind::Str,
        Check::OrNullObject => v.kind == Kind::Null || v.kind == Kind::Obj,
        Check::OrNullNumber => v.kind == Kind::Null || v.kind == Kind::Num,
    }
}

// the keep flag of field f of one record; false past the record
fn flag(t: Table, fields: &[FieldVal], f: usize) -> bool {
    f < fields.len() && check_ok(field_spec(t, f).check, &fields[f])
}

// pick's early return: false when a required field is missing or fails its check
fn pick_ok(t: Table, fields: &[FieldVal]) -> bool {
    for (f, v) in fields.iter().enumerate() {
        let spec = field_spec(t, f);
        if spec.required && !check_ok(spec.check, v) {
            return false;
        }
    }
    true
}

// pick's copy loop: one keep flag per field (present and passing its check)
fn keep_flags(t: Table, fields: &[FieldVal]) -> Vec<bool> {
    let mut out = Vec::with_capacity(fields.len());
    for (f, v) in fields.iter().enumerate() {
        out.push(check_ok(field_spec(t, f).check, v));
    }
    out
}

// a nested group behind the outer field flag `top` (`if (x) out.x = x; else delete`)
fn group(t: Table, fields: &[FieldVal], top: bool) -> Group {
    Group { keep: top && pick_ok(t, fields), flags: keep_flags(t, fields) }
}

fn no_group() -> Group {
    Group { keep: false, flags: Vec::new() }
}

// pick: None when a required field fails; `fields` holds exactly field_count(t) values
pub fn pick_mask(t: Table, fields: &[FieldVal]) -> Option<Vec<bool>> {
    if !pick_ok(t, fields) {
        return None;
    }
    Some(keep_flags(t, fields))
}

// pickEach over elements of field_count(t) fields each, flat row-major
pub fn pick_each(t: Table, fields: &[FieldVal]) -> Vec<Kept> {
    let mut out = Vec::new();
    for (index, element) in fields.chunks_exact(field_count(t)).enumerate() {
        if pick_ok(t, element) {
            out.push(Kept { index, keep: keep_flags(t, element) });
        }
    }
    out
}

// transferTurn. Turn field indexes: progress 5, usage 6, execution 25, delivery 38, autoContinue 49.
pub fn turn_plan(turn: &[FieldVal], execution: &[FieldVal], delivery: &[FieldVal], auto_continue: &[FieldVal]) -> TurnPlan {
    if !pick_ok(Table::Turn, turn) {
        return TurnPlan {
            valid: false, turn: Vec::new(), progress_default: false, usage_default: false, execution: no_group(),
            delivery: no_group(), auto_continue: no_group(),
        };
    }
    TurnPlan {
        valid: true,
        turn: keep_flags(Table::Turn, turn),
        progress_default: !flag(Table::Turn, turn, 5),
        usage_default: !flag(Table::Turn, turn, 6),
        execution: group(Table::Execution, execution, flag(Table::Turn, turn, 25)),
        delivery: group(Table::TurnDelivery, delivery, flag(Table::Turn, turn, 38)),
        auto_continue: group(Table::AutoContinue, auto_continue, flag(Table::Turn, turn, 49)),
    }
}

// transferDelegation. Delegation field indexes: requested 48, direct 52; target is field 0 of REQUESTED and field 5 of
// DIRECT. withTarget's target pick has no required field, so the target group is kept whenever its record is kept with a
// target object.
pub fn delegation_plan(delegation: &[FieldVal], requested: &[FieldVal], requested_target: &[FieldVal], direct: &[FieldVal],
                       direct_target: &[FieldVal]) -> DelegationPlan {
    if !pick_ok(Table::Delegation, delegation) {
        return DelegationPlan {
            valid: false, delegation: Vec::new(), requested: no_group(), requested_target: no_group(), direct: no_group(),
            direct_target: no_group(),
        };
    }
    let r_keep = flag(Table::Delegation, delegation, 48) && pick_ok(Table::Requested, requested);
    let x_keep = flag(Table::Delegation, delegation, 52) && pick_ok(Table::Direct, direct);
    DelegationPlan {
        valid: true,
        delegation: keep_flags(Table::Delegation, delegation),
        requested: group(Table::Requested, requested, r_keep),
        requested_target: group(Table::Target, requested_target, r_keep && flag(Table::Requested, requested, 0)),
        direct: group(Table::Direct, direct, x_keep),
        direct_target: group(Table::Target, direct_target, x_keep && flag(Table::Direct, direct, 5)),
    }
}

// the runs flatMap: a run stays when it, its contract and its times all pass; kept run indexes in order
pub fn run_keep(run_ok: &[bool], contract_ok: &[bool], times_ok: &[bool]) -> Vec<usize> {
    let n = run_ok.len();
    let mut out = Vec::new();
    if contract_ok.len() != n || times_ok.len() != n {
        return out;
    }
    for i in 0..n {
        if run_ok[i] && contract_ok[i] && times_ok[i] {
            out.push(i);
        }
    }
    out
}
