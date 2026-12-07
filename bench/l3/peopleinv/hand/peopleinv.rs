#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role { Editor, Viewer }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InviteState { Open, Used, Expired, Revoked }
pub enum Remain { Expired, Days(i64), Hours(i64), Minutes(i64) }
pub enum Devices { Plain(i64), Limited(i64, i64) }
pub enum ReachKind { Off, NoWebOrigin, Failed, Partial, Reachable }
pub enum DrawKind { Checking, Created, CreatedBlocked, Blocked, FormWarn, Form }

pub struct Access { pub project_id: String, pub role: Role }
pub struct Person {
    pub id: String,
    pub name: String,
    pub removed: bool,
    pub here: bool,
    pub access: Vec<Access>,
    pub device_ids: Vec<String>,
}
pub struct Invite {
    pub id: String,
    pub person_id: String,
    pub has_role: bool,
    pub role: Role,
    pub name: String,
    pub project_id: Option<String>,
    pub state: InviteState,
}

fn copy_text(s: &str) -> String {
    s.to_string()
}

pub fn remaining(left_ms: i64) -> Remain {
    if left_ms <= 0 { return Remain::Expired; }
    let hours = left_ms / 3_600_000;
    if hours >= 48 { return Remain::Days(1 + (left_ms - 1) / 86_400_000); }
    if hours >= 1 { return Remain::Hours(hours); }
    Remain::Minutes(1 + (left_ms - 1) / 60_000)
}

pub fn identity_text(email: &Option<String>, tail: &str) -> String {
    email.clone().unwrap_or_else(|| {
        let mut out = String::with_capacity(3 + tail.len());
        out.push_str("…");
        out.push_str(tail);
        out
    })
}

fn has_editor(access: &[Access]) -> bool {
    access.iter().any(|item| item.role == Role::Editor)
}

pub fn device_count(has_limits: bool, access: &[Access], count: i64, editor_max: i64, viewer_max: i64) -> Devices {
    if !has_limits { return Devices::Plain(count); }
    let limit = if has_editor(access) { editor_max } else { viewer_max };
    if limit == 0 { Devices::Plain(count) } else { Devices::Limited(count, limit) }
}

fn person_has_project(person: &Person, project: &str) -> bool {
    person.access.iter().any(|item| item.project_id == project)
}

pub fn visible_people(people: &[Person]) -> Vec<String> {
    let mut ids = Vec::with_capacity(people.len());
    for person in people {
        if !person.removed { ids.push(person.id.clone()); }
    }
    ids
}

pub fn here_people(people: &[Person], project: &str) -> Vec<String> {
    let mut ids = Vec::with_capacity(people.len());
    for person in people {
        if !person.removed && person_has_project(person, project) { ids.push(person.id.clone()); }
    }
    ids
}

pub fn project_invites(invites: &[Invite], project: &str) -> Vec<String> {
    let mut ids = Vec::with_capacity(invites.len());
    for invite in invites {
        if invite.project_id.as_deref() == Some(project) { ids.push(invite.id.clone()); }
    }
    ids
}

pub fn reach(on: bool, blocked: bool, web_origins: &[String], reachable: &[String], failures: &[String]) -> ReachKind {
    if !on || blocked { return ReachKind::Off; }
    if web_origins.is_empty() { return ReachKind::NoWebOrigin; }
    if reachable.is_empty() {
        return if failures.is_empty() { ReachKind::NoWebOrigin } else { ReachKind::Failed };
    }
    if failures.is_empty() { ReachKind::Reachable } else { ReachKind::Partial }
}

pub fn listen_failures(on: bool, ts_wanted: bool, ts_enabled: bool, ts_text: &Option<String>,
    cf_wanted: bool, cf_enabled: bool, cf_text: &Option<String>) -> Vec<String> {
    let mut out = Vec::new();
    if on {
        if ts_wanted && ts_enabled {
            if let Some(text) = ts_text { out.push(text.clone()); }
        }
        if cf_wanted && cf_enabled {
            if let Some(text) = cf_text { out.push(text.clone()); }
        }
    }
    out
}

pub fn enable_notice(failures: &[String], title: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(failures.len() + 1);
    if failures.is_empty() { return out; }
    out.push(title.to_owned());
    for failure in failures { out.push(failure.clone()); }
    out
}

pub fn problem_text(blocked: bool, blocked_text: &str, problem: &Option<String>) -> Option<String> {
    if blocked { Some(blocked_text.to_owned()) } else { problem.clone() }
}

pub fn candidates(people: &[Person], project: &str) -> Vec<String> {
    let mut ids = Vec::with_capacity(people.len());
    for person in people {
        if !person.removed && !person_has_project(person, project) { ids.push(person.id.clone()); }
    }
    ids
}

pub fn who_reset(who: &str, candidate_ids: &[String], new_person: &str) -> String {
    if who == new_person || candidate_ids.iter().any(|id| id == who) {
        who.to_owned()
    } else {
        new_person.to_owned()
    }
}

fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 {
        return 2;
    }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

pub fn create_disabled(busy: bool, who_is_new: bool, name: &str) -> bool {
    if busy { return true; }
    if !who_is_new { return false; }
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let width = space_at(bytes, i, bytes.len());
        if width == 0 { return false; }
        i += width;
    }
    true
}

fn nonempty_name(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_owned())
}

pub fn device_names(device_ids: &[String], known_ids: &[String], known_names: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(device_ids.len());
    for id in device_ids {
        if let Some(index) = known_ids.iter().position(|known| known == id) {
            if let Some(name) = nonempty_name(&known_names[index]) { out.push(name); }
        }
    }
    out
}

pub fn open_device_invites(invites: &[Invite], person_id: &str) -> Vec<String> {
    let mut ids = Vec::with_capacity(invites.len());
    for invite in invites {
        if invite.person_id == person_id && invite.project_id.is_none() && invite.state == InviteState::Open { ids.push(invite.id.clone()); }
    }
    ids
}

pub fn device_draw(has_status: bool, created: bool, blocked: bool, warn: bool) -> DrawKind {
    if !has_status { return DrawKind::Checking; }
    if created { return if blocked { DrawKind::CreatedBlocked } else { DrawKind::Created }; }
    if blocked { return DrawKind::Blocked; }
    if warn { DrawKind::FormWarn } else { DrawKind::Form }
}
