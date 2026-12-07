pub enum Kind { Chat, File, Tab, Mcp, Terminal, Changes, Note }
pub enum Auth { NoAuth, SignedOut, SigningIn, SignedIn, NeedsLogin }
pub enum AuthState { SignedOut, SigningIn, SignedIn, NeedsLogin }
pub struct Sess { pub id: String, pub title: String, pub updated_ms: i64, pub score: Option<i64> }
pub struct ChatItem { pub name: String, pub path: String, pub id: String }
pub struct MTab { pub id: String, pub title: String, pub host: String, pub url: String, pub shown: bool, pub last_used: i64, pub score: Option<i64> }
pub struct TabItem { pub name: String, pub path: String, pub id: String, pub host: String, pub url: String, pub shown: bool, pub last_used: i64 }
pub struct Srv { pub id: String, pub label: String, pub score: Option<i64>, pub auth: Auth }
pub struct McpItem { pub name: String, pub id: String, pub login: bool }
pub struct ItemFacts { pub has_source: bool, pub source: Kind, pub has_more: bool, pub more: Kind, pub chat: bool, pub tab: bool, pub mcp: bool }
pub struct Hidden { pub chat: bool, pub file: bool, pub tab: bool, pub mcp: bool, pub terminal: bool, pub changes: bool, pub note: bool }
pub struct PickRow { pub all: bool, pub kind: Kind }

fn eligible(score: Option<i64>) -> bool {
    score.is_some_and(|value| value >= 0)
}

fn end_index(limit: Option<i64>, fallback: i64, count: usize) -> usize {
    let end = limit.unwrap_or(fallback);
    if end < 0 {
        count.saturating_sub(usize::try_from(end.unsigned_abs()).unwrap_or(usize::MAX))
    } else {
        count.min(usize::try_from(end).unwrap_or(usize::MAX))
    }
}

pub fn chat_items(mut rows: Vec<Sess>, has_current: bool, current: &str, tokens: bool,
                  limit: Option<i64>, untitled: &str) -> Vec<ChatItem> {
    rows.retain(|row| eligible(row.score) && !(has_current && row.id == current));
    rows.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| b.updated_ms.cmp(&a.updated_ms)));
    let end = end_index(limit, if tokens { 8 } else { 5 }, rows.len());
    rows.into_iter().take(end).map(|row| ChatItem {
        path: if row.title.is_empty() { untitled.to_owned() } else { row.title.clone() },
        name: row.title,
        id: row.id,
    }).collect()
}

pub fn tab_items(mut rows: Vec<MTab>, has_current: bool, tokens: bool,
                 limit: Option<i64>) -> Vec<TabItem> {
    if !has_current { return Vec::new(); }
    if tokens {
        rows.retain(|row| eligible(row.score));
        rows.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| b.last_used.cmp(&a.last_used)));
    } else {
        rows.sort_by(|a, b| b.shown.cmp(&a.shown).then_with(|| {
            if a.shown { std::cmp::Ordering::Equal } else { b.last_used.cmp(&a.last_used) }
        }));
    }
    let end = end_index(limit, if tokens { 8 } else { 4 }, rows.len());
    rows.into_iter().take(end).map(|tab| {
        let path = [&tab.title, &tab.host, &tab.url].into_iter()
            .find(|text| !text.is_empty()).unwrap_or(&tab.url).clone();
        TabItem { name: tab.title, path, id: tab.id, host: tab.host, url: tab.url, shown: tab.shown, last_used: tab.last_used }
    }).collect()
}

// Login predicate copied from mentionnote/hand/mentionnote.rs.
pub fn mcp_login(auth: Option<AuthState>) -> bool {
    match auth {
        Some(AuthState::SignedIn | AuthState::SigningIn) | None => false,
        Some(_) => true,
    }
}

fn login_auth(auth: Auth) -> Option<AuthState> {
    match auth {
        Auth::NoAuth => None,
        Auth::SignedOut => Some(AuthState::SignedOut),
        Auth::SigningIn => Some(AuthState::SigningIn),
        Auth::SignedIn => Some(AuthState::SignedIn),
        Auth::NeedsLogin => Some(AuthState::NeedsLogin),
    }
}

pub fn mcp_items(mut servers: Vec<Srv>, tokens: bool) -> Vec<McpItem> {
    servers.retain(|row| eligible(row.score));
    servers.sort_by(|a, b| b.score.cmp(&a.score));
    let end = if tokens { 8 } else { servers.len() };
    servers.into_iter().take(end).map(|row| McpItem {
        name: row.label, id: row.id, login: mcp_login(login_auth(row.auth)),
    }).collect()
}

pub fn item_kind(item: ItemFacts) -> Kind {
    if item.has_source { return item.source; }
    if item.has_more { return item.more; }
    if item.chat { return Kind::Chat; }
    if item.tab { return Kind::Tab; }
    if item.mcp { return Kind::Mcp; }
    Kind::File
}

pub fn available_picks(hidden: Hidden, has_folder: bool, has_tabs: bool, has_mcp: bool) -> Vec<PickRow> {
    let mut out = vec![PickRow { all: true, kind: Kind::Chat }];
    for (included, kind) in [
        (!hidden.chat, Kind::Chat),
        (!hidden.file && has_folder, Kind::File),
        (!hidden.tab && has_tabs, Kind::Tab),
        (!hidden.mcp && has_mcp, Kind::Mcp),
        (!hidden.terminal, Kind::Terminal),
        (!hidden.changes, Kind::Changes),
        (!hidden.note, Kind::Note),
    ] {
        if included { out.push(PickRow { all: false, kind }); }
    }
    out
}
