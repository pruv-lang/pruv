#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer { Global, Project, Session }
pub enum AccountRef { Default, Named(String) }
pub enum EmptyAccountKind { Rep(String), Main, Default, Chat(String), ChatDefault }

fn chat_account(layer: Layer, has_session: bool, run_as: bool, chat_matches: bool, account: &str) -> Option<&str> {
    if layer == Layer::Session && has_session && !run_as && chat_matches { Some(account) } else { None }
}

pub fn inherited_account(rep: &str, layer: Layer, has_session: bool, run_as: bool, chat_matches: bool, account: &str) -> AccountRef {
    if rep == "default" { return AccountRef::Default; }
    if !rep.is_empty() { return AccountRef::Named(rep.to_owned()); }
    if let Some(id) = chat_account(layer, has_session, run_as, chat_matches, account) {
        if !id.is_empty() { return AccountRef::Named(id.to_owned()); }
    }
    AccountRef::Default
}

pub fn empty_account_kind(rep: &str, layer: Layer, has_session: bool, run_as: bool, chat_matches: bool, account: &str) -> EmptyAccountKind {
    if !rep.is_empty() { return EmptyAccountKind::Rep(rep.to_owned()); }
    if layer != Layer::Session { return EmptyAccountKind::Main; }
    match chat_account(layer, has_session, run_as, chat_matches, account) {
        Some(id) if !id.is_empty() => EmptyAccountKind::Chat(id.to_owned()),
        Some(_) => EmptyAccountKind::ChatDefault,
        None => EmptyAccountKind::Default,
    }
}

#[derive(Clone, Copy)]
pub enum EngineId { Codex, Claude, Grok, Agy, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor, Retired }
fn engine_label(engine: EngineId) -> &'static str {
    match engine {
        EngineId::Codex => "Codex",
        EngineId::Claude => "Claude",
        EngineId::Grok => "Grok",
        EngineId::Agy => "Antigravity",
        EngineId::Opencode => "OpenCode",
        EngineId::Kiro => "Kiro",
        EngineId::Qwen => "Qwen Code",
        EngineId::Gemini => "Gemini CLI",
        EngineId::Copilot => "GitHub Copilot",
        EngineId::Cursor => "Cursor",
        EngineId::Retired => "",
    }
}

pub fn target_text(engine: EngineId, model: &str, effort: &str, speed: &str) -> String {
    let mut text = String::new();
    text.push_str(engine_label(engine));
    text.push_str(" · ");
    text.push_str(model);
    if !effort.is_empty() {
        text.push_str(" · ");
        text.push_str(effort);
    }
    if !speed.is_empty() {
        text.push_str(" · ");
        text.push_str(speed);
    }
    text
}

#[derive(Clone, Copy, Debug)]
pub enum RoleId { Research, Design, Implement, Verify, Review, Chores, Debate, Docs, Translate }
#[derive(Clone, Copy, Debug)]
pub enum RuleKey { Frequency, ReviewRounds, AllowWrite, MainApplies, AllowedTargets, Notes, DelegationAccounts }
const ROLE_IDS: [RoleId; 9] = [RoleId::Research, RoleId::Design, RoleId::Implement, RoleId::Verify, RoleId::Review, RoleId::Chores, RoleId::Debate, RoleId::Docs, RoleId::Translate];
const RULE_KEYS: [RuleKey; 7] = [RuleKey::Frequency, RuleKey::ReviewRounds, RuleKey::AllowWrite, RuleKey::MainApplies, RuleKey::AllowedTargets, RuleKey::Notes, RuleKey::DelegationAccounts];

pub struct Diff {
    pub roles: Vec<RoleId>,
    pub rules: Vec<RuleKey>,
    pub count: usize,
}

fn entry_text(text: &str) -> &str {
    match text {
        "{}" | "undefined" => "",
        _ => text,
    }
}

pub fn policy_diff(current: Vec<String>, saved: Vec<String>, rules_current: Vec<String>, rules_saved: Vec<String>) -> Diff {
    let mut roles = Vec::new();
    let mut rules = Vec::new();
    for i in 0..ROLE_IDS.len() {
        if entry_text(&current[i]) != entry_text(&saved[i]) { roles.push(ROLE_IDS[i]); }
    }
    for i in 0..RULE_KEYS.len() {
        if rules_current[i] != rules_saved[i] { rules.push(RULE_KEYS[i]); }
    }
    let count = roles.len() + rules.len();
    Diff { roles, rules, count }
}
