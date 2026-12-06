use std::collections::HashSet;

pub fn phone_engine_keep(enabled: bool, has_install: bool) -> bool {
    enabled || has_install
}

pub fn row_keep(temporary: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    for (i, &flag) in temporary.iter().enumerate() {
        if flag == 0 {
            out.push(i as i64);
        }
    }
    out
}

pub fn gate_code(has_list: bool, hidden_selected: bool) -> i64 {
    let mut code = 0;
    if has_list {
        code += 1;
    }
    if hidden_selected {
        code += 2;
    }
    code
}

pub fn first_request_hidden(is_temporary: bool) -> bool {
    is_temporary
}

pub fn temp_only_paths(shared: &[String], temp_paths: &[String]) -> Vec<i64> {
    let mut excluded: HashSet<&str> = HashSet::new();
    for key in shared {
        excluded.insert(key.as_str());
    }
    let mut out = Vec::new();
    for (i, item) in temp_paths.iter().enumerate() {
        if shared.is_empty() || !excluded.contains(item.as_str()) {
            out.push(i as i64);
        }
    }
    out
}

pub fn status_keep(paths: &[String], temp_only: &[String]) -> Vec<i64> {
    let mut excluded: HashSet<&str> = HashSet::new();
    for key in temp_only {
        excluded.insert(key.as_str());
    }
    let mut out = Vec::new();
    for (i, item) in paths.iter().enumerate() {
        if temp_only.is_empty() || !excluded.contains(item.as_str()) {
            out.push(i as i64);
        }
    }
    out
}

pub fn attention_keep(items: &[String], hidden: &[String]) -> Vec<i64> {
    let mut excluded: HashSet<&str> = HashSet::new();
    for key in hidden {
        excluded.insert(key.as_str());
    }
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if hidden.is_empty() || !excluded.contains(item.as_str()) {
            out.push(i as i64);
        }
    }
    out
}

pub fn strip_sandbox(has_commands: bool) -> bool {
    has_commands
}
