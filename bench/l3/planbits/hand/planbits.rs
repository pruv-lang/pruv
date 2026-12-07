pub enum StepStatus { Pending, Running, Done, Failed, Skipped, NotRun }
pub enum PlanState { Running, Finished }
pub struct Step { pub action: String, pub status: StepStatus, pub target: Option<String> }
pub struct SessionRow { pub id: String, pub title: String }
pub enum PlanCounts { Progress(i64, i64), Counts(i64, i64, i64) }
pub enum FormMode { Create, Join }
pub struct Form {
    pub mode: FormMode,
    pub passphrase: String,
    pub again: String,
    pub device_name: String,
    pub ack: bool,
    pub records: bool,
    pub attachments: bool,
    pub settings: bool,
}
pub struct PasswordForm { pub current: String, pub next: String, pub again: String }
pub struct Drafts {
    pub form: Option<Form>,
    pub path_input: Option<String>,
    pub password: Option<PasswordForm>,
    pub name_draft: Option<String>,
    pub saved_name: String,
    pub unlock: String,
    pub rejoin: String,
}
pub enum PartKind { LastPush, LastPull, Pending, MissingBlobs, Running }
pub struct StatusPart { pub kind: PartKind, pub n: Option<i64> }

pub fn plan_counts(steps: &[Step], state: PlanState) -> PlanCounts {
    let (mut done, mut failed, mut left) = (0, 0, 0);
    for step in steps {
        match step.status {
            StepStatus::Done => done += 1,
            StepStatus::Failed => failed += 1,
            StepStatus::Skipped | StepStatus::NotRun => left += 1,
            StepStatus::Pending | StepStatus::Running => {}
        }
    }
    match state {
        PlanState::Running => PlanCounts::Progress(done, steps.len().try_into().unwrap()),
        PlanState::Finished => PlanCounts::Counts(done, failed, left),
    }
}

fn session_action(action: &str) -> bool {
    ["session", "send", "chat"].iter().any(|name| {
        action.as_bytes().windows(name.len()).any(|window| window == name.as_bytes())
    })
}

pub fn plan_target(steps: &[Step], sessions: &[SessionRow]) -> Option<String> {
    let mut found: Option<&str> = None;
    let mut checked = 0;
    for step in steps {
        let Some(title) = step.target.as_deref().filter(|title| !title.is_empty()) else {
            continue;
        };
        if !session_action(&step.action) { continue; }
        if checked == 3 { break; }
        checked += 1;
        let mut matches = sessions.iter().filter(|session| session.title == title);
        let id = matches.next()?.id.as_str();
        if matches.next().is_some() || found.is_some_and(|previous| previous != id) {
            return None;
        }
        found = (!id.is_empty()).then_some(id);
    }
    found.map(str::to_owned)
}

pub fn action_label(action: &str, title: &str, label: &Option<String>) -> String {
    if action.is_empty() { title.to_owned() } else { label.as_deref().unwrap_or(action).to_owned() }
}

fn js_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{D}' | ' ' | '\u{A0}' | '\u{1680}' |
        '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' |
        '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

pub fn form_ready(form: &Form) -> bool {
    let s = &form.passphrase;
    let mut units = 0usize;
    for c in s.chars() {
        units += c.len_utf16();
        if units >= 8 { break; }
    }
    units >= 8 && !form.device_name.trim_matches(js_space).is_empty() &&
        match form.mode {
            FormMode::Create => form.passphrase == form.again && form.ack,
            FormMode::Join => true,
        }
}

pub fn status_parts(pending: i64, missing_blobs: i64, running: bool) -> Vec<StatusPart> {
    let mut out = Vec::with_capacity(5);
    out.push(StatusPart { kind: PartKind::LastPush, n: None });
    out.push(StatusPart { kind: PartKind::LastPull, n: None });
    if pending != 0 { out.push(StatusPart { kind: PartKind::Pending, n: Some(pending) }); }
    if missing_blobs != 0 { out.push(StatusPart { kind: PartKind::MissingBlobs, n: Some(missing_blobs) }); }
    if running { out.push(StatusPart { kind: PartKind::Running, n: None }); }
    out
}

pub fn draft_dirty(d: &Drafts) -> bool {
    d.form.as_ref().is_some_and(|form| {
        !form.passphrase.is_empty() || !form.again.is_empty() ||
            !form.device_name.trim_matches(js_space).is_empty() ||
            form.ack || !form.records || !form.attachments || !form.settings
    }) || d.path_input.as_ref().is_some_and(|path| !path.trim_matches(js_space).is_empty())
        || d.password.as_ref().is_some_and(|password| {
            !password.current.is_empty() || !password.next.is_empty() || !password.again.is_empty()
        })
        || d.name_draft.as_ref().is_some_and(|name| name.trim_matches(js_space) != d.saved_name)
        || !d.unlock.is_empty() || !d.rejoin.is_empty()
}
