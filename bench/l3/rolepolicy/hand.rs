// Roles and layers are stored in declaration and precedence order respectively.
// A present empty list clears inherited targets. Legacy slots keep separate presence.
pub struct Target {
    engine: String,
    model: String,
    effort: String,
    account: String,
    speed: String,
}
pub struct Entry {
    role: String,
    usage: String,
    replace: bool,
    targets: Vec<Target>,
    has_first: bool,
    first: Target,
    has_second: bool,
    second: Target,
}
pub struct Assignment {
    engine: String,
    account: String,
}
pub struct Rules {
    frequency: String,
    rounds: i64,
    write: i64,
    applies: i64,
    has_notes: bool,
    notes: String,
    allowed: String,
    matchers: Vec<Target>,
    has_accounts: bool,
    accounts: Vec<Assignment>,
    fallback: i64,
}
pub struct Layer {
    source: String,
    roles: Vec<Entry>,
    rules: Rules,
}
pub struct Slot {
    target: Target,
    source: String,
}
pub struct Role {
    role: String,
    usage: String,
    source: String,
    slots: Vec<Slot>,
}
pub struct Representative {
    engine: String,
    account: String,
    source: String,
}
pub struct Policy {
    active: bool,
    roles: Vec<Role>,
    frequency: String,
    frequency_source: String,
    rounds: i64,
    rounds_source: String,
    write: bool,
    write_source: String,
    applies: bool,
    applies_source: String,
    notes: String,
    notes_source: String,
    allowed: String,
    allowed_source: String,
    matchers: Vec<Target>,
    accounts: Vec<Representative>,
    accounts_source: String,
}
pub struct Project {
    id: String,
    path: String,
    fallback: i64,
}
pub struct Session {
    project: String,
    path: String,
    fallback: i64,
    recovery: bool,
    order: Vec<Target>,
}
pub struct Field {
    key: String,
    kind: String,
    value: String,
}
pub struct Wire {
    key: String,
    name: String,
    blocked: String,
    blocked_en: String,
    speed: String,
    engine: String,
    field: String,
}
pub struct Parsed {
    target: Target,
    error: String,
    wire: Wire,
    code: String,
}
pub struct Folder {
    folder: String,
    error: String,
}
pub struct Model {
    id: String,
    resolved: String,
    label: String,
    label_key: String,
    named: String,
    base: String,
    efforts: Vec<String>,
    speeds: Vec<String>,
    has_efforts: bool,
    has_speeds: bool,
}
pub struct Window {
    id: String,
    scope: String,
    checked: i64,
    reset: i64,
    minutes: i64,
    used: f64,
}
pub struct Info {
    state: String,
    reset: i64,
    models: Vec<Model>,
    has_models: bool,
    windows: Vec<Window>,
    unlimited: bool,
    credits: bool,
}
pub struct Account {
    id: String,
    engine: String,
    name: String,
    blocked: String,
    wire: Wire,
    credit: bool,
    info: Info,
}
pub struct Candidate {
    account: String,
    name: String,
    preferred: bool,
    unusable: bool,
    metered: bool,
    credit: bool,
    info: Info,
}
pub struct Engine {
    id: String,
    label: String,
    enabled: bool,
    worker: bool,
    modes: Vec<String>,
    base: String,
    installing: bool,
    login: Account,
    candidates: Vec<Candidate>,
}
pub struct Context {
    engines: Vec<Engine>,
    accounts: Vec<Account>,
    main: Target,
    representatives: Vec<Assignment>,
    running: Vec<Assignment>,
    candidates: bool,
    no_credits: bool,
    order: Vec<Target>,
    now: i64,
}
pub struct Request {
    explicit: bool,
    target: Target,
    role: String,
    mode: String,
    main: Target,
    en: bool,
    attempts: i64,
    skip: Vec<i64>,
    order: Vec<Target>,
}
pub struct Choice {
    engine: String,
    from_id: String,
    from_name: String,
    to_id: String,
    to_name: String,
    reason: String,
    scope: String,
    credit: bool,
    to_engine: String,
    to_model: String,
}
pub struct Check {
    target: Target,
    known: bool,
    reason: String,
    name: String,
    blocked: String,
    whole: bool,
    wire: Wire,
    speed: String,
    choice: Choice,
    reset: i64,
    limited: bool,
}
pub struct Selection {
    target: Target,
    source: String,
    index: i64,
    fallback: String,
    wire: Wire,
    choice: Choice,
}
pub struct Decision {
    selected: Selection,
    by: String,
    role: String,
    filled: Vec<String>,
    writes: Vec<Selection>,
    error: String,
    wire: Wire,
    code: String,
}
pub struct Block {
    reason: String,
    scope: String,
    reset: i64,
}
pub struct Rating {
    index: i64,
    preferred: bool,
    excluded: bool,
    absent: bool,
    credit: bool,
    unknown: bool,
    room: f64,
    block: Block,
}
pub struct Pick {
    found: bool,
    account: String,
    switched: bool,
    previous: String,
    reason: String,
    scope: String,
    credit: bool,
    blocked: bool,
    reset: i64,
}
#[derive(Clone, Copy)]
pub struct Eligibility {
    unusable: bool,
    limit_only: bool,
    eligible: bool,
}
pub struct PickInput {
    engine: String,
    model: String,
    label: String,
    effort: String,
    speed: String,
    credits: bool,
    single: bool,
    now: i64,
}
fn empty_target() -> Target {
    return Target {
        engine: String::new(),
        model: String::new(),
        effort: String::new(),
        account: String::new(),
        speed: String::new(),
    };
}
fn empty_slot() -> Slot {
    return Slot {
        target: empty_target(),
        source: String::new(),
    };
}
fn empty_wire() -> Wire {
    return Wire {
        key: String::new(),
        name: String::new(),
        blocked: String::new(),
        blocked_en: String::new(),
        speed: String::new(),
        engine: String::new(),
        field: String::new(),
    };
}
fn empty_parsed() -> Parsed {
    return Parsed {
        target: empty_target(),
        error: String::new(),
        wire: empty_wire(),
        code: String::new(),
    };
}
fn empty_choice() -> Choice {
    return Choice {
        engine: String::new(),
        from_id: String::new(),
        from_name: String::new(),
        to_id: String::new(),
        to_name: String::new(),
        reason: String::new(),
        scope: String::new(),
        credit: false,
        to_engine: String::new(),
        to_model: String::new(),
    };
}
fn empty_check() -> Check {
    return Check {
        target: empty_target(),
        known: false,
        reason: String::new(),
        name: String::new(),
        blocked: String::new(),
        whole: false,
        wire: empty_wire(),
        speed: String::new(),
        choice: empty_choice(),
        reset: 0,
        limited: false,
    };
}
fn empty_selection() -> Selection {
    return Selection {
        target: empty_target(),
        source: String::new(),
        index: -1,
        fallback: String::new(),
        wire: empty_wire(),
        choice: empty_choice(),
    };
}
fn empty_decision() -> Decision {
    return Decision {
        selected: empty_selection(),
        by: String::new(),
        role: String::new(),
        filled: Vec::new(),
        writes: Vec::new(),
        error: String::new(),
        wire: empty_wire(),
        code: String::new(),
    };
}
fn empty_block() -> Block {
    return Block {
        reason: String::new(),
        scope: String::new(),
        reset: 0,
    };
}
fn empty_pick() -> Pick {
    return Pick {
        found: false,
        account: String::new(),
        switched: false,
        previous: String::new(),
        reason: String::new(),
        scope: String::new(),
        credit: false,
        blocked: false,
        reset: 0,
    };
}

