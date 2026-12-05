use std::collections::HashSet;

pub fn inside_folder(path: &str, folder: &str, win32: bool) -> bool {
    if path == folder { return true; }
    let p = path.as_bytes();
    let f = folder.as_bytes();
    if p.len() <= f.len() { return false; }
    let mut sep = b'/';
    if win32 && (f.is_empty() || f[0] != b'/') { sep = b'\\'; }
    let mut i = 0;
    while i < f.len() {
        if p[i] != f[i] { return false; }
        i += 1;
    }
    if !f.is_empty() && f[f.len() - 1] == sep { return true; }
    p[i] == sep
}

pub fn deepest_project(path: &str, project_paths: &[String], win32: bool) -> i64 {
    if path.is_empty() { return -1; }
    let mut best = -1;
    let mut longest = 0;
    for (i, folder) in project_paths.iter().enumerate() {
        if inside_folder(path, folder, win32) && (best < 0 || folder.len() > longest) {
            best = i as i64;
            longest = folder.len();
        }
    }
    best
}

fn find_id(id: &str, ids: &[String]) -> i64 {
    for (i, entry) in ids.iter().enumerate() {
        if entry == id { return i as i64; }
    }
    -1
}

pub fn home_project(project_id: &str, project_path: &str, worktree_id: &str, source_root: &str,
    project_ids: &[String], project_paths: &[String], worktree_ids: &[String],
    worktree_project_ids: &[String], worktree_source_roots: &[String], host_knows: bool, win32: bool,
) -> i64 {
    if project_ids.len() != project_paths.len() || worktree_ids.len() != worktree_project_ids.len()
        || worktree_ids.len() != worktree_source_roots.len() { return -1; }
    if host_knows {
        if project_id.is_empty() { return -1; }
        return find_id(project_id, project_ids);
    }
    if !worktree_id.is_empty() {
        let record = find_id(worktree_id, worktree_ids);
        if record >= 0 {
            let linked = &worktree_project_ids[record as usize];
            if !linked.is_empty() {
                let at = find_id(linked, project_ids);
                if at >= 0 { return at; }
            }
            let recorded = &worktree_source_roots[record as usize];
            if !recorded.is_empty() { return deepest_project(recorded, project_paths, win32); }
        }
        return deepest_project(source_root, project_paths, win32);
    }
    deepest_project(project_path, project_paths, win32)
}

fn fav_fold_key() -> &'static str { "__fav__" }
fn unfiled_fold_key() -> &'static str { "__unfiled__" }
fn group_prefix() -> &'static str { "project-group:" }

pub fn fold_key(group_id: &str) -> String {
    let mut key = String::from(group_prefix());
    key.push_str(group_id);
    key
}

pub fn group_id_of_key(key: &str) -> i64 {
    if key.starts_with(group_prefix()) { 14 } else { -1 }
}

pub fn is_virtual_fold_key(key: &str) -> bool {
    key == fav_fold_key() || key == unfiled_fold_key()
}

fn pack<const N: usize>(columns: [Vec<i64>; N], dates: Option<bool>) -> Vec<i64> {
    let mut out = Vec::new();
    for column in &columns { out.push(column.len() as i64); }
    if let Some(dates) = dates { out.push(i64::from(dates)); }
    for column in &columns {
        for &value in column { out.push(value); }
    }
    out
}

fn id_set(ids: &[String]) -> HashSet<&str> {
    let mut set = HashSet::new();
    for id in ids { set.insert(id.as_str()); }
    set
}

pub fn session_list_model(pinned: &[bool], folder_ids_of: &[String], all_folder_ids_of: &[String],
    folder_ids: &[String], scoped: bool,
) -> Vec<i64> {
    let mut favorites = Vec::new();
    let mut shown_folders = Vec::new();
    let mut members = Vec::new();
    let mut member_ends = Vec::new();
    let mut unfiled = Vec::new();
    if pinned.len() != folder_ids_of.len() { return pack([favorites, shown_folders, members, member_ends, unfiled], Some(false)); }
    let unfiled_as_dates = folder_ids.is_empty();
    for (i, &star) in pinned.iter().enumerate() {
        if star { favorites.push(i as i64); }
    }
    let ids = id_set(folder_ids);
    for (f, folder) in folder_ids.iter().enumerate() {
        let start = members.len();
        if !folder.is_empty() {
            for (i, id) in folder_ids_of.iter().enumerate() {
                if !pinned[i] && id == folder { members.push(i as i64); }
            }
            if scoped && members.len() == start && find_id(folder, all_folder_ids_of) >= 0 {
                continue;
            }
        }
        shown_folders.push(f as i64);
        member_ends.push(members.len() as i64);
    }
    for (i, id) in folder_ids_of.iter().enumerate() {
        if !pinned[i] && (id.is_empty() || !ids.contains(id.as_str())) {
            unfiled.push(i as i64);
        }
    }
    pack([favorites, shown_folders, members, member_ends, unfiled], Some(unfiled_as_dates))
}

pub fn session_fold_groups(n_favorites: i64, shown_folders: &[i64], unfiled_as_dates: bool,
    n_unfiled: i64,
) -> Vec<i64> {
    let mut out = Vec::new();
    if n_favorites > 0 { out.push(0); out.push(-1); }
    for &folder in shown_folders { out.push(1); out.push(folder); }
    if !unfiled_as_dates && n_unfiled > 0 { out.push(2); out.push(-1); }
    out
}

fn group_code(has_group: bool, known: bool) -> i64 {
    if has_group && known { return 1; }
    0
}

fn effective_is(id: &str, known: &HashSet<&str>, group: &str) -> bool {
    if group_code(!id.is_empty(), known.contains(id)) == 1 { return id == group; }
    "none" == group
}

pub fn project_list_model(project_group_ids: &[String], group_ids: &[String],
    known_group_ids: &[String], matches: &[bool], active: bool,
) -> Vec<i64> {
    let mut shown_groups = Vec::new();
    let mut members = Vec::new();
    let mut member_ends = Vec::new();
    let mut shown = Vec::new();
    let mut shown_ends = Vec::new();
    let mut loose = Vec::new();
    if project_group_ids.len() != matches.len() { return pack([shown_groups, members, member_ends, shown, shown_ends, loose], None); }
    if project_group_ids.is_empty() || group_ids.is_empty() {
        for (i, &hit) in matches.iter().enumerate() {
            if hit { loose.push(i as i64); }
        }
        return pack([shown_groups, members, member_ends, shown, shown_ends, loose], None);
    }
    let known = id_set(known_group_ids);
    for (g, group) in group_ids.iter().enumerate() {
        let start = members.len();
        let shown_start = shown.len();
        for (i, id) in project_group_ids.iter().enumerate() {
            if effective_is(id, &known, group) { members.push(i as i64); }
        }
        for &i in &members[start..] {
            if matches[i as usize] { shown.push(i); }
        }
        if active && shown.len() == shown_start {
            members.truncate(start);
        } else {
            shown_groups.push(g as i64);
            member_ends.push(members.len() as i64);
            shown_ends.push(shown.len() as i64);
        }
    }
    for (i, id) in project_group_ids.iter().enumerate() {
        if effective_is(id, &known, "none") && matches[i] { loose.push(i as i64); }
    }
    pack([shown_groups, members, member_ends, shown, shown_ends, loose], None)
}
