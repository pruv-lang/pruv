// Hand Rust for the command palette decisions of Lair dc75b4738, src/renderer/palette.ts.
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section { Now, Frequent, Recent, Start, Browse, Back, Command, Set, Legacy, Session }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Group { Go, Chat, Pane, View, Project, Settings, Help }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PState { Top, InGroup, Legacy }
pub enum Sel { Nothing, At(usize) }

pub struct RawRecent { pub text: Option<String> }
pub enum CountVal { Int(i64), Other }
pub struct RawCount { pub id: String, pub value: CountVal }
pub struct Count { pub id: String, pub n: i64 }
pub struct Sess { pub id: String, pub updated_ms: i64, pub score: Option<i64> }
pub struct SetRow { pub id: String, pub current: bool, pub number: usize, pub score: Option<i64> }
pub struct Cmd {
    pub id: String,
    pub group: Group,
    pub visible: bool,
    pub label_score: Option<i64>,
    pub kw_score: Option<i64>,
}
pub struct Scored { pub id: String, pub score: Option<i64> }
pub struct GroupCount { pub group: Group, pub browse: usize, pub legacy: usize }
pub struct BrowseRow { pub group: Group, pub n: usize }
pub struct TopRow { pub section: Section, pub id: String }
pub struct TopIn {
    pub visible: Vec<String>,
    pub recent: Vec<String>,
    pub counts: Vec<Count>,
    pub attention: bool,
    pub groups: Vec<GroupCount>,
}
pub struct RenderIn {
    pub state: PState,
    pub group: Group,
    pub query: bool,
    pub top: Vec<TopRow>,
    pub cmds: Vec<Cmd>,
    pub sets: Vec<String>,
    pub legacy: Vec<String>,
    pub sessions: Vec<String>,
}

struct ScoreKey { id: String, score: i64 }
struct SessKey { id: String, score: i64, updated_ms: i64 }
struct SetKey { id: String, score: i64, number: usize }
struct Freq { id: String, n: i64, recent_at: usize }

fn copy_text(s: &str) -> String {
    s.to_owned()
}

fn contains(ids: &[String], id: &str) -> bool {
    for candidate in ids {
        if candidate == id { return true; }
    }
    false
}

pub fn read_recent(raw: &[RawRecent], known: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < raw.len() && out.len() < 50 {
        if let Some(text) = &raw[i].text {
            if contains(known, text) { out.push(copy_text(text)); }
        }
        i += 1;
    }
    out
}

pub fn read_counts(raw: &[RawCount], known: &[String]) -> Vec<Count> {
    let mut out = Vec::new();
    for row in raw {
        if let CountVal::Int(n) = row.value {
            if n > 0 && contains(known, &row.id) {
                out.push(Count { id: copy_text(&row.id), n });
            }
        }
    }
    out
}

pub fn remember_recent(recent: &[String], id: &str) -> Vec<String> {
    let mut out = Vec::new();
    out.push(id.to_owned());
    let mut i = 0;
    while i < recent.len() && out.len() < 50 {
        if recent[i] != id {
            out.push(copy_text(&recent[i]));
        }
        i += 1;
    }
    out
}

fn count_of(counts: &[Count], id: &str) -> Option<i64> {
    for row in counts {
        if row.id == id { return Some(row.n); }
    }
    None
}

pub fn bump_count(counts: &[Count], id: &str) -> Vec<Count> {
    let old_count = count_of(counts, id);
    let mut next = 1;
    if let Some(n) = old_count {
        next = n;
        if n < i64::MAX { next = n + 1; }
    }
    let mut out = Vec::new();
    for row in counts {
        let mut n = row.n;
        if row.id == id { n = next; }
        out.push(Count { id: copy_text(&row.id), n });
    }
    if old_count.is_none() {
        out.push(Count { id: id.to_owned(), n: next });
    }
    out
}

fn by_session(a: &SessKey, b: &SessKey) -> Ordering {
    let order = b.score.cmp(&a.score);
    if order != Ordering::Equal { return order; }
    b.updated_ms.cmp(&a.updated_ms)
}

pub fn session_picks(rows: &[Sess], current: Option<&str>) -> Vec<String> {
    let mut kept = Vec::new();
    for row in rows {
        if current != Some(row.id.as_str()) {
            if let Some(score) = row.score {
                if score >= 0 {
                    kept.push(SessKey { id: copy_text(&row.id), score, updated_ms: row.updated_ms });
                }
            }
        }
    }
    kept.sort_by(by_session);
    let mut out = Vec::new();
    for row in kept.iter().take(8) {
        out.push(copy_text(&row.id));
    }
    out
}

