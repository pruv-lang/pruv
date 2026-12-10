// LMAP-ACA hand Rust: the remote result filters of Lair dc75b4738 src/backend/remote-result.ts.
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate { Skip, ListOnly, SelectionOnly, Both }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sandbox { Absent, Plain, Commands }

pub fn phone_engine_keep(enabled: bool, has_install: bool) -> bool {
    enabled || has_install
}

pub fn row_keep(temporary: &[bool]) -> Vec<usize> {
    let n = temporary.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let t = temporary[i];
        if !t {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn gate(has_list: bool, hidden_selected: bool) -> Gate {
    if has_list {
        if hidden_selected {
            return Gate::Both;
        }
        return Gate::ListOnly;
    }
    if hidden_selected {
        return Gate::SelectionOnly;
    }
    Gate::Skip
}

pub fn first_request_hidden(is_temporary: bool) -> bool {
    is_temporary
}

pub fn temp_only_paths(shared: &[String], temp_paths: &[String]) -> Vec<usize> {
    let mut excluded: HashSet<&str> = HashSet::new();
    let m = shared.len();
    let mut j = 0;
    while j < m {
        excluded.insert(&shared[j]);
        j += 1;
    }
    let n = temp_paths.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if m == 0 || !excluded.contains(temp_paths[i].as_str()) {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn status_keep(paths: &[String], temp_only: &[String]) -> Vec<usize> {
    let mut excluded: HashSet<&str> = HashSet::new();
    let m = temp_only.len();
    let mut j = 0;
    while j < m {
        excluded.insert(&temp_only[j]);
        j += 1;
    }
    let n = paths.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if m == 0 || !excluded.contains(paths[i].as_str()) {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn attention_keep(items: &[String], hidden: &[String]) -> Vec<usize> {
    let mut excluded: HashSet<&str> = HashSet::new();
    let m = hidden.len();
    let mut j = 0;
    while j < m {
        excluded.insert(&hidden[j]);
        j += 1;
    }
    let n = items.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if m == 0 || !excluded.contains(items[i].as_str()) {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn strip_sandbox(sandbox: Sandbox) -> bool {
    match sandbox {
        Sandbox::Commands => true,
        _ => false,
    }
}