fn copy_target(t: &Target) -> Target {
    return Target {
        engine: t.engine.clone(),
        model: t.model.clone(),
        effort: t.effort.clone(),
        account: t.account.clone(),
        speed: t.speed.clone(),
    };
}
fn slot(t: &Target, source: &str) -> Slot {
    return Slot {
        target: copy_target(t),
        source: String::from(source),
    };
}
pub fn app_use(role: &str) -> String {
    if role == "debate" || role == "docs" || role == "translate" {
        return String::from("off");
    }
    if role == "design" || role == "verify" {
        return String::from("main");
    }
    return String::from("delegate");
}
pub fn role_default_mode(role: &str) -> String {
    if role == "implement" {
        return String::from("write");
    }
    if role == "chores" || role == "docs" || role == "translate" {
        return String::from("generate");
    }
    return String::from("research");
}
pub fn mode_default_role(mode: &str) -> String {
    if mode == "write" {
        return String::from("implement");
    }
    if mode == "check" {
        return String::from("verify");
    }
    if mode == "generate" {
        return String::from("chores");
    }
    return String::from("research");
}
fn accounts_only(layer: &Layer) -> bool {
    let r: &Rules = &layer.rules;
    return r.has_accounts
        && layer.roles.is_empty()
        && r.frequency.is_empty()
        && r.rounds < 0
        && r.write < 0
        && r.applies < 0
        && !r.has_notes
        && r.allowed.is_empty();
}
// Resolve the two legacy positions before compacting holes. Later list replacements
// discard both positions and the tail, including inherited source information.
fn merge_role_slots(layers: &Vec<Layer>, role: &str) -> Role {
    let mut usage: String = app_use(role);
    let mut source: String = String::from("app");
    let mut first: Slot = empty_slot();
    let mut second: Slot = empty_slot();
    let mut base: i64 = -1;
    for j in 0..layers.len() {
        let l: &Layer = &layers[j];
        for e in &l.roles {
            if e.role != role {
                continue;
            }
            if !e.usage.is_empty() {
                usage = e.usage.clone();
                source = l.source.clone();
            }
            if e.replace {
                first = empty_slot();
                second = empty_slot();
                base = j as i64;
                for i in 0..e.targets.len() {
                    if i >= 2 {
                        break;
                    }
                    let t: &Target = &e.targets[i];
                    if i == 0 {
                        first = slot(t, &l.source);
                    } else if i == 1 {
                        second = slot(t, &l.source);
                    }
                }
            } else {
                if e.has_first {
                    first = slot(&e.first, &l.source);
                }
                if e.has_second {
                    second = slot(&e.second, &l.source);
                }
            }
        }
    }
    let mut slots: Vec<Slot> = Vec::new();
    if !first.target.engine.is_empty() {
        slots.push(first);
    }
    if !second.target.engine.is_empty() {
        slots.push(second);
    }
    if base >= 0 && base < layers.len() as i64 {
        let layer: &Layer = &layers[((base) as usize)];
        for entry in &layer.roles {
            if entry.role == role {
                for j in 0..entry.targets.len() {
                    if j >= 2 {
                        let row: &Target = &entry.targets[j];
                        slots.push(slot(row, &layer.source));
                    }
                }
            }
        }
    }
    return Role {
        role: String::from(role),
        usage: usage,
        source: source,
        slots: slots,
    };
}
pub fn resolve_policy(layers: &Vec<Layer>, roles: &Vec<String>, engines: &Vec<String>) -> Policy {
    let mut p: Policy = Policy {
        active: false,
        roles: Vec::new(),
        frequency: String::from("normal"),
        frequency_source: String::from("app"),
        rounds: 0,
        rounds_source: String::from("app"),
        write: true,
        write_source: String::from("app"),
        applies: false,
        applies_source: String::from("app"),
        notes: String::new(),
        notes_source: String::from("app"),
        allowed: String::from("all"),
        allowed_source: String::from("app"),
        matchers: Vec::new(),
        accounts: Vec::new(),
        accounts_source: String::from("app"),
    };
    for id in roles {
        p.roles.push(merge_role_slots(layers, id));
    }
    for l in layers {
        let r: &Rules = &l.rules;
        if !accounts_only(l) {
            p.active = true;
        }
        if !r.frequency.is_empty() {
            p.frequency = r.frequency.clone();
            p.frequency_source = l.source.clone();
        }
        if r.rounds >= 0 {
            p.rounds = r.rounds;
            p.rounds_source = l.source.clone();
        }
        if r.write >= 0 {
            p.write = r.write == 1;
            p.write_source = l.source.clone();
        }
        if r.applies >= 0 {
            p.applies = r.applies == 1;
            p.applies_source = l.source.clone();
        }
        if r.has_notes {
            p.notes = r.notes.clone();
            p.notes_source = l.source.clone();
        }
        if !r.allowed.is_empty() {
            p.allowed = r.allowed.clone();
            p.allowed_source = l.source.clone();
            p.matchers = Vec::new();
            for m in &r.matchers {
                p.matchers.push(copy_target(m));
            }
        }
        if !r.accounts.is_empty() {
            p.accounts_source = l.source.clone();
        }
    }
    p.accounts = representatives(layers, engines);
    return p;
}
fn representatives(layers: &Vec<Layer>, engines: &Vec<String>) -> Vec<Representative> {
    let mut result: Vec<Representative> = Vec::new();
    for engine in engines {
        let mut source: String = String::new();
        let mut account: String = String::new();
        for l in layers {
            for a in &l.rules.accounts {
                if a.engine == *engine {
                    account = a.account.clone();
                    source = l.source.clone();
                }
            }
        }
        if !source.is_empty() {
            result.push(Representative {
                engine: engine.clone(),
                account: account,
                source: source,
            });
        }
    }
    return result;
}
fn has(items: &Vec<String>, value: &str) -> bool {
    for item in items {
        if item == value {
            return true;
        }
    }
    return false;
}
pub fn account_key(account: &str) -> String {
    if account.is_empty() {
        return String::from("default");
    }
    return String::from(account);
}
pub fn matches_target(m: &Target, t: &Target) -> bool {
    if m.engine != t.engine
        || (!m.model.is_empty() && m.model != t.model)
        || (!m.effort.is_empty() && m.effort != t.effort)
    {
        return false;
    }
    if m.account.is_empty() {
        return true;
    }
    if t.account.is_empty() {
        return m.account == "default";
    }
    return m.account == t.account;
}
pub fn target_allowed(p: &Policy, t: &Target) -> bool {
    if p.allowed == "all" {
        return true;
    }
    for m in &p.matchers {
        if matches_target(m, t) {
            return true;
        }
    }
    return false;
}
fn resolved_account(t: &Target, main: &Target, reps: &Vec<Assignment>) -> String {
    if !t.account.is_empty() {
        return t.account.clone();
    }
    for rep in reps {
        if rep.engine == t.engine && !rep.account.is_empty() {
            return rep.account.clone();
        }
    }
    if main.engine == t.engine {
        return account_key(&main.account);
    }
    return String::from("default");
}
// Message data from the service, role and delegation tables at a7f495457.
fn msg_target_shape(en: bool) -> String {
    if en {
        return String::from(
            "target must be an object {engine?, model?, effort?, account?, speed?}.",
        );
    }
    return String::from("target 은 {engine?, model?, effort?, account?, speed?} 객체여야 합니다.");
}
fn msg_target_unknown_key(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("target has an unknown field: ");
        s.push_str(a);
        return s;
    }
    let mut s: String = String::from("target 에 모르는 칸이 있습니다: ");
    s.push_str(a);
    return s;
}
fn msg_target_value_text(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("target.");
        s.push_str(a);
        s.push_str(" must be text of 200 characters or fewer.");
        return s;
    }
    let mut s: String = String::from("target.");
    s.push_str(a);
    s.push_str(" 는 200자 안의 글이어야 합니다.");
    return s;
}
fn msg_target_unknown_engine(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("target.engine is not a known engine: ");
        s.push_str(a);
        return s;
    }
    let mut s: String = String::from("target.engine 을 모르는 엔진입니다: ");
    s.push_str(a);
    return s;
}
fn msg_target_engine_off(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from(
            "The engine in target.engine is turned off, so work can't be handed to it: ",
        );
        s.push_str(a);
        s.push_str(". Pick another engine or leave target.engine out.");
        return s;
    }
    let mut s: String = String::from("target.engine 의 엔진이 꺼져 있어 맡길 수 없습니다: ");
    s.push_str(a);
    s.push_str(". 다른 엔진을 고르거나 target.engine 을 빼 주세요.");
    return s;
}
fn msg_target_empty(en: bool) -> String {
    if en {
        return String::from("target is empty. Give at least one of engine, model, effort, account and speed, or leave target out.");
    }
    return String::from("target 이 비어 있습니다. 엔진·모델·강도·계정·속도 중 하나 이상을 적거나 target 을 빼 주세요.");
}
fn msg_folder_unreadable(en: bool) -> String {
    if en {
        return String::from("Cannot read folder.");
    }
    return String::from("folder 를 확인할 수 없습니다.");
}
fn msg_folder_mismatch(en: bool) -> String {
    if en {
        return String::from("folder and directory differ. Give folder only.");
    }
    return String::from("folder 와 directory 가 다릅니다. folder 만 적어 주세요.");
}
fn msg_policy_no_targets(en: bool) -> String {
    if en {
        return String::from("The policy has no targets. Do it in the main conversation.");
    }
    return String::from("정책의 대상이 비어 있습니다. 메인이 직접 하세요.");
}
fn msg_policy_none_usable(en: bool, a: &str) -> String {
    if en {
        let mut s: String =
            String::from("No target in the policy is usable now. Do it in the main conversation. ");
        s.push_str(a);
        return s;
    }
    let mut s: String = String::from("정책의 대상을 지금 쓸 수 없습니다. 메인이 직접 하세요. ");
    s.push_str(a);
    return s;
}
fn msg_policy_rank(en: bool, a: &str, b: &str) -> String {
    if en {
        let mut s: String = String::from("Rank ");
        s.push_str(a);
        s.push_str(": ");
        s.push_str(b);
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str("순위: ");
    s.push_str(b);
    return s;
}
fn msg_policy_already_tried(en: bool) -> String {
    if en {
        return String::from("Already tried.");
    }
    return String::from("이미 써 봤습니다.");
}
fn msg_account_missing(en: bool) -> String {
    if en {
        return String::from("The requested account does not exist. Check the account ID.");
    }
    return String::from("요청한 계정이 없습니다. 계정 번호를 확인하세요.");
}
fn msg_account_engine_mismatch(en: bool, a: &str, b: &str, c: &str) -> String {
    if en {
        let mut s: String = String::from("Account ");
        s.push_str(a);
        s.push_str(" is a ");
        s.push_str(b);
        s.push_str(" account, so it does not match the ");
        s.push_str(c);
        s.push_str(" target.");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" 계정은 ");
    s.push_str(b);
    s.push_str(" 계정이라 ");
    s.push_str(c);
    s.push_str(" 대상과 맞지 않습니다.");
    return s;
}
fn msg_target_unusable(en: bool, a: &str, b: &str, c: &str) -> String {
    if en {
        let mut s: String = String::from("The requested target (");
        s.push_str(a);
        s.push_str(" ");
        s.push_str(b);
        s.push_str(") cannot be used. ");
        s.push_str(c);
        return s;
    }
    let mut s: String = String::from("요청한 대상(");
    s.push_str(a);
    s.push_str(" ");
    s.push_str(b);
    s.push_str(")을 쓸 수 없습니다. ");
    s.push_str(c);
    return s;
}
fn msg_effort_unsupported(en: bool, a: &str, b: &str, c: &str) -> String {
    if en {
        let mut s: String = String::from("The ");
        s.push_str(a);
        s.push_str(" ");
        s.push_str(b);
        s.push_str(" model does not support effort ");
        s.push_str(c);
        s.push_str(".");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" ");
    s.push_str(b);
    s.push_str(" 모델은 강도 ");
    s.push_str(c);
    s.push_str(" 를 지원하지 않습니다.");
    return s;
}
fn msg_effort_unknown(en: bool, a: &str, b: &str, c: &str) -> String {
    if en {
        let mut s: String = String::from("The effort list of the ");
        s.push_str(a);
        s.push_str(" ");
        s.push_str(b);
        s.push_str(" model is unknown, so effort ");
        s.push_str(c);
        s.push_str(" could not be checked.");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" ");
    s.push_str(b);
    s.push_str(" 모델의 강도 목록을 알 수 없어 강도 ");
    s.push_str(c);
    s.push_str(" 를 확인하지 못했습니다.");
    return s;
}
fn msg_speed_unsupported(en: bool, a: &str, b: &str, c: &str) -> String {
    if en {
        let mut s: String = String::from("The ");
        s.push_str(a);
        s.push_str(" ");
        s.push_str(b);
        s.push_str(" model does not support speed ");
        s.push_str(c);
        s.push_str(". Use an id from that model's speeds in ai_targets, or 'default' for the standard speed.");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" ");
    s.push_str(b);
    s.push_str(" 모델은 속도 ");
    s.push_str(c);
    s.push_str(" 를 지원하지 않습니다. ai_targets 의 그 모델 speeds 에 있는 id 를 쓰거나 'default' 로 표준 속도를 고르세요.");
    return s;
}
fn msg_default_account(en: bool) -> String {
    if en {
        return String::from("default account");
    }
    return String::from("기본 계정");
}
fn msg_role_off(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("role-off: the '");
        s.push_str(a);
        s.push_str(
            "' role is turned off in this conversation's delegation policy. Do it yourself.",
        );
        return s;
    }
    let mut s: String = String::from("role-off: 이 대화의 위임 정책에서 '");
    s.push_str(a);
    s.push_str("' 역할은 꺼져 있습니다. 직접 하세요.");
    return s;
}
fn msg_role_main(en: bool, a: &str) -> String {
    if en {
        let mut s: String =
            String::from("role-main: in this conversation's delegation policy, main does the '");
        s.push_str(a);
        s.push_str("' role itself. Do it yourself.");
        return s;
    }
    let mut s: String = String::from("role-main: 이 대화의 위임 정책에서 '");
    s.push_str(a);
    s.push_str("' 역할은 메인이 직접 합니다. 직접 하세요.");
    return s;
}
fn msg_no_target(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("no-target: no target to delegate to could be chosen. ");
        s.push_str(a);
        return s;
    }
    let mut s: String = String::from("no-target: 맡길 대상을 정할 수 없습니다. ");
    s.push_str(a);
    return s;
}
fn msg_target_not_allowed(en: bool, a: &str, b: &str) -> String {
    if en {
        let mut s: String = String::from(
            "This target is not among the allowed targets of this conversation. Requested target: ",
        );
        s.push_str(a);
        s.push_str(". Applied rule: ");
        s.push_str(b);
        s.push_str(".");
        return s;
    }
    let mut s: String = String::from("이 대화의 허용 대상에 없는 대상입니다. 요청한 대상: ");
    s.push_str(a);
    s.push_str(". 적용 규칙: ");
    s.push_str(b);
    s.push_str(".");
    return s;
}
fn msg_reason_no_worker(en: bool) -> String {
    if en {
        return String::from("This engine cannot do this delegated task.");
    }
    return String::from("이 엔진은 이 위임 작업을 하지 못합니다.");
}
fn msg_reason_account_missing(en: bool) -> String {
    if en {
        return String::from("That account does not exist.");
    }
    return String::from("그 계정이 없습니다.");
}
fn msg_reason_installing(en: bool) -> String {
    if en {
        return String::from("The engine is being installed or updated.");
    }
    return String::from("엔진을 설치하거나 업데이트하는 중입니다.");
}
fn msg_reason_missing(en: bool) -> String {
    if en {
        return String::from("The engine is not installed.");
    }
    return String::from("엔진이 설치되어 있지 않습니다.");
}
fn msg_reason_unsupported_version(en: bool) -> String {
    if en {
        return String::from("This engine version is not supported.");
    }
    return String::from("지원하지 않는 엔진 버전입니다.");
}
fn msg_reason_login_default(en: bool) -> String {
    if en {
        return String::from("The default account needs to log in.");
    }
    return String::from("기본 계정에 로그인이 필요합니다.");
}
fn msg_reason_usage_default(en: bool) -> String {
    if en {
        return String::from("The default account has hit its usage limit.");
    }
    return String::from("기본 계정이 사용 한도에 걸렸습니다.");
}
fn msg_reason_model_missing_default(en: bool) -> String {
    if en {
        return String::from("The model is not in the default account's model list.");
    }
    return String::from("기본 계정의 모델 목록에 없는 모델입니다.");
}
fn msg_reason_not_allowed(en: bool) -> String {
    if en {
        return String::from("This target is not allowed in this conversation.");
    }
    return String::from("이 대화의 허용 대상에 없는 대상입니다.");
}
fn msg_reason_account_blocked(en: bool, a: &str, b: &str) -> String {
    if en {
        let mut s: String = String::from("The ");
        s.push_str(a);
        s.push_str(" account cannot be used now. ");
        s.push_str(b);
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" 계정을 지금 쓸 수 없습니다. ");
    s.push_str(b);
    return s;
}
fn msg_reason_login_account(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("The ");
        s.push_str(a);
        s.push_str(" account needs to log in.");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" 계정에 로그인이 필요합니다.");
    return s;
}
fn msg_reason_usage_account(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("The ");
        s.push_str(a);
        s.push_str(" account has hit its usage limit.");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" 계정이 사용 한도에 걸렸습니다.");
    return s;
}
fn msg_reason_model_missing_account(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("The model is not in the ");
        s.push_str(a);
        s.push_str(" account's model list.");
        return s;
    }
    let mut s: String = String::from("");
    s.push_str(a);
    s.push_str(" 계정의 모델 목록에 없는 모델입니다.");
    return s;
}
fn msg_reason_speed_missing(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from("This account's model does not offer the '");
        s.push_str(a);
        s.push_str("' speed.");
        return s;
    }
    let mut s: String = String::from("이 계정의 모델이 '");
    s.push_str(a);
    s.push_str("' 속도를 알리지 않았습니다.");
    return s;
}
fn msg_layer_app(en: bool) -> String {
    if en {
        return String::from("app default");
    }
    return String::from("앱 기본");
}
fn msg_layer_global(en: bool) -> String {
    if en {
        return String::from("global");
    }
    return String::from("전역");
}
fn msg_layer_project(en: bool) -> String {
    if en {
        return String::from("project");
    }
    return String::from("프로젝트");
}
fn msg_layer_session(en: bool) -> String {
    if en {
        return String::from("conversation");
    }
    return String::from("대화");
}
fn msg_role_research(en: bool) -> String {
    if en {
        return String::from("research");
    }
    return String::from("조사");
}
fn msg_role_design(en: bool) -> String {
    if en {
        return String::from("design");
    }
    return String::from("설계");
}
fn msg_role_implement(en: bool) -> String {
    if en {
        return String::from("implementation");
    }
    return String::from("구현");
}
fn msg_role_verify(en: bool) -> String {
    if en {
        return String::from("code review (for a real execution check, set mode \"check\")");
    }
    return String::from("코드 검토(실제 실행 확인은 mode \"check\" 로 명시)");
}
fn msg_role_review(en: bool) -> String {
    if en {
        return String::from(
            "audit (finding defects and risks in a finished change or deliverable)",
        );
    }
    return String::from("감사(다 만든 변경·결과물의 결함과 위험 찾기)");
}
fn msg_role_chores(en: bool) -> String {
    if en {
        return String::from("chores such as summaries and titles");
    }
    return String::from("요약·제목 등 잡무");
}
fn msg_role_debate(en: bool) -> String {
    if en {
        return String::from("design debate (attacking a chosen design or plan from the opposing side to bring out alternatives and the grounds for a decision; finding defects in a finished deliverable is an audit)");
    }
    return String::from("설계 논쟁(정한 설계·안을 반대 입장에서 공격해 대안과 결정 근거를 내기. 다 만든 결과물의 결함 찾기는 감사)");
}
fn msg_role_docs(en: bool) -> String {
    if en {
        return String::from("documents");
    }
    return String::from("문서");
}
fn msg_role_translate(en: bool) -> String {
    if en {
        return String::from("translation");
    }
    return String::from("번역");
}
fn msg_reset(en: bool, a: &str) -> String {
    if en {
        let mut s: String = String::from(" The earliest usage limit reset is ");
        s.push_str(a);
        s.push_str(".");
        return s;
    }
    let mut s: String = String::from(" 가장 이른 한도 해제 시각은 ");
    s.push_str(a);
    s.push_str("입니다.");
    return s;
}
fn role_text(code: &str, en: bool) -> String {
    if code == "research" {
        return msg_role_research(en);
    }
    if code == "design" {
        return msg_role_design(en);
    }
    if code == "implement" {
        return msg_role_implement(en);
    }
    if code == "verify" {
        return msg_role_verify(en);
    }
    if code == "review" {
        return msg_role_review(en);
    }
    if code == "chores" {
        return msg_role_chores(en);
    }
    if code == "debate" {
        return msg_role_debate(en);
    }
    if code == "docs" {
        return msg_role_docs(en);
    }
    if code == "translate" {
        return msg_role_translate(en);
    }
    return String::new();
}
fn reason_text(code: &str, en: bool, a: &str, b: &str) -> String {
    if code == "noWorker" {
        return msg_reason_no_worker(en);
    }
    if code == "accountMissing" {
        return msg_reason_account_missing(en);
    }
    if code == "installing" {
        return msg_reason_installing(en);
    }
    if code == "missing" {
        return msg_reason_missing(en);
    }
    if code == "unsupportedVersion" {
        return msg_reason_unsupported_version(en);
    }
    if code == "loginDefault" {
        return msg_reason_login_default(en);
    }
    if code == "usageDefault" {
        return msg_reason_usage_default(en);
    }
    if code == "modelMissingDefault" {
        return msg_reason_model_missing_default(en);
    }
    if code == "notAllowed" {
        return msg_reason_not_allowed(en);
    }
    if code == "accountBlocked" {
        return msg_reason_account_blocked(en, a, b);
    }
    if code == "loginAccount" {
        return msg_reason_login_account(en, a);
    }
    if code == "usageAccount" {
        return msg_reason_usage_account(en, a);
    }
    if code == "modelMissingAccount" {
        return msg_reason_model_missing_account(en, a);
    }
    if code == "speedMissing" {
        return msg_reason_speed_missing(en, a);
    }
    return String::new();
}
fn layer_text(code: &str, en: bool) -> String {
    if code == "app" {
        return msg_layer_app(en);
    }
    if code == "global" {
        return msg_layer_global(en);
    }
    if code == "project" {
        return msg_layer_project(en);
    }
    if code == "session" {
        return msg_layer_session(en);
    }
    return String::new();
}
fn wire(k: &str) -> Wire {
    let mut w: Wire = empty_wire();
    w.key = String::from(k);
    return w;
}
fn copy_wire(v: &Wire) -> Wire {
    return Wire {
        key: v.key.clone(),
        name: v.name.clone(),
        blocked: v.blocked.clone(),
        blocked_en: v.blocked_en.clone(),
        speed: v.speed.clone(),
        engine: v.engine.clone(),
        field: v.field.clone(),
    };
}
// Scalar-safe prefix bounded in JavaScript code units.
fn clip(text: &str, limit: i64, fold: bool) -> String {
    let mut s: String = String::new();
    let mut units: i64 = 0;
    let mut line: bool = false;
    for c in text.chars() {
        if fold && (c == '\r' || c == '\n') {
            if line {
                continue;
            }
            if units >= limit || units >= 2000 {
                break;
            }
            line = true;
            s.push(' ');
            units = units + 1;
        } else {
            line = false;
            let n: i64 = c.len_utf16() as i64;
            if units + n > limit || units + n > 2000 {
                break;
            }
            s.push(c);
            units = units + n;
        }
    }
    return s;
}
fn js_trim(text: &str) -> String {
    let mut lo: usize = text.len();
    let mut hi: usize = 0;
    for (i, c) in text.char_indices() {
        if (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}' {
            continue;
        }
        if lo > i {
            lo = i;
        }
        hi = i + c.len_utf8();
    }
    if lo < hi {
        return String::from(&text[lo..hi]);
    }
    return String::new();
}
pub fn parse_folder(folder: &Field, directory: &Field, en: bool) -> Folder {
    if folder.kind == "invalid" || directory.kind == "invalid" {
        return Folder {
            folder: String::new(),
            error: msg_folder_unreadable(en),
        };
    }
    let a: String = js_trim(&folder.value);
    let b: String = js_trim(&directory.value);
    if !a.is_empty() && !b.is_empty() && a != b {
        return Folder {
            folder: String::new(),
            error: msg_folder_mismatch(en),
        };
    }
    if a.is_empty() {
        return Folder {
            folder: b,
            error: String::new(),
        };
    }
    return Folder {
        folder: a,
        error: String::new(),
    };
}
fn parse_error(error: String, k: &str, arg: &str) -> Parsed {
    let mut w: Wire = wire(k);
    if k == "wireWork.request.target.unknownEngine" || k == "wireEngine.switch.engineOff" {
        w.engine = String::from(arg);
    } else {
        w.field = String::from(arg);
    }
    return Parsed {
        target: empty_target(),
        error: error,
        wire: w,
        code: String::new(),
    };
}
fn validate_engine(engines: &Vec<Engine>, id: &str, en: bool) -> Parsed {
    for e in engines {
        if e.id == id {
            if e.enabled {
                return empty_parsed();
            }
            let mut p: Parsed = parse_error(
                msg_target_engine_off(en, id),
                "wireEngine.switch.engineOff",
                &e.label,
            );
            p.code = String::from("engine-off");
            return p;
        }
    }
    let short: String = clip(id, 40, false);
    return parse_error(
        msg_target_unknown_engine(en, &short),
        "wireWork.request.target.unknownEngine",
        &short,
    );
}
pub fn parse_target(kind: &str, fields: &Vec<Field>, engines: &Vec<Engine>, en: bool) -> Parsed {
    if kind == "missing" {
        return empty_parsed();
    }
    if kind != "object" {
        return parse_error(msg_target_shape(en), "wireWork.request.target.shape", "");
    }
    let mut t: Target = empty_target();
    let mut any: bool = false;
    for f in fields {
        let k: &str = &f.key;
        if k != "engine" && k != "model" && k != "effort" && k != "account" && k != "speed" {
            let short: String = clip(k, 40, false);
            return parse_error(
                msg_target_unknown_key(en, &short),
                "wireWork.request.target.unknownKey",
                &short,
            );
        }
        if f.kind == "missing" {
            continue;
        }
        if f.kind != "text" || f.value.encode_utf16().count() > 200 {
            return parse_error(
                msg_target_value_text(en, k),
                "wireWork.request.target.valueText",
                k,
            );
        }
        let v: String = js_trim(&f.value);
        if v.is_empty() {
            continue;
        }
        any = true;
        if k == "engine" {
            let check: Parsed = validate_engine(engines, &v, en);
            if !check.error.is_empty() {
                return check;
            }
            t.engine = v;
        } else if k == "model" {
            t.model = v;
        } else if k == "effort" {
            t.effort = v;
        } else if k == "speed" {
            t.speed = v;
        } else {
            t.account = v;
        }
    }
    if !any {
        return parse_error(msg_target_empty(en), "wireWork.request.target.empty", "");
    }
    return Parsed {
        target: t,
        error: String::new(),
        wire: empty_wire(),
        code: String::new(),
    };
}
fn nfc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    if s.is_ascii() {
        s.to_owned()
    } else {
        s.nfc().collect::<String>()
    }
}
// Darwin absolute paths use NFC before lexical resolution.
fn path_key(path: &str) -> String {
    if !path.starts_with("/") {
        return String::new();
    }
    let key = nfc(path);
    let mut result: String = String::new();
    for part in key.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if let Some(i) = result.rfind('/') {
                result.truncate(i);
            }
        } else {
            result.push('/');
            result.push_str(part);
        }
    }
    if result.is_empty() {
        return String::from("/");
    }
    return result;
}
pub fn policy_project(s: &Session, projects: &Vec<Project>) -> i64 {
    if !s.project.is_empty() {
        for i in 0..projects.len() {
            let p: &Project = &projects[i];
            if p.id == s.project {
                return i as i64;
            }
        }
        return -1;
    }
    let path: String = path_key(&s.path);
    let mut depth: usize = 0;
    let mut best: i64 = -1;
    for i in 0..projects.len() {
        let p: &Project = &projects[i];
        let root: String = path_key(&p.path);
        if root.len() <= depth || !path.starts_with(&root) {
            continue;
        }
        if path == root
            || root == "/"
            || (root.len() < path.len() && path.as_bytes()[root.len()] == 47)
        {
            best = i as i64;
            depth = root.len();
        }
    }
    return best;
}
pub fn start_fallback_order(s: &Session, projects: &Vec<Project>) -> bool {
    if s.order.is_empty() {
        return false;
    }
    if s.fallback >= 0 {
        return s.fallback == 1;
    }
    let i: i64 = policy_project(s, projects);
    if i >= 0 && i < projects.len() as i64 {
        let p: &Project = &projects[((i) as usize)];
        if p.fallback >= 0 {
            return p.fallback == 1;
        }
    }
    return s.recovery;
}
fn version(id: &str, start: usize) -> bool {
    let mut digit: bool = false;
    for i in 0..id.len() {
        if i < start {
            continue;
        }
        let b: u8 = id.as_bytes()[i];
        if b >= 48 && b <= 57 {
            digit = true;
        } else if b == 45 && digit {
            digit = false;
        } else {
            return false;
        }
    }
    return digit;
}
fn family_matches(id: &str, name: &str) -> bool {
    if name == "opus" {
        return id.starts_with("claude-opus-") && version(id, 12);
    }
    if name == "sonnet" {
        return id.starts_with("claude-sonnet-") && version(id, 14);
    }
    return name == "haiku" && id.starts_with("claude-haiku-") && version(id, 13);
}
pub fn listed_model(models: &Vec<Model>, id: &str) -> i64 {
    let mut resolved: i64 = -1;
    let mut family: i64 = -1;
    for i in 0..models.len() {
        let m: &Model = &models[i];
        if m.id == id {
            return i as i64;
        }
        if resolved < 0 && !m.resolved.is_empty() && m.resolved == id {
            resolved = i as i64;
        }
        if family < 0 && family_matches(id, &m.id) {
            family = i as i64;
        }
    }
    if resolved >= 0 {
        return resolved;
    }
    return family;
}
pub fn engine_listed_model(engine: &str, models: &Vec<Model>, id: &str) -> i64 {
    let idx: i64 = listed_model(models, id);
    if idx < 0
        && engine == "claude"
        && id.len() >= 4
        && (id.ends_with("[1m]") || id.ends_with("[1M]"))
    {
        return listed_model(models, &id[0..id.len() - 4]);
    }
    return idx;
}
fn supports(models: &Vec<Model>, idx: i64, value: &str, speed: bool) -> bool {
    if idx >= 0 && idx < models.len() as i64 {
        let m: &Model = &models[((idx) as usize)];
        if speed {
            return has(&m.speeds, value);
        }
        return has(&m.efforts, value);
    }
    return false;
}
fn scope_matches(scope: &str, id: &str, label: &str) -> bool {
    if scope.is_empty() {
        return true;
    }
    if id.is_empty() {
        return false;
    }
    let wanted: String = scope.to_lowercase();
    let name: String = id.to_lowercase();
    let lower: String = label.to_lowercase();
    if lower.starts_with(&wanted) {
        return true;
    }
    if name.ends_with("]") {
        let mut start: usize = name.len();
        for (i, c) in name.char_indices() {
            if c == '[' && start == name.len() {
                start = i;
            }
            if c == ']' && i + 1 < name.len() {
                start = name.len();
            }
        }
        return &name[0..start] == wanted;
    }
    return name == wanted;
}
fn applies(w: &Window, info: &Info, idx: i64, id: &str, label: &str) -> bool {
    if w.scope.is_empty() {
        return true;
    }
    if idx >= 0 && idx < info.models.len() as i64 {
        let m: &Model = &info.models[((idx) as usize)];
        if id == "default" && m.label_key == "wireEngine.model.defaultNamed" {
            return scope_matches(&w.scope, id, &m.named);
        }
        return scope_matches(&w.scope, id, &m.label);
    }
    if id == "default" {
        return scope_matches(&w.scope, id, "");
    }
    return scope_matches(&w.scope, id, label);
}
fn evidence(w: &Window) -> i64 {
    if w.checked <= 0 || w.checked > 253402300799999 || w.minutes <= 0 || w.minutes > 1000000000 {
        return 0;
    }
    return w.checked + w.minutes * 60000;
}
fn limited(info: &Info, now: i64) -> bool {
    let mut request: bool = false;
    let mut live: bool = false;
    for w in &info.windows {
        if w.id != "grok-free" {
            continue;
        }
        request = true;
        if evidence(w) > now {
            if w.used >= 100.0 {
                return true;
            }
            live = true;
        }
    }
    if info.state != "usage-limit" {
        return false;
    }
    if info.reset > 0 {
        return info.reset > now;
    }
    return !request || live;
}
fn blocks(engine: &str, info: &Info, now: i64, credit: bool) -> bool {
    if credit {
        return limited(info, now) && !info.credits && !info.unlimited;
    }
    return limited(info, now) || (engine == "codex" && info.state == "checking");
}
fn refuse(known: bool, code: &str, name: &str, speed: &str) -> Check {
    let mut r: Check = empty_check();
    r.known = known;
    r.reason = String::from(code);
    r.name = String::from(name);
    r.speed = String::from(speed);
    return r;
}
fn check_account(
    t: &Target,
    e: &Engine,
    a: &Account,
    mode: &str,
    check_limits: bool,
    ctx: &Context,
    missing: bool,
) -> Check {
    let info: &Info = &a.info;
    let known: bool = !info.models.is_empty();
    let named: bool = !a.id.is_empty();
    if !e.worker || !has(&e.modes, mode) {
        return refuse(known, "noWorker", "", "");
    }
    if missing || a.engine != e.id {
        return refuse(known, "accountMissing", "", "");
    }
    if !a.blocked.is_empty() {
        let mut r: Check = refuse(known, "accountBlocked", &a.name, "");
        if !named {
            let mut title: String = e.label.clone();
            title.push_str(" 엔진 로그인");
            r.name = title;
        }
        r.blocked = a.blocked.clone();
        r.whole = !named;
        r.wire = copy_wire(&a.wire);
        return r;
    }
    if e.installing {
        return refuse(known, "installing", "", "");
    }
    if check_limits && blocks(&e.id, info, ctx.now, a.credit && !ctx.no_credits) {
        if named {
            return refuse(known, "usageAccount", &a.name, "");
        }
        return refuse(known, "usageDefault", "", "");
    }
    if info.state == "login-required" {
        if named {
            return refuse(known, "loginAccount", &a.name, "");
        }
        return refuse(known, "loginDefault", "", "");
    }
    if info.state == "missing" {
        return refuse(known, "missing", "", "");
    }
    if info.state == "unsupported-version" {
        return refuse(known, "unsupportedVersion", "", "");
    }
    let idx: i64 = engine_listed_model(&e.id, &info.models, &t.model);
    if known && idx < 0 {
        if named {
            return refuse(known, "modelMissingAccount", &a.name, "");
        }
        return refuse(known, "modelMissingDefault", "", "");
    }
    if !t.speed.is_empty() && !supports(&info.models, idx, &t.speed, true) {
        if named {
            return refuse(known, "speedMissing", &a.name, &t.speed);
        }
        return refuse(known, "speedMissing", "", &t.speed);
    }
    let mut r: Check = empty_check();
    r.known = known;
    r.target = copy_target(t);
    r.target.account = account_key(&a.id);
    if !t.effort.is_empty() && !supports(&info.models, idx, &t.effort, false) {
        r.target.effort = String::new();
    }
    return r;
}
fn check_target(t: &Target, mode: &str, ctx: &Context, main: &Target, check_limits: bool) -> Check {
    let id: String = resolved_account(t, main, &ctx.representatives);
    for e in &ctx.engines {
        if e.id != t.engine {
            continue;
        }
        if id != "default" {
            for a in &ctx.accounts {
                if a.id == id {
                    return check_account(t, e, a, mode, check_limits, ctx, false);
                }
            }
        }
        return check_account(t, e, &e.login, mode, check_limits, ctx, id != "default");
    }
    return refuse(false, "noWorker", "", "");
}
pub fn target_readiness(t: &Target, mode: &str, ctx: &Context) -> Check {
    return check_target(t, mode, ctx, &ctx.main, true);
}
fn live_window(w: &Window, now: i64) -> bool {
    if w.reset != 0 {
        return w.reset > now;
    }
    return w.checked > 0 && w.checked <= 253402300799999 && w.checked + 1800000 >= now;
}
fn lacks_model(info: &Info, input: &PickInput, idx: i64) -> bool {
    if input.model.is_empty() || !info.has_models {
        return false;
    }
    if idx < 0 || idx >= info.models.len() as i64 {
        return true;
    }
    let m: &Model = &info.models[((idx) as usize)];
    if !input.effort.is_empty() && m.has_efforts && !has(&m.efforts, &input.effort) {
        return true;
    }
    return !input.speed.is_empty() && m.has_speeds && !has(&m.speeds, &input.speed);
}
// Account and applicable window blocks combine by latest reset. A single
// unknown reset prevents an optimistic estimate for the whole account.
fn rate(input: &PickInput, c: &Candidate, index: i64, preferred: bool, unusable: bool) -> Rating {
    let info: &Info = &c.info;
    let idx: i64 = engine_listed_model(&input.engine, &info.models, &input.model);
    let account: bool = limited(info, input.now);
    let mut block: Block = empty_block();
    let mut full: bool = false;
    let mut scoped: bool = !account;
    let mut applied: bool = false;
    let mut used: f64 = 0.0;
    let mut unknown_reset: bool = false;
    if account {
        if info.state == "usage-limit" && info.reset > input.now {
            block.reset = info.reset;
        }
        for w in &info.windows {
            if w.id == "grok-free"
                && w.used >= 100.0
                && evidence(w) > input.now
                && evidence(w) > block.reset
            {
                block.reset = evidence(w);
            }
        }
        unknown_reset = block.reset == 0;
    }
    for w in &info.windows {
        if w.id == "grok-free"
            || !live_window(w, input.now)
            || !applies(w, info, idx, &input.model, &input.label)
        {
            continue;
        }
        if !applied || used < w.used {
            used = w.used;
        }
        applied = true;
        if w.used < 100.0 {
            continue;
        }
        if !full {
            block.scope = w.scope.clone();
        }
        full = true;
        if w.scope.is_empty() {
            scoped = false;
        }
        if w.reset <= 0 {
            unknown_reset = true;
        } else if block.reset < w.reset {
            block.reset = w.reset;
        }
    }
    let blocked: bool = account || full;
    if blocked {
        if scoped {
            block.reason = String::from("model-limit");
        } else {
            block.reason = String::from("limit");
            block.scope = String::new();
        }
    }
    if unknown_reset {
        block.reset = 0;
    }
    let absent: bool = lacks_model(info, input, idx);
    let credit: bool = blocked && input.credits && c.credit && (info.credits || info.unlimited);
    let unknown: bool = !blocked && (info.state == "checking" || !applied);
    let room: f64 = if blocked || unknown {
        0.0
    } else {
        100.0 - used
    };
    return Rating {
        index: index,
        preferred: preferred,
        excluded: unusable || absent || (c.metered && !preferred),
        absent: absent,
        credit: credit,
        unknown: unknown,
        room: room,
        block: block,
    };
}
fn priority(r: &Rating) -> i64 {
    if r.credit {
        return 1;
    }
    if r.unknown {
        return 2;
    }
    return 0;
}
fn better(a: &Rating, b: &Rating, login: bool, prior_login: bool) -> bool {
    let rank: i64 = priority(a);
    if rank != priority(b) {
        return rank < priority(b);
    }
    if rank == 1 {
        return false;
    }
    if a.room != b.room {
        return a.room > b.room;
    }
    return login && !prior_login;
}
fn picked(id: &str) -> Pick {
    let mut p: Pick = empty_pick();
    p.found = true;
    p.account = String::from(id);
    return p;
}
// One stable scan gives the same winner as sorting buckets by room, then login.
// The index identifies a candidate across the rating and readiness tables.
fn select_start(
    input: &PickInput,
    candidates: &Vec<Candidate>,
    ratings: &Vec<Rating>,
    available: bool,
) -> Pick {
    if !available && !input.single && candidates.len() <= 1 {
        for c in candidates {
            return picked(&c.account);
        }
        return picked("");
    }
    let mut mine: i64 = -1;
    let mut winner: i64 = -1;
    let mut login: bool = false;
    let mut blocked: bool = false;
    let mut reset: i64 = 0;
    for i in 0..ratings.len() {
        let r: &Rating = &ratings[i];
        if r.index < 0 || r.index >= candidates.len() as i64 {
            continue;
        }
        let c: &Candidate = &candidates[((r.index) as usize)];
        if !r.excluded && !r.block.reason.is_empty() {
            if !blocked || r.block.reset < reset {
                reset = r.block.reset;
            }
            blocked = true;
        }
        if mine < 0 && r.preferred && (!available || !c.unusable) {
            if c.unusable || (!r.absent && r.block.reason.is_empty()) {
                return picked(&c.account);
            }
            mine = i as i64;
            continue;
        }
        if r.excluded || (!r.block.reason.is_empty() && !r.credit) {
            continue;
        }
        if winner >= 0 && winner < ratings.len() as i64 {
            let old: &Rating = &ratings[((winner) as usize)];
            if !better(r, old, c.account.is_empty(), login) {
                continue;
            }
        }
        winner = i as i64;
        login = c.account.is_empty();
    }
    let mut out: Pick = empty_pick();
    if winner >= 0 && winner < ratings.len() as i64 {
        let w: &Rating = &ratings[((winner) as usize)];
        if w.index >= 0 && w.index < candidates.len() as i64 {
            let c: &Candidate = &candidates[((w.index) as usize)];
            out = picked(&c.account);
            out.credit = w.credit;
            if mine >= 0 && mine < ratings.len() as i64 {
                let m: &Rating = &ratings[((mine) as usize)];
                if m.index >= 0 && m.index < candidates.len() as i64 {
                    let prev: &Candidate = &candidates[((m.index) as usize)];
                    if m.credit && !m.absent && priority(w) != 0 {
                        return picked(&prev.account);
                    }
                    out.switched = true;
                    out.previous = prev.account.clone();
                    if m.absent {
                        out.reason = String::from("no-model");
                    } else {
                        out.reason = m.block.reason.clone();
                        out.scope = m.block.scope.clone();
                    }
                }
            }
            return out;
        }
    }
    let fallback: i64 = if mine >= 0 { mine } else { 0 };
    if fallback >= 0 && fallback < ratings.len() as i64 {
        let f: &Rating = &ratings[((fallback) as usize)];
        if f.index >= 0 && f.index < candidates.len() as i64 {
            let c: &Candidate = &candidates[((f.index) as usize)];
            if mine >= 0 && f.credit && !f.absent {
                return picked(&c.account);
            }
            if available && !blocked {
                return empty_pick();
            }
            out = picked(&c.account);
            out.blocked = blocked;
            out.reset = reset;
            if blocked {
                out.reason = f.block.reason.clone();
                out.scope = f.block.scope.clone();
            }
        }
    }
    return out;
}
pub fn pick_start_account(input: &PickInput, candidates: &Vec<Candidate>, available: bool) -> Pick {
    let mut ratings: Vec<Rating> = Vec::new();
    for i in 0..candidates.len() {
        let c: &Candidate = &candidates[i];
        ratings.push(rate(input, c, i as i64, c.preferred, c.unusable));
    }
    return select_start(input, candidates, &ratings, available);
}
fn usage(code: &str) -> bool {
    return code == "usageDefault" || code == "usageAccount";
}
fn eligible(r: &Check, effort: &str, p: &Policy) -> bool {
    return r.reason.is_empty()
        && (effort.is_empty() || r.target.effort == effort)
        && target_allowed(p, &r.target);
}
fn account_name(ctx: &Context, id: &str) -> String {
    for a in &ctx.accounts {
        if a.id == id {
            return a.name.clone();
        }
    }
    return String::new();
}
fn choice_name(ctx: &Context, e: &Engine, id: &str) -> String {
    if !id.is_empty() && id != "default" {
        return account_name(ctx, id);
    }
    for c in &e.candidates {
        if c.account.is_empty() {
            return c.name.clone();
        }
    }
    return String::new();
}
fn choice_id(id: &str) -> String {
    if id == "default" {
        return String::new();
    }
    return String::from(id);
}
fn options_missing(request: &Target, r: &Check, info: &Info, idx: i64) -> bool {
    return r.reason == "speedMissing"
        || (!request.effort.is_empty()
            && r.reason.is_empty()
            && r.target.effort != request.effort)
        || (!request.speed.is_empty() && !supports(&info.models, idx, &request.speed, true));
}
fn full_window(info: &Info, idx: i64, id: &str) -> bool {
    for w in &info.windows {
        if w.used >= 100.0 && applies(w, info, idx, id, "") {
            return true;
        }
    }
    return false;
}
fn pick_input(t: &Target, ctx: &Context, single: bool) -> PickInput {
    return PickInput {
        engine: t.engine.clone(),
        model: t.model.clone(),
        label: String::new(),
        effort: String::new(),
        speed: String::new(),
        credits: !ctx.no_credits,
        single: single,
        now: ctx.now,
    };
}
fn fixed_target(t: &Target, request: &Target, id: &str, same: bool) -> Target {
    let mut fixed: Target = Target {
        engine: t.engine.clone(),
        model: t.model.clone(),
        effort: String::new(),
        account: account_key(id),
        speed: request.speed.clone(),
    };
    if same {
        fixed.effort = t.effort.clone();
    } else {
        fixed.effort = request.effort.clone();
    }
    return fixed;
}
fn classify(
    t: &Target,
    request: &Target,
    mode: &str,
    ctx: &Context,
    p: &Policy,
    c: &Candidate,
    ready: &Check,
    single: bool,
) -> Eligibility {
    let unusable: bool = c.unusable || !eligible(ready, &request.effort, p);
    let refusal: bool = !c.unusable && usage(&ready.reason);
    let live: bool = refusal && limited(&c.info, ctx.now);
    let mut allowed: bool = false;
    if refusal && (live || single) {
        let free: Check = check_target(t, mode, ctx, &ctx.main, false);
        allowed = eligible(&free, &request.effort, p);
    }
    return Eligibility {
        unusable: unusable,
        limit_only: live && allowed,
        eligible: allowed,
    };
}
fn retry_limits(
    input: &PickInput,
    e: &Engine,
    flags: &Vec<Eligibility>,
    id: &str,
    proof: bool,
) -> Pick {
    let mut ratings: Vec<Rating> = Vec::new();
    for i in 0..flags.len() {
        if i >= e.candidates.len() {
            break;
        }
        let f: Eligibility = flags[i];
        let c: &Candidate = &e.candidates[i];
        if proof && f.unusable && !f.eligible {
            continue;
        }
        let preferred: bool = c.account == id && (proof || !f.unusable);
        ratings.push(rate(
            input,
            c,
            i as i64,
            preferred,
            !proof && f.unusable && !f.limit_only,
        ));
    }
    return select_start(input, &e.candidates, &ratings, proof);
}
fn auto_failure(
    input: &PickInput,
    e: &Engine,
    flags: &Vec<Eligibility>,
    id: &str,
    ctx: &Context,
    p: &Policy,
    pick: &Pick,
    options: bool,
    absent: bool,
    excluded: bool,
    r: &mut Check,
) -> () {
    let mut retry: bool = false;
    let mut matched: i64 = -1;
    for i in 0..flags.len() {
        if i >= e.candidates.len() {
            break;
        }
        let f: Eligibility = flags[i];
        let c: &Candidate = &e.candidates[i];
        if f.limit_only {
            retry = true;
        }
        if options
            && r.reason.is_empty()
            && matched < 0
            && !c.metered
            && (f.limit_only || (pick.blocked && !f.unusable))
        {
            matched = i as i64;
        }
    }
    let mut reset: i64 = pick.reset;
    if retry {
        let limit: Pick = retry_limits(input, e, flags, id, false);
        reset = limit.reset;
    }
    let mut all: bool = false;
    if input.single && !options && !absent {
        let proof: Pick = retry_limits(input, e, flags, id, true);
        all = proof.blocked;
    }
    r.reset = reset;
    r.limited = all;
    if matched < 0
        && (!r.reason.is_empty() || options || (excluded && !target_allowed(p, &r.target)))
    {
        return;
    }
    let mut denied: String = String::from(id);
    if matched >= 0 && matched < e.candidates.len() as i64 {
        let c: &Candidate = &e.candidates[((matched) as usize)];
        denied = c.account.clone();
    }
    r.target = empty_target();
    if denied.is_empty() {
        r.reason = String::from("usageDefault");
    } else {
        r.reason = String::from("usageAccount");
        r.name = account_name(ctx, &denied);
        if r.name.is_empty() {
            r.name = denied;
        }
    }
}
// Auto carries the main effort as a preference. Explicit picks require only requested options.
fn auto_for_info(
    inherit: bool,
    t: &Target,
    request: &Target,
    mode: &str,
    ctx: &Context,
    p: &Policy,
    e: &Engine,
    info: &Info,
    id: &str,
    single: bool,
    r: &mut Check,
) -> () {
    let absent: bool = r.reason == "modelMissingDefault" || r.reason == "modelMissingAccount";
    let hit: bool = usage(&r.reason);
    let idx: i64 = engine_listed_model(&e.id, &info.models, &t.model);
    let options: bool = options_missing(request, r, info, idx);
    if hit && !options && !blocks(&e.id, info, ctx.now, false) {
        return;
    }
    if !absent && !options && !hit && !full_window(info, idx, &t.model) {
        return;
    }
    if e.candidates.len() < 2 && !single {
        if hit && limited(info, ctx.now) {
            r.reset = info.reset;
        }
        return;
    }
    let mut input: PickInput = pick_input(t, ctx, single);
    if idx >= 0 && idx < info.models.len() as i64 {
        let model: &Model = &info.models[((idx) as usize)];
        input.label = model.label.clone();
    }
    let mut ratings: Vec<Rating> = Vec::new();
    let mut flags: Vec<Eligibility> = Vec::new();
    let mut excluded: bool = false;
    let mut prior: Block = empty_block();
    for i in 0..e.candidates.len() {
        let c: &Candidate = &e.candidates[i];
        let same: bool = c.account == id;
        let fixed: Target = fixed_target(t, request, &c.account, inherit || same);
        let ready: Check = target_readiness(&fixed, mode, ctx);
        let f: Eligibility = classify(&fixed, request, mode, ctx, p, c, &ready, single);
        let rating: Rating = rate(&input, c, i as i64, same && !f.unusable, f.unusable);
        if same && f.unusable {
            excluded = true;
            if !absent && !options && !hit {
                if rating.block.reason.is_empty() || rating.absent {
                    return;
                }
                prior.reason = rating.block.reason.clone();
                prior.scope = rating.block.scope.clone();
            }
        }
        flags.push(f);
        ratings.push(rating);
    }
    let pick: Pick = select_start(&input, &e.candidates, &ratings, false);
    if !pick.blocked && !excluded && pick.account == id {
        return;
    }
    if !pick.blocked {
        for i in 0..e.candidates.len() {
            if i >= flags.len() {
                break;
            }
            let c: &Candidate = &e.candidates[i];
            let f: Eligibility = flags[i];
            if c.account != pick.account || f.unusable || c.metered {
                continue;
            }
            let fixed: Target = fixed_target(t, request, &c.account, inherit || c.account == id);
            let ready: Check = target_readiness(&fixed, mode, ctx);
            r.target = ready.target;
            r.known = ready.known;
            r.reason = String::new();
            r.name = String::new();
            r.speed = String::new();
            r.choice.engine = e.id.clone();
            r.choice.from_id = String::from(id);
            r.choice.from_name = choice_name(ctx, e, id);
            r.choice.to_id = c.account.clone();
            r.choice.to_name = choice_name(ctx, e, &c.account);
            r.choice.credit = pick.credit;
            if pick.switched {
                r.choice.reason = pick.reason.clone();
                r.choice.scope = pick.scope.clone();
            } else if !prior.reason.is_empty() {
                r.choice.reason = prior.reason;
                r.choice.scope = prior.scope;
            } else if absent || options {
                r.choice.reason = String::from("no-model");
            } else {
                r.choice.reason = String::from("limit");
            }
            return;
        }
    }
    auto_failure(
        &input, e, &flags, id, ctx, p, &pick, options, absent, excluded, r,
    );
}
fn auto_account(
    inherit: bool,
    t: &Target,
    request: &Target,
    mode: &str,
    ctx: &Context,
    p: &Policy,
    main: &Target,
    single: bool,
    r: &mut Check,
) -> () {
    if !ctx.candidates || !t.account.is_empty() {
        return;
    }
    for a in &ctx.representatives {
        if a.engine == t.engine && !a.account.is_empty() {
            return;
        }
    }
    if !r.reason.is_empty()
        && r.reason != "modelMissingDefault"
        && r.reason != "modelMissingAccount"
        && r.reason != "speedMissing"
        && !usage(&r.reason)
    {
        return;
    }
    let preferred: String = resolved_account(t, main, &ctx.representatives);
    let id: String = choice_id(&preferred);
    for e in &ctx.engines {
        if e.id != t.engine {
            continue;
        }
        for a in &ctx.accounts {
            if a.id == id {
                auto_for_info(
                    inherit, t, request, mode, ctx, p, e, &a.info, &id, single, r,
                );
                return;
            }
        }
        auto_for_info(
            inherit,
            t,
            request,
            mode,
            ctx,
            p,
            e,
            &e.login.info,
            &id,
            single,
            r,
        );
        return;
    }
}
fn blocked_en(w: &Wire, fallback: &str) -> String {
    if w.key == "wireEngine.provider.keyWait" {
        return String::from("The key hasn't been received yet.");
    }
    if w.key == "wireEngine.provider.needsKey" {
        return String::from("Enter a key.");
    }
    if w.key == "wireEngine.provider.serverEdition" {
        return String::from("The server edition does not use connected accounts.");
    }
    if w.key == "wireEngine.provider.invalidBlocked" {
        return String::from(
            "Lair couldn't read this account's connection settings, so it isn't used.",
        );
    }
    if w.key == "wireEngine.account.authDeleting" {
        return String::from("The account is being deleted.");
    }
    if w.key == "wireEngine.account.authExitUnnamed" {
        return String::from("Sign-in or sign-out for this account hasn't finished yet.");
    }
    if w.key == "wireEngine.account.authLogoutUnnamed" {
        return String::from("Sign-out for this account hasn't finished yet.");
    }
    if w.key == "wireEngine.account.authBlockedUnnamed" {
        return String::from("Work on this account is blocked.");
    }
    if w.key == "wireEngine.account.authBlocked" {
        let mut s: String = String::from("Work on the ");
        s.push_str(&w.name);
        s.push_str(" account is blocked.");
        return s;
    }
    if w.key == "wireEngine.account.authExit" || w.key == "wireEngine.account.authLogout" {
        let mut s: String = String::new();
        if w.key == "wireEngine.account.authExit" {
            s.push_str("Sign-in or sign-out for the ");
        } else {
            s.push_str("Sign-out for the ");
        }
        s.push_str(&w.name);
        s.push_str(" account hasn't finished yet.");
        return s;
    }
    return String::from(fallback);
}
pub fn reason_wire(r: &Check) -> Wire {
    if r.reason == "accountBlocked" && r.whole {
        return copy_wire(&r.wire);
    }
    let mut k: String = String::from("wireWork.policy.reason.");
    k.push_str(&r.reason);
    let mut w: Wire = wire(&k);
    if r.reason == "speedMissing" {
        w.speed = r.speed.clone();
    } else {
        w.name = r.name.clone();
    }
    if r.reason == "accountBlocked" {
        w.blocked = r.blocked.clone();
        w.blocked_en = blocked_en(&r.wire, &r.blocked);
    }
    return w;
}
pub fn reason_label(r: &Check, en: bool) -> String {
    if r.reason == "speedMissing" {
        return reason_text(&r.reason, en, &r.speed, "");
    }
    return reason_text(&r.reason, en, &r.name, &r.blocked);
}
fn readiness_reason(r: &Check, en: bool) -> String {
    let mut s: String = reason_label(r, en);
    if r.reset > 0 && r.reset <= 253402300799999 {
        let date: String = iso_from_ms(r.reset);
        let view: &str = &date;
        let mut local: String = String::from(&view[0..10]);
        local.push(' ');
        local.push_str(&view[11..16]);
        local.push_str(" UTC");
        let note: String = msg_reset(en, &local);
        s.push_str(&note);
    }
    return s;
}
fn skipped(skip: &Vec<i64>, i: i64) -> bool {
    for n in skip {
        if *n == i {
            return true;
        }
    }
    return false;
}
fn running(ctx: &Context, t: &Target) -> i64 {
    let mut count: i64 = 0;
    for a in &ctx.running {
        if a.engine == t.engine
            && (a.account == t.account || (a.account.is_empty() && t.account == "default"))
        {
            count = count + 1;
        }
    }
    return count;
}
fn pinned(id: &str) -> bool {
    for i in 0..id.len() {
        if id.as_bytes()[i] >= 48 && id.as_bytes()[i] <= 57 {
            return true;
        }
    }
    return false;
}
fn same_model(a: &Target, b: &Target) -> bool {
    return a.engine == b.engine
        && a.model == b.model
        && a.effort == b.effort
        && a.speed == b.speed;
}
fn check_slots(
    role: &Role,
    mode: &str,
    ctx: &Context,
    p: &Policy,
    single: bool,
    automatic: bool,
) -> Vec<Check> {
    let mut checks: Vec<Check> = Vec::new();
    for s in &role.slots {
        let mut r: Check = target_readiness(&s.target, mode, ctx);
        if automatic {
            auto_account(
                false, &s.target, &s.target, mode, ctx, p, &ctx.main, single, &mut r,
            );
        }
        if r.reason.is_empty() && !target_allowed(p, &r.target) {
            r = refuse(r.known, "notAllowed", "", "");
        }
        checks.push(r);
    }
    return checks;
}
fn taken(assigned: &Vec<String>, writes: &Vec<Selection>, id: &str) -> bool {
    if has(assigned, id) {
        return true;
    }
    for w in writes {
        if w.target.account == id {
            return true;
        }
    }
    return false;
}
fn best_index(
    checks: &Vec<Check>,
    ctx: &Context,
    skip: &Vec<i64>,
    assigned: &Vec<String>,
    writes: &Vec<Selection>,
) -> i64 {
    let mut best: i64 = -1;
    let mut used: bool = true;
    let mut load: i64 = -1;
    for i in 0..checks.len() {
        let r: &Check = &checks[i];
        if !r.reason.is_empty() || skipped(skip, i as i64) {
            continue;
        }
        let busy: bool = taken(assigned, writes, &r.target.account);
        if best >= 0 && best < checks.len() as i64 {
            let b: &Check = &checks[((best) as usize)];
            if !pinned(&r.target.model) || !same_model(&b.target, &r.target) || (busy && !used) {
                continue;
            }
            if busy == used {
                if b.target.account == r.target.account || load == 0 {
                    continue;
                }
                if load < 0 {
                    load = running(ctx, &b.target);
                }
                let now: i64 = running(ctx, &r.target);
                if now < load {
                    best = i as i64;
                    load = now;
                }
                continue;
            }
        }
        best = i as i64;
        used = busy;
        load = -1;
    }
    return best;
}
fn copy_choice(c: &Choice) -> Choice {
    return Choice {
        engine: c.engine.clone(),
        from_id: c.from_id.clone(),
        from_name: c.from_name.clone(),
        to_id: c.to_id.clone(),
        to_name: c.to_name.clone(),
        reason: c.reason.clone(),
        scope: c.scope.clone(),
        credit: c.credit,
        to_engine: c.to_engine.clone(),
        to_model: c.to_model.clone(),
    };
}
fn copy_selection(s: &Selection) -> Selection {
    return Selection {
        target: copy_target(&s.target),
        source: s.source.clone(),
        index: s.index,
        fallback: s.fallback.clone(),
        wire: copy_wire(&s.wire),
        choice: copy_choice(&s.choice),
    };
}
fn selection(role: &Role, checks: &Vec<Check>, skip: &Vec<i64>, best: i64) -> Selection {
    let mut s: Selection = empty_selection();
    if best < 0 || best >= checks.len() as i64 || best >= role.slots.len() as i64 {
        return s;
    }
    let r: &Check = &checks[((best) as usize)];
    let entry: &Slot = &role.slots[((best) as usize)];
    s.target = copy_target(&r.target);
    s.index = best;
    s.source = entry.source.clone();
    s.choice = copy_choice(&r.choice);
    for i in 0..checks.len() {
        if skipped(skip, i as i64) {
            continue;
        }
        let lead: &Check = &checks[i];
        if !lead.reason.is_empty() {
            let text: String = reason_label(lead, false);
            s.fallback = clip(&text, 1900, true);
            s.wire = reason_wire(lead);
        }
        break;
    }
    return s;
}
fn unavailable(checks: &Vec<Check>, skip: &Vec<i64>, en: bool) -> String {
    if checks.is_empty() {
        return msg_policy_no_targets(en);
    }
    let mut reasons: String = String::new();
    for i in 0..checks.len() {
        let r: &Check = &checks[i];
        let mut reason: String = String::new();
        if skipped(skip, i as i64) {
            reason = msg_policy_already_tried(en);
        } else {
            reason = readiness_reason(r, en);
        }
        if i > 0 {
            reasons.push(' ');
        }
        let rank: String = (i + 1).to_string();
        let line: String = msg_policy_rank(en, &rank, &reason);
        reasons.push_str(&line);
    }
    return msg_policy_none_usable(en, &reasons);
}
fn spread(
    first: &Selection,
    count: i64,
    role: &Role,
    checks: &Vec<Check>,
    ctx: &Context,
    skip: &Vec<i64>,
) -> Vec<Selection> {
    let mut writes: Vec<Selection> = Vec::new();
    let assigned: Vec<String> = Vec::new();
    writes.push(copy_selection(first));
    for i in 1..count {
        let idx: i64 = best_index(checks, ctx, skip, &assigned, &writes);
        if idx >= 0 && idx < checks.len() as i64 {
            let r: &Check = &checks[((idx) as usize)];
            if same_model(&first.target, &r.target) {
                writes.push(selection(role, checks, skip, idx));
                continue;
            }
        }
        writes.push(copy_selection(first));
    }
    return writes;
}
pub fn select_role_target(
    role: &Role,
    mode: &str,
    ctx: &Context,
    p: &Policy,
    en: bool,
    skip: &Vec<i64>,
    assigned: &Vec<String>,
) -> Decision {
    let checks: Vec<Check> = check_slots(role, mode, ctx, p, !ctx.order.is_empty(), true);
    let mut d: Decision = empty_decision();
    let best: i64 = best_index(&checks, ctx, skip, assigned, &d.writes);
    if best < 0 {
        d.error = unavailable(&checks, skip, en);
    } else {
        d.selected = selection(role, &checks, skip, best);
    }
    return d;
}
pub fn spread_role_targets(
    first: &Selection,
    count: i64,
    role: &Role,
    mode: &str,
    ctx: &Context,
    p: &Policy,
) -> Vec<Selection> {
    if count <= 1 {
        let mut out: Vec<Selection> = Vec::new();
        out.push(copy_selection(first));
        return out;
    }
    let checks: Vec<Check> = check_slots(role, mode, ctx, p, !ctx.order.is_empty(), true);
    let skip: Vec<i64> = Vec::new();
    return spread(first, count, role, &checks, ctx, &skip);
}
fn failure(message: String) -> Decision {
    let mut d: Decision = empty_decision();
    d.error = message;
    return d;
}
fn label(ctx: &Context, engine: &str) -> String {
    for e in &ctx.engines {
        if e.id == engine {
            return e.label.clone();
        }
    }
    return String::new();
}
pub fn allowed_targets_error(p: &Policy, t: &Target, ctx: &Context, en: bool) -> String {
    if target_allowed(p, t) {
        return String::new();
    }
    let mut name: String = account_name(ctx, &t.account);
    if name.is_empty() {
        name = msg_default_account(en);
    }
    let mut text: String = label(ctx, &t.engine);
    text.push(' ');
    text.push_str(&t.model);
    text.push_str(" · ");
    text.push_str(&name);
    let source: String = layer_text(&p.allowed_source, en);
    return msg_target_not_allowed(en, &text, &source);
}
fn single(q: &Request, ctx: &Context) -> bool {
    return !q.order.is_empty() || !ctx.order.is_empty();
}
fn fallback_pick(step: &Target, e: &Engine, mode: &str, ctx: &Context, p: &Policy) -> Pick {
    let input: PickInput = pick_input(step, ctx, true);
    let mut ratings: Vec<Rating> = Vec::new();
    let fixed: String = account_key(&step.account);
    for i in 0..e.candidates.len() {
        let c: &Candidate = &e.candidates[i];
        let id: String = account_key(&c.account);
        if c.unusable || (!step.account.is_empty() && id != fixed) {
            continue;
        }
        let mut t: Target = copy_target(step);
        t.account = id.clone();
        let ready: Check = target_readiness(&t, mode, ctx);
        if eligible(&ready, "", p) {
            ratings.push(rate(&input, c, i as i64, id == fixed, false));
        }
    }
    return select_start(&input, &e.candidates, &ratings, true);
}
fn start_engine(
    origin: &str,
    order: &Vec<Target>,
    tried: &Vec<Slot>,
    mode: &str,
    ctx: &Context,
    p: &Policy,
) -> Selection {
    if !ctx.candidates {
        return empty_selection();
    }
    let mut seen: Vec<String> = Vec::new();
    seen.push(String::from(origin));
    for s in tried {
        seen.push(s.target.engine.clone());
    }
    for step in order {
        if has(&seen, &step.engine) {
            continue;
        }
        seen.push(step.engine.clone());
        for e in &ctx.engines {
            if e.id != step.engine || !e.enabled {
                continue;
            }
            let pick: Pick = fallback_pick(step, e, mode, ctx, p);
            if !pick.found || pick.blocked {
                continue;
            }
            let mut s: Selection = empty_selection();
            s.target.engine = step.engine.clone();
            s.target.model = step.model.clone();
            s.target.account = account_key(&pick.account);
            s.choice.engine = String::from(origin);
            s.choice.reason = String::from("limit");
            s.choice.to_engine = step.engine.clone();
            s.choice.to_model = step.model.clone();
            s.choice.to_name = choice_name(ctx, e, &pick.account);
            s.choice.to_id = pick.account;
            return s;
        }
    }
    return empty_selection();
}
fn recover(origin: &str, q: &Request, role: &Role, ctx: &Context, p: &Policy) -> Selection {
    if !q.order.is_empty() {
        return start_engine(origin, &q.order, &role.slots, &q.mode, ctx, p);
    }
    return start_engine(origin, &ctx.order, &role.slots, &q.mode, ctx, p);
}
fn all_limited(checks: &Vec<Check>) -> bool {
    for r in checks {
        if !r.limited || !usage(&r.reason) {
            return false;
        }
    }
    return true;
}
fn from_list(q: &Request, p: &Policy, ctx: &Context, role: &Role) -> Decision {
    let checks: Vec<Check> = check_slots(role, &q.mode, ctx, p, single(q, ctx), true);
    let mut d: Decision = empty_decision();
    let assigned: Vec<String> = Vec::new();
    let best: i64 = best_index(&checks, ctx, &q.skip, &assigned, &d.writes);
    let write: bool = q.mode == "write" && q.attempts > 1;
    if best < 0 {
        if q.skip.is_empty() && single(q, ctx) && all_limited(&checks) && !role.slots.is_empty() {
            let first: &Slot = &role.slots[0];
            d.selected = recover(&first.target.engine, q, role, ctx, p);
        }
        if d.selected.target.engine.is_empty() {
            return failure(unavailable(&checks, &q.skip, q.en));
        }
        if write {
            let mut writes: Vec<Selection> = Vec::new();
            writes.push(copy_selection(&d.selected));
            d.writes = writes;
        }
    } else {
        d.selected = selection(role, &checks, &q.skip, best);
        if write {
            d.writes = spread(&d.selected, q.attempts, role, &checks, ctx, &q.skip);
        }
    }
    d.role = role.role.clone();
    if q.role.is_empty() {
        d.by = String::from("mode-role");
    } else {
        d.by = String::from("role");
    }
    return d;
}
fn inherits(models: &Vec<Model>, main: &Target) -> bool {
    for m in models {
        if m.id == main.model {
            return has(&m.speeds, &main.speed);
        }
    }
    return false;
}
fn inherit_speed(ctx: &Context, t: &Target, main: &Target) -> bool {
    if main.speed.is_empty() {
        return false;
    }
    for a in &ctx.accounts {
        if a.id == t.account {
            return inherits(&a.info.models, main);
        }
    }
    for e in &ctx.engines {
        if e.id == t.engine {
            return inherits(&e.login.info.models, main);
        }
    }
    return false;
}
fn from_main(q: &Request, p: &Policy, ctx: &Context, role: &Role) -> Decision {
    let mut t: Target = empty_target();
    t.engine = q.main.engine.clone();
    t.model = q.main.model.clone();
    t.effort = q.main.effort.clone();
    let mut r: Check = check_target(&t, &q.mode, ctx, &q.main, true);
    let options: Target = empty_target();
    auto_account(
        true,
        &t,
        &options,
        &q.mode,
        ctx,
        p,
        &q.main,
        single(q, ctx),
        &mut r,
    );
    let mut d: Decision = empty_decision();
    d.by = String::from("auto");
    if !r.reason.is_empty() {
        if r.limited {
            d.selected = recover(&t.engine, q, role, ctx, p);
            if !d.selected.target.engine.is_empty() {
                return d;
            }
        }
        let engine: String = label(ctx, &t.engine);
        let reason: String = readiness_reason(&r, q.en);
        let detail: String = msg_target_unusable(q.en, &engine, &t.model, &reason);
        return failure(msg_no_target(q.en, &detail));
    }
    if inherit_speed(ctx, &r.target, &q.main) {
        r.target.speed = q.main.speed.clone();
    }
    d.selected.target = r.target;
    d.selected.choice = r.choice;
    return d;
}
fn lower_engine(q: &Request, p: &Policy, ctx: &Context, role: &Role, valid: bool) -> String {
    if (valid || role.usage == "delegate") && !role.slots.is_empty() {
        let checks: Vec<Check> = check_slots(
            role,
            &q.mode,
            ctx,
            p,
            single(q, ctx),
            q.target.account.is_empty(),
        );
        let assigned: Vec<String> = Vec::new();
        let writes: Vec<Selection> = Vec::new();
        let best: i64 = best_index(&checks, ctx, &q.skip, &assigned, &writes);
        if best >= 0 && best < checks.len() as i64 {
            let r: &Check = &checks[((best) as usize)];
            return r.target.engine.clone();
        }
        let first: &Slot = &role.slots[0];
        return first.target.engine.clone();
    }
    return q.main.engine.clone();
}
fn explicit_options(q: &Request, e: &Engine, models: &Vec<Model>, r: &Check) -> Decision {
    let given: &Target = &q.target;
    let idx: i64 = engine_listed_model(&e.id, models, &r.target.model);
    if !given.effort.is_empty() && given.effort != r.target.effort {
        if idx >= 0 && idx < models.len() as i64 {
            let m: &Model = &models[((idx) as usize)];
            if !m.efforts.is_empty() {
                return failure(msg_effort_unsupported(
                    q.en,
                    &e.label,
                    &r.target.model,
                    &given.effort,
                ));
            }
        }
        return failure(msg_effort_unknown(
            q.en,
            &e.label,
            &r.target.model,
            &given.effort,
        ));
    }
    let mut d: Decision = empty_decision();
    if !given.speed.is_empty() && given.speed != "default" {
        if !supports(models, idx, &given.speed, true) {
            d.error = msg_speed_unsupported(q.en, &e.label, &r.target.model, &given.speed);
            d.wire.key = String::from("wireWork.deleg.direct.speedUnsupported");
            d.wire.speed = given.speed.clone();
            return d;
        }
        d.selected.target.speed = given.speed.clone();
    }
    return d;
}
fn selected_options(
    q: &Request,
    e: &Engine,
    ctx: &Context,
    models: &Vec<Model>,
    r: &Check,
) -> Decision {
    if !r.choice.engine.is_empty() {
        for a in &ctx.accounts {
            if a.id == r.target.account {
                return explicit_options(q, e, &a.info.models, r);
            }
        }
        return explicit_options(q, e, &e.login.info.models, r);
    }
    return explicit_options(q, e, models, r);
}
fn complete(
    q: &Request,
    p: &Policy,
    ctx: &Context,
    e: &Engine,
    models: &Vec<Model>,
    account: &str,
) -> Decision {
    let given: &Target = &q.target;
    let mut t: Target = empty_target();
    t.engine = e.id.clone();
    let mut filled: Vec<String> = Vec::new();
    if given.engine.is_empty() && (given.account.is_empty() || given.account == "default") {
        filled.push(String::from("engine"));
    }
    if given.account.is_empty() {
        filled.push(String::from("account"));
    }
    t.account = String::from(account);
    if given.model.is_empty() {
        if !models.is_empty() && engine_listed_model(&e.id, models, &e.base) < 0 {
            let first: &Model = &models[0];
            t.model = first.id.clone();
        } else {
            t.model = e.base.clone();
        }
        filled.push(String::from("model"));
    } else {
        t.model = given.model.clone();
    }
    if given.effort.is_empty() {
        let idx: i64 = engine_listed_model(&e.id, models, &t.model);
        if idx >= 0 && idx < models.len() as i64 {
            let m: &Model = &models[((idx) as usize)];
            if !m.base.is_empty() {
                t.effort = m.base.clone();
                filled.push(String::from("effort"));
            }
        }
    } else {
        t.effort = given.effort.clone();
    }
    let mut r: Check = target_readiness(&t, &q.mode, ctx);
    if given.account.is_empty() {
        t.account = String::new();
        let mut options: Target = empty_target();
        options.effort = given.effort.clone();
        if given.speed != "default" {
            options.speed = given.speed.clone();
        }
        auto_account(
            false,
            &t,
            &options,
            &q.mode,
            ctx,
            p,
            &ctx.main,
            single(q, ctx),
            &mut r,
        );
    }
    if !r.reason.is_empty() {
        let reason: String = readiness_reason(&r, q.en);
        return failure(msg_target_unusable(q.en, &e.label, &t.model, &reason));
    }
    let mut d: Decision = selected_options(q, e, ctx, models, &r);
    if !d.error.is_empty() {
        return d;
    }
    if !d.selected.target.speed.is_empty() {
        r.target.speed = given.speed.clone();
    }
    d.selected.target = r.target;
    d.selected.choice = r.choice;
    d.by = String::from("target");
    d.filled = filled;
    return d;
}
fn explicit_target(q: &Request, p: &Policy, ctx: &Context, role: &Role, valid: bool) -> Decision {
    let given: &Target = &q.target;
    let mut t: Target = empty_target();
    t.engine = given.engine.clone();
    t.account = given.account.clone();
    if !given.account.is_empty() && given.account != "default" {
        let mut found: bool = false;
        for a in &ctx.accounts {
            if a.id != given.account {
                continue;
            }
            found = true;
            let owner: String = label(ctx, &a.engine);
            if !given.engine.is_empty() && a.engine != given.engine {
                let engine: String = label(ctx, &given.engine);
                return failure(msg_account_engine_mismatch(q.en, &a.name, &owner, &engine));
            }
            if given.engine.is_empty() {
                let parsed: Parsed = validate_engine(&ctx.engines, &a.engine, q.en);
                if !parsed.error.is_empty() {
                    let mut d: Decision = empty_decision();
                    d.error = parsed.error;
                    d.wire = parsed.wire;
                    d.code = parsed.code;
                    return d;
                }
            }
            t.engine = a.engine.clone();
            break;
        }
        if !found {
            return failure(msg_account_missing(q.en));
        }
    }
    if t.engine.is_empty() {
        t.engine = lower_engine(q, p, ctx, role, valid);
    }
    let account: String = resolved_account(&t, &ctx.main, &ctx.representatives);
    for e in &ctx.engines {
        if e.id != t.engine {
            continue;
        }
        for a in &ctx.accounts {
            if a.id == account {
                return complete(q, p, ctx, e, &a.info.models, &account);
            }
        }
        return complete(q, p, ctx, e, &e.login.info.models, &account);
    }
    return failure(msg_account_missing(q.en));
}
fn resolve_role(q: &Request, p: &Policy, ctx: &Context, role: &Role, valid: bool) -> Decision {
    if q.explicit {
        return explicit_target(q, p, ctx, role, valid);
    }
    if role.usage != "delegate" {
        let name: String = role_text(&role.role, q.en);
        if role.usage == "off" {
            return failure(msg_role_off(q.en, &name));
        }
        return failure(msg_role_main(q.en, &name));
    }
    if !role.slots.is_empty() {
        return from_list(q, p, ctx, role);
    }
    return from_main(q, p, ctx, role);
}
pub fn resolve_delegation_target(q: &Request, p: &Policy, ctx: &Context) -> Decision {
    let mut valid: bool = false;
    for role in &p.roles {
        if role.role == q.role {
            valid = true;
            break;
        }
    }
    let mut id: String = String::new();
    if valid {
        id = q.role.clone();
    } else {
        id = mode_default_role(&q.mode);
    }
    for role in &p.roles {
        if role.role != id {
            continue;
        }
        let d: Decision = resolve_role(q, p, ctx, role, valid);
        if !d.error.is_empty() {
            return d;
        }
        let error: String = allowed_targets_error(p, &d.selected.target, ctx, q.en);
        if !error.is_empty() {
            return failure(error);
        }
        return d;
    }
    return failure(msg_policy_no_targets(q.en));
}
fn iso_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let mut out = String::with_capacity(24);
    use std::fmt::Write;
    write!(
        out,
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y,
        m,
        d,
        rem / 3_600_000,
        rem / 60_000 % 60,
        rem / 1000 % 60,
        rem % 1000
    )
    .unwrap();
    out
}

pub fn target_account_id(t: &Target, main: &Target, reps: &Vec<Assignment>) -> String {
    let id: String = resolved_account(t, main, reps);
    if id == "default" {
        return String::new();
    }
    return id;
}
pub fn resolve_layers(
    q: &Request,
    layers: &Vec<Layer>,
    roles: &Vec<String>,
    engines: &Vec<String>,
    ctx: &Context,
) -> Decision {
    let p: Policy = resolve_policy(layers, roles, engines);
    return resolve_delegation_target(q, &p, ctx);
}
