use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Provider {
    pub needs_key: bool,
}
pub struct EngineAccount {
    pub id: String,
    pub engine: String,
    pub name: String,
    pub provider_invalid: bool,
    pub provider: Option<Provider>,
    pub credit_use: Option<bool>,
}
#[derive(Clone)]
pub enum Argument {
    Text(String),
    Number(f64),
}
#[derive(Clone)]
pub struct Param {
    pub key: String,
    pub value: Argument,
}
#[derive(Clone)]
pub struct WireText {
    pub key: String,
    pub args: Vec<Param>,
}
pub struct Block {
    pub text: String,
    pub i18n: Option<WireText>,
}
pub struct Auth {
    pub blocked: bool,
    pub message: String,
    pub error: Option<WireText>,
    pub received: bool,
    pub has_key: bool,
}
#[derive(Clone)]
pub struct EngineInfo {
    pub state: String,
    pub available: bool,
    pub detail: String,
    pub minimum_version: String,
}
#[derive(Clone)]
pub struct AccountReadiness {
    pub engine: String,
    pub name: String,
    pub info: EngineInfo,
    pub blocked: Option<String>,
    pub blocked_i18n: Option<WireText>,
    pub credit_use: Option<bool>,
}
pub struct Cached {
    pub value: Option<AccountReadiness>,
}
#[derive(Clone)]
pub struct Candidate {
    pub account: Option<String>,
    pub name: Option<String>,
    pub info: EngineInfo,
    pub credit_use: bool,
    pub metered: bool,
    pub preferred: bool,
    pub unusable: Option<bool>,
}
#[derive(Clone, Copy)]
pub enum Root {
    Local(Option<bool>),
    Remote,
    Ai,
}
pub enum SentFrom {
    Direct(Root),
    Ai(Root, String, String),
}
pub enum Call {
    Blocked(String),
    Message(String),
    Error(String),
    Received,
    Key(String),
    State(String),
    Lookup(String),
    Login(String),
    Schedule(String, String),
}

fn provider_block(text: &str, key: &str) -> Option<Block> {
    Some(Block {
        text: text.to_owned(),
        i18n: Some(WireText {
            key: key.to_owned(),
            args: Vec::new(),
        }),
    })
}

pub fn delegation_account_block(
    account: &EngineAccount,
    auth: &Auth,
    server: bool,
    calls: &mut Vec<Call>,
) -> Option<Block> {
    calls.push(Call::Blocked(account.id.clone()));
    if auth.blocked {
        calls.push(Call::Message(account.id.clone()));
        calls.push(Call::Error(account.id.clone()));
        return Some(Block {
            text: auth.message.clone(),
            i18n: auth.error.clone(),
        });
    }
    if account.provider_invalid {
        return provider_block(
            "연결 설정을 읽지 못해 쓰지 않아.",
            "wireEngine.provider.invalidBlocked",
        );
    }
    if let Some(provider) = account.provider {
        if server {
            return provider_block(
                "서버 버전은 연결 계정을 쓰지 않아.",
                "wireEngine.provider.serverEdition",
            );
        }
        calls.push(Call::Received);
        if !auth.received {
            return provider_block("키를 아직 받지 못했어.", "wireEngine.provider.keyWait");
        }
        if provider.needs_key {
            calls.push(Call::Key(account.id.clone()));
            if !auth.has_key {
                return provider_block("키를 넣어 줘.", "wireEngine.provider.needsKey");
            }
        }
    }
    None
}

pub fn delegation_account_readiness(
    id: &str,
    account: &Option<EngineAccount>,
    auth: &Auth,
    server: bool,
    info: &EngineInfo,
    calls: &mut Vec<Call>,
) -> Option<AccountReadiness> {
    let a = account.as_ref()?;
    let block = delegation_account_block(a, auth, server, calls);
    calls.push(Call::State(id.to_owned()));
    let (blocked, blocked_i18n) = match block {
        Some(b) => (Some(b.text), b.i18n),
        None => (None, None),
    };
    Some(AccountReadiness {
        engine: a.engine.clone(),
        name: a.name.clone(),
        info: info.clone(),
        blocked,
        blocked_i18n,
        credit_use: a.credit_use.filter(|enabled| *enabled),
    })
}

pub fn policy_accounts(
    cache: &mut HashMap<String, Cached>,
    id: &str,
    answer: &Option<AccountReadiness>,
    calls: &mut Vec<Call>,
) -> Option<AccountReadiness> {
    if let Some(hit) = cache.get(id) {
        return hit.value.clone();
    }
    calls.push(Call::Lookup(id.to_owned()));
    cache.insert(
        id.to_owned(),
        Cached {
            value: answer.clone(),
        },
    );
    answer.clone()
}

pub fn policy_candidates(
    engine: &str,
    list: &mut Vec<Candidate>,
    login: &str,
    calls: &mut Vec<Call>,
) {
    calls.push(Call::Login(engine.to_owned()));
    if let Some(first) = list.first_mut() {
        first.name = Some(login.to_owned());
    }
}

pub fn scheduled_default_credit_use() -> bool {
    false
}

pub fn scheduled_session_creator(
    id: &str,
    answer: &Option<AccountReadiness>,
    calls: &mut Vec<Call>,
) -> Option<AccountReadiness> {
    calls.push(Call::Lookup(id.to_owned()));
    let mut copy = answer.as_ref()?.clone();
    copy.credit_use = Some(false);
    Some(copy)
}

fn local_schedule(root: Root) -> bool {
    matches!(root, Root::Local(Some(true)))
}

pub fn schedule_origin_of(
    sender: &Option<SentFrom>,
    from_schedule: bool,
    calls: &mut Vec<Call>,
) -> bool {
    match sender {
        None => false,
        Some(SentFrom::Direct(root)) => local_schedule(*root),
        Some(SentFrom::Ai(root, session, turn)) => {
            if local_schedule(*root) {
                return true;
            }
            calls.push(Call::Schedule(session.clone(), turn.clone()));
            from_schedule
        }
    }
}
