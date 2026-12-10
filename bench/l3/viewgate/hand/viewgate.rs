// Hand Rust form of root.pruv, function by function (Lair dc75b4738). Enum params are taken by value.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Permission { Full, ViewOnly }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase { Connecting, Connected, Reconnecting, Revoked, VersionMismatch, Failed }
#[derive(Clone, Copy)]
pub struct Gate { pub permission: Option<Permission>, pub phase: Phase }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Block { Revoked, Checking, Disconnected, ViewOnly }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role { Editor, Viewer }
pub struct Access { pub project_id: String, pub role: Role }
pub struct Project { pub id: String, pub path: String }

pub fn guest_may_change(state: Option<Gate>) -> bool {
    match state {
        None => false,
        Some(g) => g.permission == Some(Permission::Full) && g.phase == Phase::Connected,
    }
}

pub fn block_reason(state: Option<Gate>) -> Option<Block> {
    if guest_may_change(state) { return None; }
    match state {
        None => Some(Block::Checking),
        Some(g) => {
            if g.phase == Phase::Revoked { return Some(Block::Revoked); }
            if g.permission == None { return Some(Block::Checking); }
            if g.phase != Phase::Connected { return Some(Block::Disconnected); }
            Some(Block::ViewOnly)
        }
    }
}

pub fn guest_connected(remote: bool, state: Option<Gate>) -> bool {
    if !remote { return true; }
    match state {
        None => false,
        Some(g) => g.phase == Phase::Connected,
    }
}

pub fn guest_linked(remote: bool, state: Option<Gate>) -> bool {
    if !guest_connected(remote, state) { return false; }
    if !remote { return true; }
    match state {
        None => false,
        Some(g) => g.permission != None,
    }
}

pub fn input_open(remote: bool, state: Option<Gate>) -> bool {
    !remote || guest_may_change(state)
}

pub fn input_block_reason(remote: bool, state: Option<Gate>) -> Option<Block> {
    if remote { return block_reason(state); }
    None
}

pub fn participant_mode(has_participant: bool, snapshot: bool) -> bool {
    has_participant || snapshot
}

fn find_access(access: &[Access], id: &str) -> Option<usize> {
    let n = access.len();
    let mut i = 0;
    while i < n {
        let e = &access[i];
        if e.project_id == id { return Some(i); }
        i += 1;
    }
    None
}

pub fn participant_role(project_id: &str, access: &[Access]) -> Option<Role> {
    if project_id.is_empty() { return None; }
    match find_access(access, project_id) {
        None => None,
        Some(i) => {
            let e = &access[i];
            Some(e.role)
        }
    }
}

pub fn project_editable(remote: bool, state: Option<Gate>, has_participant: bool, snapshot: bool,
                        project_id: &str, access: &[Access]) -> bool {
    if !participant_mode(has_participant, snapshot) { return input_open(remote, state); }
    if !guest_connected(true, state) { return false; }
    participant_role(project_id, access) == Some(Role::Editor)
}

pub fn folder_editable(remote: bool, state: Option<Gate>, has_participant: bool, snapshot: bool, folder: &str,
                       projects: &[Project], access: &[Access]) -> bool {
    if !participant_mode(has_participant, snapshot) { return true; }
    let n = projects.len();
    let mut i = 0;
    while i < n {
        let p = &projects[i];
        if p.path == folder {
            let id: &str = &p.id;
            return project_editable(remote, state, has_participant, snapshot, id, access);
        }
        i += 1;
    }
    project_editable(remote, state, has_participant, snapshot, "", access)
}

pub fn host_features_known(local: bool, known: &Option<Vec<String>>) -> bool {
    if local { return true; }
    match known {
        None => false,
        Some(_) => true,
    }
}

pub fn host_supports(local: bool, name: &str, known: &Option<Vec<String>>) -> bool {
    if local { return true; }
    match known {
        None => false,
        Some(k) => {
            let n = k.len();
            let mut i = 0;
            while i < n {
                if k[i] == name { return true; }
                i += 1;
            }
            false
        }
    }
}

pub fn org_settings_allowed(web: bool, local: bool, has_participant: bool, snapshot: bool,
                            known: &Option<Vec<String>>) -> bool {
    if web { return false; }
    if participant_mode(has_participant, snapshot) { return false; }
    host_supports(local, "host-admin", known)
}