fn by_set(a: &SetKey, b: &SetKey) -> Ordering {
    let order = b.score.cmp(&a.score);
    if order != Ordering::Equal { return order; }
    a.number.cmp(&b.number)
}

pub fn set_picks(rows: &[SetRow]) -> Vec<String> {
    let mut kept = Vec::new();
    for row in rows {
        if !row.current {
            if let Some(score) = row.score {
                if score >= 0 {
                    kept.push(SetKey { id: copy_text(&row.id), score, number: row.number });
                }
            }
        }
    }
    kept.sort_by(by_set);
    let mut out = Vec::new();
    for row in &kept {
        out.push(copy_text(&row.id));
    }
    out
}

fn best_score(label: Option<i64>, keyword: Option<i64>) -> Option<i64> {
    if let Some(score) = label {
        if score >= 0 {
            if let Some(other) = keyword {
                if other > score { return Some(other); }
            }
            return Some(score);
        }
    }
    if let Some(other) = keyword {
        if other >= 0 { return Some(other); }
    }
    None
}

fn by_score(a: &ScoreKey, b: &ScoreKey) -> Ordering {
    b.score.cmp(&a.score)
}

pub fn matching(cmds: &[Cmd]) -> Vec<String> {
    let mut keys = Vec::new();
    for cmd in cmds {
        if let Some(score) = best_score(cmd.label_score, cmd.kw_score) {
            keys.push(ScoreKey { id: copy_text(&cmd.id), score });
        }
    }
    keys.sort_by(by_score);
    let mut out = Vec::new();
    for key in &keys {
        out.push(copy_text(&key.id));
    }
    out
}

fn matched(score: Option<i64>) -> bool {
    match score {
        Some(value) => value >= 0,
        None => false,
    }
}

pub fn legacy_filter(rows: &[Scored], query: bool) -> Vec<String> {
    let mut out = Vec::new();
    for row in rows {
        if !query || matched(row.score) {
            out.push(copy_text(&row.id));
        }
    }
    out
}

fn now_id(i: usize) -> String {
    if i == 0 { return "stop-reply".to_owned(); }
    "next-attention".to_owned()
}

fn start_id(i: usize) -> String {
    if i == 0 { return "new-chat".to_owned(); }
    if i == 1 { return "quick-open".to_owned(); }
    if i == 2 { return "attention".to_owned(); }
    "settings".to_owned()
}

fn group_id(group: Group) -> String {
    match group {
        Group::Go => "go".to_owned(),
        Group::Chat => "chat".to_owned(),
        Group::Pane => "pane".to_owned(),
        Group::View => "view".to_owned(),
        Group::Project => "project".to_owned(),
        Group::Settings => "settings".to_owned(),
        Group::Help => "help".to_owned(),
    }
}

fn recent_position(recent: &[String], id: &str) -> usize {
    for (i, candidate) in recent.iter().enumerate() {
        if candidate == id { return i; }
    }
    50
}

fn by_count(a: &Freq, b: &Freq) -> Ordering {
    let order = b.n.cmp(&a.n);
    if order != Ordering::Equal { return order; }
    a.recent_at.cmp(&b.recent_at)
}

fn chosen(rows: &[TopRow], before: usize, id: &str) -> bool {
    for row in &rows[..before] {
        if row.id == id { return true; }
    }
    false
}

pub fn top_entries(input: &TopIn) -> Vec<TopRow> {
    let mut out = Vec::new();
    let now_len = if input.attention { 2 } else { 1 };
    for i in 0..now_len {
        let id = now_id(i);
        if contains(&input.visible, &id) {
            out.push(TopRow { section: Section::Now, id });
        }
    }

    let mut keys = Vec::new();
    for id in &input.visible {
        if let Some(n) = count_of(&input.counts, id) {
            if n >= 2 {
                keys.push(Freq { id: copy_text(id), n, recent_at: recent_position(&input.recent, id) });
            }
        }
    }
    keys.sort_by(by_count);

    let after_now = out.len();
    let mut frequent = 0;
    let mut i = 0;
    while i < keys.len() && frequent < 3 {
        let key = &keys[i];
        if !chosen(&out, after_now, &key.id) {
            out.push(TopRow { section: Section::Frequent, id: copy_text(&key.id) });
            frequent += 1;
        }
        i += 1;
    }

    let after_frequent = out.len();
    let mut recent = 0;
    i = 0;
    while i < input.recent.len() && recent < 5 - frequent {
        let id = &input.recent[i];
        if contains(&input.visible, id) && !chosen(&out, after_frequent, id) {
            out.push(TopRow { section: Section::Recent, id: copy_text(id) });
            recent += 1;
        }
        i += 1;
    }

    if frequent == 0 && recent == 0 {
        let before_start = out.len();
        for i in 0..4 {
            let id = start_id(i);
            if contains(&input.visible, &id) && !chosen(&out, before_start, &id) {
                out.push(TopRow { section: Section::Start, id });
            }
        }
    }

    let groups = browse_counts(&input.groups);
    for row in &groups {
        out.push(TopRow { section: Section::Browse, id: group_id(row.group) });
    }
    out
}

