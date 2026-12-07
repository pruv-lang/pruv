#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoginPhase { Nothing, Running, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusState { Failed, Login, Account, Cancel }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { Nothing, NoDefault, Removed, Login }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewKind { Folded, Focus, Detected, Connect }
pub struct AccountFacts {
    pub id: String, pub ready_state: bool, pub available: bool,
    pub login: LoginPhase, pub auth_busy: bool,
}
pub struct EngineFacts {
    pub id: String, pub present: bool, pub install: bool, pub wide: bool,
    pub available: bool, pub ready_state: bool, pub login_removed: bool,
    pub on: bool, pub state: String, pub chosen: Option<String>, pub accounts: Vec<AccountFacts>,
}
pub enum Candidate { Nothing, Cli, App(String) }
pub struct ViewFacts {
    pub auto: bool, pub link_engine: String, pub link: Option<String>, pub opt_link: bool,
    pub target_available: bool, pub none: bool, pub removed: bool, pub block: Reason,
    pub finished: bool, pub later: bool, pub step: u32, pub saved: bool,
    pub default_engine: String, pub default_account: Option<String>,
}
pub struct ViewResult { pub kind: ViewKind, pub engine: String, pub account: Option<String> }
pub struct IdName { pub id: String, pub name: String }

pub fn engine_ready(available: bool, none: bool, removed: bool, block: bool) -> bool {
    available && !none && !removed && !block
}
pub fn board_explicit(finished: bool, later: bool, step: u32, saved: bool) -> bool {
    (finished && !later) || step >= 2 || saved
}
pub fn folder_ready(workspace: &str, trusted: bool, restart: bool, problem: bool) -> bool {
    !workspace.is_empty() && trusted && !restart && !problem
}
pub fn path_draft(path: &str, trusted: bool, root: &str) -> bool {
    !path.is_empty() && !(trusted && path == root)
}
pub fn folder_done(workspace: &str, trusted: bool, restart: bool, problem: bool,
                   edit: bool, path: &str, root: &str) -> bool {
    folder_ready(workspace, trusted, restart, problem) && !edit && !path_draft(path, trusted, root)
}
pub fn account_logged_in(ready: bool, available: bool, login: LoginPhase, busy: bool) -> bool {
    ready && available && login == LoginPhase::Nothing && !busy
}
pub fn candidate_of(engine: &EngineFacts) -> Candidate {
    if !engine.present || engine.install || engine.wide { return Candidate::Nothing; }
    let mut first = None;
    for item in &engine.accounts {
        if account_logged_in(item.ready_state, item.available, item.login, item.auth_busy) {
            if engine.chosen.as_deref() == Some(item.id.as_str()) && !item.id.is_empty() {
                return Candidate::App(item.id.clone());
            }
            if first.is_none() { first = Some(item.id.clone()); }
        }
    }
    if engine.available && engine.ready_state && !engine.login_removed { return Candidate::Cli; }
    match first { Some(id) => Candidate::App(id), None => Candidate::Nothing }
}
fn app_engine(id: &str) -> bool { matches!(id, "claude" | "codex" | "grok") }
fn engine_index(engines: &[EngineFacts], id: &str) -> usize {
    for (i, engine) in engines.iter().enumerate() {
        if engine.id == id { return i; }
    }
    engines.len()
}
pub fn order_on(engines: &[EngineFacts]) -> Vec<String> {
    let mut result = Vec::new();
    for id in ["claude", "codex", "grok"] {
        let i = engine_index(engines, id);
        if i < engines.len() && engines[i].on { result.push(id.to_owned()); }
    }
    result
}
pub fn ordered_engines(engines: &[EngineFacts], visible: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for id in order_on(engines) {
        let i = engine_index(engines, &id);
        if i < engines.len() && engines[i].present { result.push(id); }
    }
    for id in visible {
        if !app_engine(id) { result.push(id.clone()); }
    }
    result
}
pub fn is_default_candidate(explicit: bool, ready: bool, default_engine: &str, engine: &str,
                            chosen: &Option<String>, account: &Option<String>) -> bool {
    explicit && ready && default_engine == engine && chosen == account
}
pub fn default_model_of(saved: &str, fallback: &str, first: &str) -> String {
    if !saved.is_empty() { saved.to_owned() }
    else if !fallback.is_empty() { fallback.to_owned() }
    else { first.to_owned() }
}
pub fn account_view(f: &ViewFacts, engines: &[EngineFacts], visible: &[String]) -> ViewResult {
    if !f.opt_link {
        if let Some(link) = &f.link {
            let i = engine_index(engines, &f.link_engine);
            if i < engines.len() && engines[i].present {
                for item in &engines[i].accounts {
                    if &item.id == link {
                        return ViewResult { kind: ViewKind::Focus, engine: String::new(), account: Some(item.id.clone()) };
                    }
                }
            }
        }
    }
    if f.auto {
        if engine_ready(f.target_available, f.none, f.removed, f.block != Reason::Nothing) {
            if board_explicit(f.finished, f.later, f.step, f.saved) {
                return ViewResult { kind: ViewKind::Folded, engine: String::new(), account: None };
            }
            return ViewResult { kind: ViewKind::Detected, engine: f.default_engine.clone(), account: f.default_account.clone() };
        }
        if f.block == Reason::Nothing {
            for id in ordered_engines(engines, visible) {
                let i = engine_index(engines, &id);
                if i < engines.len() {
                    let account = match candidate_of(&engines[i]) {
                        Candidate::Nothing => continue,
                        Candidate::Cli => None,
                        Candidate::App(account) => Some(account),
                    };
                    return ViewResult { kind: ViewKind::Detected, engine: id, account };
                }
            }
        }
    }
    ViewResult { kind: ViewKind::Connect, engine: String::new(), account: None }
}
pub fn installed_non_app(engines: &[EngineFacts], visible: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for id in visible {
        let i = engine_index(engines, id);
        if !app_engine(id) && i < engines.len() && engines[i].present
            && !matches!(engines[i].state.as_str(), "missing" | "unsupported-version" | "checking") {
            result.push(id.clone());
        }
    }
    result
}
pub fn focus_state(login: LoginPhase, ready: bool) -> FocusState {
    match login {
        LoginPhase::Failed => FocusState::Failed,
        LoginPhase::Running => FocusState::Login,
        LoginPhase::Nothing if ready => FocusState::Account,
        LoginPhase::Nothing => FocusState::Cancel,
    }
}
pub fn connect_reason(block: Reason) -> Reason { block }
pub fn keep_link(ready: bool, explicit: bool) -> bool { ready && explicit }

fn numbered_name(label: &str, index: usize) -> String {
    let mut name = String::with_capacity(label.len() + 4);
    name.push_str(label);
    name.push(' ');
    for place in [100, 10, 1] {
        if index >= place { name.push(char::from(b'0' + ((index / place) % 10) as u8)); }
    }
    name
}
pub fn default_account_name(label: &str, names: &[String]) -> String {
    for index in 2..names.len() + 2 {
        let name = numbered_name(label, index);
        let mut used = false;
        for existing in names {
            if name.eq_ignore_ascii_case(existing) {
                used = true;
                break;
            }
        }
        if !used { return name; }
    }
    // All earlier suffixes were occupied by distinct names.
    numbered_name(label, names.len() + 2)
}
fn includes(before: &[String], id: &str) -> bool {
    for old in before {
        if old == id { return true; }
    }
    false
}
pub fn created_id(accounts: &[IdName], before: &[String], name: &str) -> Option<String> {
    let mut first = None;
    for item in accounts {
        if !includes(before, &item.id) {
            if item.name == name { return Some(item.id.clone()); }
            if first.is_none() { first = Some(item.id.clone()); }
        }
    }
    first
}
