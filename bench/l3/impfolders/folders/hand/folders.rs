use std::collections::HashMap;

// relocations kept by commitMove (copied unchanged from bench/l3/relocate, LMAP-ED)
fn relocation_limit() -> i64 {
    20
}

// commitMove `[...relocations, record].slice(-20)`: the start index into the n old records + the new one (copied unchanged from bench/l3/relocate)
pub fn relocations_keep(n: i64) -> i64 {
    let total = n + 1;
    if total > relocation_limit() { total - relocation_limit() } else { 0 }
}

// importedByFolder (l20-28): one pass, no per-group spread copies. Result: m pairs (session index, group slot) in input order,
// then the g folder ids in first-appearance order, then g.
pub fn group_plan(is_lair: &[i64], folder_known: &[i64], folder_ids: &[i64]) -> Vec<i64> {
    let n = is_lair.len();
    let mut slots: HashMap<i64, i64> = HashMap::new();
    let mut ids: Vec<i64> = Vec::new();
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        if is_lair[i] != 0 && folder_known[i] != 0 {
            let id = folder_ids[i];
            let slot = match slots.get(&id) {
                Some(found) => *found,
                None => {
                    let slot = ids.len() as i64;
                    slots.insert(id, slot);
                    ids.push(id);
                    slot
                }
            };
            out.push(i as i64);
            out.push(slot);
        }
        i += 1;
    }
    let g = ids.len();
    let mut j: usize = 0;
    while j < g {
        out.push(ids[j]);
        j += 1;
    }
    out.push(g as i64);
    out
}

// inspectImportedFolders (l32-33): per group [conversations, atRoot]; slots / at_root are per included session in input order.
pub fn inspect_counts(slots: &[i64], at_root: &[i64], groups: i64) -> Vec<i64> {
    let n = slots.len();
    let g = groups as usize;
    let mut out: Vec<i64> = vec![0; 2 * g];
    let mut i: usize = 0;
    while i < n {
        let s = slots[i];
        if s >= 0 && s < groups {
            let at = 2 * (s as usize);
            out[at] += 1;
            if at_root[i] != 0 {
                out[at + 1] += 1;
            }
        }
        i += 1;
    }
    out
}

// l70-72 and the change path: 1 busy (active or preparing), 2 delegation run, 3 already that path, 4 change, 5 change + relocation record.
pub fn session_verdict(active_or_preparing: bool, delegating: bool, same_path: bool, used: bool) -> i64 {
    if active_or_preparing {
        return 1;
    }
    if delegating {
        return 2;
    }
    if same_path {
        return 3;
    }
    if used { 5 } else { 4 }
}

// l74: some turn created after the import. The host passes Date.parse in ms: an invalid import time is i64::MAX, an invalid turn time i64::MIN.
pub fn used_verdict(import_ms: i64, turn_ms: &[i64]) -> i64 {
    let n = turn_ms.len();
    let mut i: usize = 0;
    while i < n {
        if turn_ms[i] > import_ms {
            return 1;
        }
        i += 1;
    }
    0
}

// l65-68: the skipped rows in first-appearance order: [reason, count, reason, count, ...].
pub fn skip_rows(reasons: &[i64]) -> Vec<i64> {
    let n = reasons.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        let code = reasons[i];
        let mut at: usize = usize::MAX;
        let mut k: usize = 0;
        while k + 1 < out.len() {
            if out[k] == code {
                at = k;
                break;
            }
            k += 2;
        }
        if at != usize::MAX {
            out[at + 1] += 1;
        } else {
            out.push(code);
            out.push(1);
        }
        i += 1;
    }
    out
}

// l52-55: 1 repeated folder id, 2 no folder or no imported sessions, 0 go on.
pub fn item_verdict(repeated: bool, folder_known: bool, has_sessions: bool) -> i64 {
    if repeated {
        return 1;
    }
    if !folder_known || !has_sessions {
        return 2;
    }
    0
}

// l60-63: 0 nothing to commit, 1 commit only (a new project), 2 commit and linked (the folder path changed).
pub fn link_verdict(path_differs: bool, has_project: bool) -> i64 {
    if path_differs {
        return 2;
    }
    if has_project { 1 } else { 0 }
}
