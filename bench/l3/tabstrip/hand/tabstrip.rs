#[derive(Clone, Copy)]
pub enum TakeState { Starting, Held }
pub enum Name { Title(String), Host(String), NewTab }
#[derive(Clone, Copy)]
pub enum Engine { Claude, Codex, Grok, Other }
pub enum Tip { Agent, Shared, Plain }
pub enum LiveTip { UserTurn, AgentLive }
#[derive(Clone, Copy)]
pub enum Part { Own, Remote }
#[derive(PartialEq, Eq)]
pub enum EKind { TabAt, Head, Sep }

pub struct Tab {
    pub id: String, pub title: String, pub url: String, pub host: String,
    pub handoff: Option<String>, pub takeover: Option<String>, pub owner: Option<String>, pub shared: Option<String>,
    pub has_take: bool, pub take_state: TakeState, pub last_used: i64,
    pub pinned: bool, pub suspended: bool, pub keep: bool, pub muted: bool, pub audible: bool,
    pub agent_active: bool, pub user_turn: bool, pub loading: bool, pub permission: bool, pub dialog: bool, pub favicon: String,
}
pub struct Who { pub has_owner: bool, pub owner_engine: Engine, pub has_sharer: bool, pub sharer_engine: Engine }
#[derive(Clone, Copy)]
pub struct LookDeps { pub host: bool, pub offer: bool, pub close_block: bool, pub can_move: bool, pub can_mute: bool }
pub struct Look {
    pub active: bool, pub agent_active: bool, pub pinned: bool, pub suspended: bool, pub grouped: bool, pub host: bool,
    pub draggable: bool, pub ec: Engine, pub live: bool, pub live_tip: Option<LiveTip>, pub user_turn: bool, pub line: Engine, pub tip: Tip, pub favicon: bool, pub loading: bool,
    pub engine: Engine, pub has_engine: bool, pub shared: bool, pub handoff: bool, pub has_take: bool,
    pub take_state: TakeState, pub take_badge: bool, pub perm: bool, pub offer: bool, pub keep: bool,
    pub dialog: bool, pub sound: bool, pub muted: bool, pub close_block: bool,
}
pub struct Run { pub owner: String, pub part: Part, pub start: usize, pub end: usize, pub asking: Option<usize> }
pub struct StripState { pub runs: Vec<Run> }
pub struct ERow { pub kind: EKind, pub id: String, pub grouped: bool, pub n: i64, pub perm: bool }

fn copy_text(text: &str) -> String {
    text.to_owned()
}

fn nonempty(id: Option<&str>) -> bool {
    id.is_some_and(|text| !text.is_empty())
}

fn id_is(id: Option<&str>, value: &str) -> bool {
    id == Some(value)
}

pub fn tab_name(tab: &Tab) -> Name {
    if !tab.title.is_empty() && tab.title != "about:blank" {
        return Name::Title(copy_text(&tab.title));
    }
    if !tab.url.is_empty() && tab.url != "about:blank" {
        return Name::Host(copy_text(&tab.host));
    }
    Name::NewTab
}

fn append_owner(mut ids: Vec<String>, id: Option<&str>) -> Vec<String> {
    if let Some(text) = id {
        if !text.is_empty() {
            ids.push(copy_text(text));
        }
    }
    ids
}

pub fn owners_of(tab: &Tab) -> Vec<String> {
    let mut ids = Vec::new();
    ids = append_owner(ids, tab.handoff.as_deref());
    ids = append_owner(ids, tab.takeover.as_deref());
    ids = append_owner(ids, tab.owner.as_deref());
    ids = append_owner(ids, tab.shared.as_deref());
    ids
}

fn is_user(tab: &Tab) -> bool {
    !nonempty(tab.handoff.as_deref()) && !nonempty(tab.takeover.as_deref())
        && !nonempty(tab.owner.as_deref()) && !nonempty(tab.shared.as_deref())
}

pub fn last_user_tab(tabs: &[Tab]) -> Option<String> {
    let mut best_used = None;
    let mut best = 0;
    for (i, tab) in tabs.iter().enumerate() {
        let later = best_used.is_none_or(|used| tab.last_used > used);
        if is_user(tab) && later {
            best = i;
            best_used = Some(tab.last_used);
        }
    }
    best_used.map(|_| copy_text(&tabs[best].id))
}

fn data_icon(text: &str) -> bool {
    text.as_bytes().starts_with(b"data:")
}

