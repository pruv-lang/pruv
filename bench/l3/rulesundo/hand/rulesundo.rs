use std::collections::HashMap;

pub fn has_path_of(has_target_ref: bool, target_ref_empty: bool, has_record_path: bool) -> bool {
    if has_target_ref { return !target_ref_empty; }
    return has_record_path;
}
pub fn before_revision(has_before_obj: bool, has_revision: bool, revision: i64) -> i64 {
    if has_before_obj && has_revision { return revision; }
    return 0;
}
pub fn has_bom(bytes: &[u8]) -> bool {
    return bytes.len() >= 3 && bytes[0] == 239 && bytes[1] == 187 && bytes[2] == 191;
}
pub fn is_replace_link(action: &str) -> bool {
    return action == "replace-link";
}
pub fn judge_file(has_path: bool, has_bytes: bool, existed: bool, is_after: bool, has_after: bool,
                  is_before: bool, undoing: bool, has_before: bool, outside_same: bool, decode_failed: bool) -> i64 {
    if !has_path { return 1; }
    if !has_bytes {
        if existed { return 3; }
        return 2;
    }
    if has_after && is_after { return 0; }
    if undoing && has_before {
        if outside_same && !decode_failed { return 0; }
        return 3;
    }
    if is_before { return 2; }
    return 3;
}
pub fn judge_common(has_after_rev: bool, revision: i64, after_rev: i64, undoing: bool, before_rev: i64) -> i64 {
    if has_after_rev && revision == after_rev { return 0; }
    if undoing {
        if has_after_rev && revision == after_rev + 1 { return 0; }
        return 4;
    }
    if revision == before_rev { return 2; }
    return 4;
}
pub fn restore_action(has_path: bool, has_bytes: bool, existed: bool, is_after: bool, has_before: bool) -> i64 {
    if !has_path { return 1; }
    if !has_bytes {
        if existed { return 3; }
        return 2;
    }
    if !is_after { return 3; }
    if existed {
        if !has_before { return 1; }
        return 5;
    }
    return 6;
}
pub fn write_code(conflict: bool, threw: bool) -> i64 {
    if threw { return 1; }
    if conflict { return 3; }
    return 0;
}
pub fn s1_write_code(conflict: bool, threw: bool) -> i64 {
    if conflict || threw { return 3; }
    return 0;
}
pub fn staged_check(has_path: bool, has_before: bool, has_bytes: bool, is_after: bool, undoing: bool,
                    outside_same: bool, decode_failed: bool) -> i64 {
    if !has_path || !has_before { return 1; }
    if !has_bytes { return 3; }
    if !is_after && !(undoing && outside_same) { return 3; }
    if decode_failed { return 3; }
    if !is_after { return 7; }
    return 0;
}
pub fn already_saved(has_after_rev: bool, revision: i64, after_rev: i64) -> bool {
    return has_after_rev && revision == after_rev + 1;
}
pub fn saved_after_throw(has_after_rev: bool, revision: i64, after_rev: i64) -> bool {
    if has_after_rev { return revision == after_rev + 1; }
    return revision == -1;
}
pub fn s3_check(has_bytes: bool, decode_failed: bool, same: bool) -> i64 {
    if !has_bytes { return 3; }
    if decode_failed { return 1; }
    if !same { return 3; }
    return 5;
}
pub fn consent_targets(engines: &Vec<String>, target_engines: &Vec<String>, has_real_path: &[bool],
                       is_absolute: &[bool], real_paths: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < target_engines.len() && out.len() < 8 {
        let mut e: usize = 0;
        while e < engines.len() && engines[e] != target_engines[i] {
            e = e + 1;
        }
        if e < engines.len() && has_real_path[i] && is_absolute[i] {
            let mut j: usize = 0;
            while j < out.len() && real_paths[out[j] as usize] != real_paths[i] {
                j = j + 1;
            }
            if j == out.len() { out.push(i as i64); }
        }
        i = i + 1;
    }
    return out;
}

fn start(ends: &[i64], i: usize) -> usize {
    if i == 0 { return 0; }
    return ends[i - 1] as usize;
}

fn file_index(seqs: &[i64], kinds: &[i64]) -> HashMap<i64, i64> {
    let mut files = HashMap::new();
    let mut i: usize = 0;
    while i < seqs.len() {
        if kinds[i] == 0 { files.insert(seqs[i], i as i64); }
        i = i + 1;
    }
    return files;
}

