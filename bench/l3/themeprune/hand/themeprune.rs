use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
pub enum TargetKind {
    Set,
    Session,
}

pub struct TargetItem {
    pub host: String,
    pub kind: TargetKind,
    pub id: String,
    pub has_image: bool,
}

pub enum Received {
    Stale,
    Keep(Vec<usize>),
}

impl TargetKind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Set => "set:",
            Self::Session => "session:",
        }
    }
}

pub fn target_key(kind: TargetKind, id: &str) -> String {
    let mut key = String::from(kind.prefix());
    key.push_str(id);
    key
}

pub fn has_background(id: Option<&str>, has_image: bool) -> bool {
    id.is_some_and(|value| !value.is_empty()) && has_image
}

pub fn receive(revision: i64, kept: i64, items: &[TargetItem], host: &str) -> Received {
    if revision < kept {
        return Received::Stale;
    }
    if host.is_empty() {
        return Received::Keep(Vec::new());
    }
    let eligible = |item: &&TargetItem| {
        item.has_image && item.host == host && item.id.len() <= 549_755_813_880
    };
    let mut last = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        if eligible(&item) {
            last.insert(target_key(item.kind, &item.id), i);
        }
    }
    let mut seen = HashSet::new();
    let mut indices = Vec::new();
    for item in items.iter().filter(eligible) {
        let key = target_key(item.kind, &item.id);
        if let Some(&index) = last.get(&key) {
            if seen.insert(key) {
                indices.push(index);
            }
        }
    }
    Received::Keep(indices)
}

pub fn ids_of(keys: &[String], kind: TargetKind) -> Vec<String> {
    let prefix = kind.prefix().as_bytes();
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for key in keys {
        if key.as_bytes().starts_with(prefix) {
            let id = &key[prefix.len()..];
            if seen.insert(id) {
                ids.push(id.to_owned());
            }
        }
    }
    ids
}

fn difference(candidates: &[String], mut present: HashSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for id in candidates {
        if present.insert(id.clone()) {
            out.push(id.clone());
        }
    }
    out
}

pub fn gone(candidates: &[String], live: &[String]) -> Vec<String> {
    difference(candidates, live.iter().cloned().collect())
}

pub fn gone_sets(candidates: &[String], confirmed: &[String], listed: &[String]) -> Vec<String> {
    if confirmed.is_empty() {
        return Vec::new();
    }
    difference(candidates, confirmed.iter().chain(listed).cloned().collect())
}