pub fn look_of(tab: &Tab, who: &Who, active: Option<&str>, deps: LookDeps, grouped: bool) -> Look {
    let owner = nonempty(tab.owner.as_deref()) && who.has_owner;
    let sharer = !owner && nonempty(tab.shared.as_deref()) && who.has_sharer;
    let handoff = tab.handoff.is_some();
    let mut tip = Tip::Plain;
    let mut engine = Engine::Other;
    let mut ec = Engine::Other;
    if sharer {
        tip = Tip::Shared;
        if tab.agent_active { ec = who.sharer_engine; }
    }
    if owner {
        tip = Tip::Agent;
        engine = who.owner_engine;
        if tab.agent_active { ec = engine; }
    }
    let live_tip = if owner || sharer {
        if tab.user_turn { Some(LiveTip::UserTurn) }
        else if tab.agent_active { Some(LiveTip::AgentLive) }
        else { None }
    } else { None };
    Look {
        active: id_is(active, &tab.id), agent_active: tab.agent_active, pinned: tab.pinned,
        suspended: tab.suspended, grouped, host: deps.host,
        draggable: deps.can_move, ec, live: (tab.agent_active || tab.user_turn) && (owner || sharer),
        live_tip, user_turn: tab.user_turn, line: engine,
        tip, favicon: data_icon(&tab.favicon), loading: tab.loading, engine, has_engine: owner,
        shared: sharer, handoff, has_take: tab.has_take, take_state: tab.take_state,
        take_badge: !handoff && tab.has_take, perm: tab.permission, offer: deps.offer, keep: tab.keep,
        dialog: tab.dialog, sound: deps.can_mute && (tab.audible || tab.muted), muted: tab.muted, close_block: deps.close_block,
    }
}

fn contains(ids: &[String], id: &str) -> bool {
    ids.iter().any(|item| item == id)
}

fn tab_row(tab: &Tab, grouped: bool) -> ERow {
    ERow { kind: EKind::TabAt, id: copy_text(&tab.id), grouped, n: 0, perm: false }
}

pub fn group_members(runs: &[Run], owner: &str) -> Option<usize> {
    let mut i = 0;
    while i < runs.len() {
        if runs[i].owner == owner { return Some(i); }
        i += 1;
    }
    None
}

fn run_end(tabs: &[Tab], start: usize, owner: &str) -> usize {
    let pinned = tabs[start].pinned;
    let mut end = start + 1;
    while end < tabs.len() {
        let member = &tabs[end];
        if !id_is(member.owner.as_deref(), owner) || member.pinned != pinned { break; }
        end += 1;
    }
    end
}

fn first_permission(tabs: &[Tab], start: usize, end: usize) -> Option<usize> {
    let mut i = start;
    while i < end {
        if tabs[i].permission { return Some(i); }
        i += 1;
    }
    None
}

fn add_part(mut rows: Vec<ERow>, state: &mut StripState, tabs: &[Tab], part: Part,
            active: Option<&str>, collapsed: &[String]) -> Vec<ERow> {
    let mut started = Vec::new();
    let mut at = 0;
    while at < tabs.len() {
        let tab = &tabs[at];
        if let Some(owner) = tab.owner.as_deref() {
            if !owner.is_empty() && !contains(&started, owner) {
                started.push(copy_text(owner));
                let end = run_end(tabs, at, owner);
                let asking = first_permission(tabs, at, end);
                if group_members(&state.runs, owner).is_none() {
                    state.runs.push(Run { owner: copy_text(owner), part, start: at, end, asking });
                }
                rows.push(ERow { kind: EKind::Head, id: copy_text(owner), grouped: false,
                    n: (end - at) as i64, perm: asking.is_some() });
                let folded = contains(collapsed, owner);
                let mut i = at;
                while i < end {
                    let member = &tabs[i];
                    if !folded || id_is(active, &member.id) { rows.push(tab_row(member, true)); }
                    i += 1;
                }
                at = end;
                continue;
            }
        }
        rows.push(tab_row(tab, false));
        at += 1;
    }
    rows
}

pub fn strip_rows(state: &mut StripState, own: &[Tab], remote: &[Tab], active: Option<&str>,
                  collapsed: &[String]) -> Vec<ERow> {
    let mut rows = Vec::new();
    state.runs.clear();
    rows = add_part(rows, state, own, Part::Own, active, collapsed);
    if !own.is_empty() && !remote.is_empty() {
        rows.push(ERow { kind: EKind::Sep, id: String::new(), grouped: false, n: 0, perm: false });
    }
    add_part(rows, state, remote, Part::Remote, active, collapsed)
}

pub fn visible_tabs(rows: &[ERow]) -> Vec<String> {
    let mut out = Vec::new();
    for row in rows {
        if row.kind == EKind::TabAt {
            out.push(copy_text(&row.id));
        }
    }
    out
}