pub fn propagate(seqs: &[i64], kinds: &[i64], codes: &[i64], pair_seqs: &[i64], pair_ends: &[i64],
                 src_seqs: &[i64], src_ends: &[i64], has_after: &[bool]) -> Vec<i64> {
    let n = seqs.len();
    let files = file_index(seqs, kinds);
    let mut verdicts = codes.to_vec();
    let mut i: usize = 0;
    while i < n {
        if kinds[i] == 0 {
            let lo = start(pair_ends, i);
            let hi = pair_ends[i] as usize;
            let mut bad = verdicts[i];
            let mut j = lo;
            while j < hi && bad == 0 {
                if let Some(&index) = files.get(&pair_seqs[j]) {
                    bad = verdicts[index as usize];
                }
                j = j + 1;
            }
            if bad != 0 {
                if verdicts[i] == 0 { verdicts[i] = bad; }
                j = lo;
                while j < hi {
                    if let Some(&index) = files.get(&pair_seqs[j]) {
                        let k = index as usize;
                        if verdicts[k] == 0 { verdicts[k] = bad; }
                    }
                    j = j + 1;
                }
            }
        }
        i = i + 1;
    }
    i = 0;
    while i < n {
        if kinds[i] == 1 {
            let mut j = start(src_ends, i);
            while j < src_ends[i] as usize {
                if let Some(&index) = files.get(&src_seqs[j]) {
                    let k = index as usize;
                    let code = verdicts[k];
                    if code != 0 && has_after[k] && verdicts[i] == 0 { verdicts[i] = code; }
                }
                j = j + 1;
            }
        }
        i = i + 1;
    }
    i = 0;
    while i < n {
        let code = verdicts[i];
        if kinds[i] == 1 && code != 0 {
            let mut j = start(src_ends, i);
            while j < src_ends[i] as usize {
                if let Some(&index) = files.get(&src_seqs[j]) {
                    let k = index as usize;
                    if verdicts[k] == 0 { verdicts[k] = code; }
                }
                j = j + 1;
            }
        }
        i = i + 1;
    }
    let mut out = Vec::new();
    i = 0;
    while i < n {
        out.push(verdicts[i]);
        i = i + 1;
    }
    return out;
}

fn sift(seqs: &[i64], order: &mut [i64], start_at: usize, end: usize) {
    let mut root = start_at;
    while root < end / 2 {
        let mut child = root * 2 + 1;
        if child + 1 < end && seqs[order[child + 1] as usize] < seqs[order[child] as usize] {
            child = child + 1;
        }
        if seqs[order[root] as usize] <= seqs[order[child] as usize] { return; }
        let saved = order[root];
        order[root] = order[child];
        order[child] = saved;
        root = child;
    }
}

fn descending(seqs: &[i64]) -> Vec<i64> {
    let n = seqs.len();
    let mut order = vec![0; n];
    let mut i: usize = 0;
    while i < n {
        order[i] = i as i64;
        i = i + 1;
    }
    i = n / 2;
    while i > 0 {
        i = i - 1;
        sift(seqs, &mut order, i, n);
    }
    i = n;
    while i > 1 {
        i = i - 1;
        let saved = order[i];
        order[i] = order[0];
        order[0] = saved;
        sift(seqs, &mut order, 0, i);
    }
    return order;
}

fn append_unit(out: &mut Vec<i64>, kind: i64, n_link: i64, members: &Vec<i64>) {
    out.push(kind);
    out.push(n_link);
    out.push(members.len() as i64);
    let mut j: usize = 0;
    while j < members.len() {
        out.push(members[j]);
        j = j + 1;
    }
}

pub fn undo_order(seqs: &[i64], kinds: &[i64], pair_seqs: &[i64], pair_ends: &[i64],
                  src_seqs: &[i64], src_ends: &[i64], link: &[bool]) -> Vec<i64> {
    let n = seqs.len();
    let files = file_index(seqs, kinds);
    let order = descending(seqs);
    let mut handled = vec![false; n];
    let mut out = Vec::new();
    let mut at: usize = 0;
    while at < n {
        let i = order[at] as usize;
        if kinds[i] == 1 {
            let mut members = Vec::new();
            members.push(i as i64);
            let mut j = start(src_ends, i);
            while j < src_ends[i] as usize {
                if let Some(&index) = files.get(&src_seqs[j]) {
                    handled[index as usize] = true;
                    members.push(index);
                }
                j = j + 1;
            }
            append_unit(&mut out, 0, 0, &members);
        }
        at = at + 1;
    }
    at = 0;
    while at < n {
        let i = order[at] as usize;
        if kinds[i] == 0 && !handled[i] {
            let mut group = Vec::new();
            group.push(i as i64);
            let mut j = start(pair_ends, i);
            while j < pair_ends[i] as usize {
                if let Some(&index) = files.get(&pair_seqs[j]) {
                    if !handled[index as usize] { group.push(index); }
                }
                j = j + 1;
            }
            if group.len() == 1 {
                handled[i] = true;
                append_unit(&mut out, 1, 0, &group);
            } else {
                let mut members = Vec::new();
                j = 0;
                while j < group.len() {
                    let index = group[j];
                    let k = index as usize;
                    if link[k] {
                        handled[k] = true;
                        members.push(index);
                    }
                    j = j + 1;
                }
                let n_link = members.len() as i64;
                j = 0;
                while j < group.len() {
                    let index = group[j];
                    let k = index as usize;
                    if !handled[k] {
                        handled[k] = true;
                        members.push(index);
                    }
                    j = j + 1;
                }
                append_unit(&mut out, 2, n_link, &members);
            }
        }
        at = at + 1;
    }
    return out;
}