fn browse_total(row: &GroupCount) -> usize {
    if row.group == Group::Go {
        let max = usize::MAX;
        if row.legacy <= max - row.browse { return row.browse + row.legacy; }
        return max;
    }
    row.browse
}

pub fn browse_counts(groups: &[GroupCount]) -> Vec<BrowseRow> {
    let mut out = Vec::new();
    for row in groups {
        let n = browse_total(row);
        if n > 0 {
            out.push(BrowseRow { group: row.group, n });
        }
    }
    out
}

fn hidden_in_browse(id: &str) -> bool {
    id == "workspace-1" || id == "workspace-2" || id == "workspace-3"
        || id == "workspace-4" || id == "workspace-5" || id == "workspace-6"
        || id == "workspace-7" || id == "workspace-8" || id == "workspace-9"
        || id == "workspace-next" || id == "workspace-previous"
        || id == "next-tab" || id == "previous-tab"
        || id == "close-tab" || id == "close-window"
        || id == "find-next" || id == "find-previous"
        || id == "pane-set-1" || id == "pane-set-2" || id == "pane-set-3"
        || id == "pane-set-4" || id == "pane-set-5" || id == "pane-set-6"
        || id == "pane-set-7" || id == "pane-set-8" || id == "pane-set-9"
}

fn visible_commands(input: &RenderIn) -> Vec<Cmd> {
    let mut out = Vec::new();
    for cmd in &input.cmds {
        if cmd.visible && (input.state == PState::Top
            || (cmd.group == input.group && (input.query || !hidden_in_browse(&cmd.id))))
        {
            out.push(Cmd { id: copy_text(&cmd.id), group: cmd.group, visible: cmd.visible,
                label_score: cmd.label_score, kw_score: cmd.kw_score });
        }
    }
    out
}

fn append_rows(mut out: Vec<TopRow>, ids: &[String], section: Section) -> Vec<TopRow> {
    for id in ids {
        out.push(TopRow { section, id: copy_text(id) });
    }
    out
}

pub fn render_entries(input: &RenderIn) -> Vec<TopRow> {
    let mut out = Vec::new();
    if input.state == PState::Top && !input.query {
        for row in &input.top {
            out.push(TopRow { section: row.section, id: copy_text(&row.id) });
        }
        return out;
    }

    if input.state != PState::Top {
        out.push(TopRow { section: Section::Back, id: String::new() });
    }
    if input.state == PState::Legacy {
        return append_rows(out, &input.legacy, Section::Legacy);
    }

    let cmds = visible_commands(input);
    let ids = matching(&cmds);
    out = append_rows(out, &ids, Section::Command);
    if input.state == PState::InGroup {
        if input.group == Group::Go { out = append_rows(out, &input.legacy, Section::Legacy); }
    } else {
        out = append_rows(out, &input.sets, Section::Set);
        out = append_rows(out, &input.legacy, Section::Legacy);
        out = append_rows(out, &input.sessions, Section::Session);
    }
    out
}

pub fn first_select(back: &[bool], query: bool, state: PState) -> Sel {
    for (i, &item) in back.iter().enumerate() {
        if !item {
            if query || state != PState::Top { return Sel::At(i); }
            return Sel::At(0);
        }
    }
    if !query && !back.is_empty() { return Sel::At(0); }
    Sel::Nothing
}

pub fn key_move(active: Option<usize>, length: usize, down: bool) -> Sel {
    if length == 0 { return Sel::Nothing; }
    if let Some(at) = active {
        if down {
            if at < length - 1 { return Sel::At(at + 1); }
            return Sel::At(length - 1);
        }
        if at > 0 { return Sel::At(at - 1); }
    }
    Sel::At(0)
}
