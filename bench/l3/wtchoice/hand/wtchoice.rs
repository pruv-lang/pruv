pub struct KnownFolder {
    pub state: i64,
    pub lookup: bool,
}

pub struct NameRange {
    pub start: usize,
    pub end: usize,
}

pub struct Isolation {
    pub kind: i64,
    pub send_base: bool,
}

pub fn chat_folder_root(host_supports: bool, path: &str, root: &str, has_project: bool) -> bool {
    if !host_supports {
        return false;
    }
    return root.len() != 0 && path == root && !has_project;
}

pub fn place_for(is_root: bool, chosen_here: bool) -> i64 {
    return if is_root && chosen_here { 1 } else { 0 };
}

pub fn known_folder(has_snap: bool, path_empty: bool, memo: i64, refreshing: bool,
                    has_value: bool, age: i64) -> KnownFolder {
    if has_snap {
        return KnownFolder { state: 2, lookup: false };
    }
    if path_empty {
        return KnownFolder { state: 1, lookup: false };
    }
    if memo == 0 {
        return KnownFolder { state: 0, lookup: true };
    }
    if memo == 1 {
        return KnownFolder { state: 0, lookup: false };
    }
    return KnownFolder {
        state: if has_value { 2 } else { 1 },
        lookup: !refreshing && age > 10000,
    };
}

pub fn folder_kind(state: i64, missing: bool, worktree: bool, branch: &str, commit: &str) -> i64 {
    if state != 2 {
        return if state == 0 { 3 } else { 2 };
    }
    if missing || worktree {
        return 2;
    }
    return if branch.len() != 0 || commit.len() != 0 { 0 } else { 1 };
}

pub fn git_folder(kind: i64) -> bool {
    return kind == 0;
}

pub fn plain_folder(kind: i64) -> bool {
    return kind == 1;
}

pub fn folder_name(path: &str) -> NameRange {
    let bytes: &[u8] = path.as_bytes();
    let mut i: usize = bytes.len();
    let mut end: usize = i;
    while i > 0 {
        i = i - 1;
        let byte: u8 = bytes[i];
        if byte == b'/' || byte == b'\\' {
            if i + 1 < end {
                return NameRange { start: i + 1, end: end };
            }
            end = i;
        }
    }
    if end == 0 {
        return NameRange { start: 0, end: bytes.len() };
    }
    return NameRange { start: 0, end: end };
}

pub fn current_branch_source(state: i64, has_branch: bool, has_commit: bool) -> i64 {
    if state != 2 {
        return 2;
    }
    if has_branch {
        return 0;
    }
    return if has_commit { 1 } else { 2 };
}

pub fn place_choice(saved: i64, kind: i64) -> i64 {
    if saved == 1 && kind == 0 {
        return 1;
    }
    if saved == 2 && kind == 1 {
        return 2;
    }
    return 0;
}

pub fn base_stale(has_known: bool, loading: bool, age: i64) -> bool {
    return !loading && (!has_known || age > 10000);
}

pub fn base_fresh(has_known: bool, loading: bool, age: i64) -> bool {
    return has_known && !loading && age <= 10000;
}

pub fn base_choice_op(name: &str, current: &str) -> i64 {
    return if name == current { 0 } else { 1 };
}

pub fn isolation_for(is_root: bool, choice: i64, base_nonempty: bool, base_listed: bool) -> Isolation {
    if is_root {
        return Isolation { kind: 0, send_base: false };
    }
    if choice == 2 {
        return Isolation { kind: 1, send_base: false };
    }
    if choice != 1 {
        return Isolation { kind: 0, send_base: false };
    }
    return Isolation { kind: 2, send_base: base_nonempty && base_listed };
}
