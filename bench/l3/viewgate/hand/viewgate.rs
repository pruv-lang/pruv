pub fn guest_may_change(has: bool, perm: i64, phase: i64) -> bool {
    has && perm == 1 && phase == 1
}

pub fn block_reason(has: bool, perm: i64, phase: i64, input: bool) -> i64 {
    if guest_may_change(has, perm, phase) { return 0; }
    let mut action = 0;
    if !input { action = 1; }
    if has && phase == 3 { return 1 + action; }
    if !has || perm == 0 { return 3 + action; }
    if phase != 1 { return 5 + action; }
    7 + action
}

pub fn guest_connected(remote: bool, has: bool, phase: i64) -> bool {
    !remote || (has && phase == 1)
}

pub fn guest_linked(remote: bool, has: bool, perm: i64, phase: i64) -> bool {
    guest_connected(remote, has, phase) && (!remote || (has && perm != 0))
}

pub fn input_open(remote: bool, has: bool, perm: i64, phase: i64) -> bool {
    !remote || guest_may_change(has, perm, phase)
}

pub fn input_block_reason(remote: bool, has: bool, perm: i64, phase: i64, input: bool) -> i64 {
    if remote { return block_reason(has, perm, phase, input); }
    0
}

pub fn participant_mode(has_participant: bool, snapshot: bool) -> bool {
    has_participant || snapshot
}

fn first_index(items: &[String], key: &str) -> usize {
    let mut i = 0;
    while i < items.len() {
        if items[i] == key { return i; }
        i += 1;
    }
    items.len()
}

pub fn participant_role(project_id: &str, ids: &[String], roles: &[i64]) -> i64 {
    if project_id.is_empty() { return 0; }
    let i = first_index(ids, project_id);
    if i < ids.len() { return roles[i]; }
    0
}

pub fn project_editable(remote: bool, has: bool, perm: i64, phase: i64, has_participant: bool,
                        snapshot: bool, project_id: &str, ids: &[String], roles: &[i64]) -> bool {
    if !participant_mode(has_participant, snapshot) {
        return input_open(remote, has, perm, phase);
    }
    has && phase == 1 && participant_role(project_id, ids, roles) == 1
}

pub fn folder_editable(remote: bool, has: bool, perm: i64, phase: i64, has_participant: bool,
                       snapshot: bool, folder: &str, paths: &[String], pids: &[String],
                       ids: &[String], roles: &[i64]) -> bool {
    if !participant_mode(has_participant, snapshot) { return true; }
    let i = first_index(paths, folder);
    if i < paths.len() {
        return project_editable(remote, has, perm, phase, has_participant, snapshot, &pids[i], ids, roles);
    }
    project_editable(remote, has, perm, phase, has_participant, snapshot, "", ids, roles)
}

pub fn host_features_known(local: bool, has_known: bool) -> bool {
    local || has_known
}

pub fn host_supports(local: bool, name: &str, known: &[String]) -> bool {
    local || first_index(known, name) < known.len()
}

pub fn org_settings_allowed(web: bool, local: bool, has_participant: bool, snapshot: bool,
                            known: &[String]) -> bool {
    !web && !participant_mode(has_participant, snapshot) && host_supports(local, "host-admin", known)
}
