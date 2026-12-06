fn comes_before(created: &[String], ids: &[String], a: i64, b: i64) -> bool {
    let by_created = created[a as usize].as_bytes().cmp(created[b as usize].as_bytes());
    if by_created != std::cmp::Ordering::Equal {
        return by_created == std::cmp::Ordering::Less;
    }
    let by_id = ids[a as usize].as_bytes().cmp(ids[b as usize].as_bytes());
    if by_id != std::cmp::Ordering::Equal {
        return by_id == std::cmp::Ordering::Less;
    }
    return a < b;
}

pub fn candidate_order(created: &[String], ids: &[String]) -> Vec<i64> {
    let n = ids.len();
    let mut out = Vec::with_capacity(n);
    let mut at = 0usize;
    while at < n {
        out.push(at as i64);
        at = at + 1;
    }
    at = 0;
    while at < n {
        let mut best = at;
        let mut scan = at + 1;
        while scan < n {
            if comes_before(created, ids, out[scan], out[best]) {
                best = scan;
            }
            scan = scan + 1;
        }
        let best_index = best as i64;
        let at_index = at as i64;
        let picked = out[best_index as usize];
        let displaced = out[at_index as usize];
        out[best_index as usize] = displaced;
        out[at_index as usize] = picked;
        at = at + 1;
    }
    return out;
}

pub fn folder_pick(paths: &[String], project_path: &str) -> i64 {
    let n = paths.len();
    let mut at = 0usize;
    while at < n {
        if paths[at] == project_path {
            return at as i64;
        }
        at = at + 1;
    }
    return -1;
}

pub fn candidate_flags(order: &[i64], folder_idx: &[i64], any_within: &[i64]) -> Vec<i64> {
    let n = order.len();
    let projects = folder_idx.len() as i64;
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < n {
        let project = order[at];
        if 0 <= project && project < projects
            && folder_idx[project as usize] >= 0 && any_within[project as usize] == 1 {
            out.push(project);
        }
        at = at + 1;
    }
    return out;
}
