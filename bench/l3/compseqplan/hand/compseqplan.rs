use std::collections::HashMap;

const LIMIT: i64 = 1_073_741_824;

fn own(id: &str) -> &str {
    id
}

pub fn migrate_plan(ok: &[bool], ids: &[String], texts: &[String]) -> Vec<i64> {
    let n = ids.len() as i64;
    assert!(n < LIMIT && ok.len() == ids.len() && texts.len() == ids.len());
    let mut seen: HashMap<&str, i64> = HashMap::new();
    let mut out = Vec::new();
    out.push(0);
    let mut i = 0;
    while i < n {
        if ok[i as usize] {
            let mut kind = 0;
            match seen.get(ids[i as usize].as_str()).copied() {
                None => { seen.insert(own(&ids[i as usize]), i); }
                Some(first) => {
                    if first < 0 || first >= n || texts[first as usize] != texts[i as usize] {
                        let mut error = Vec::new();
                        error.push(1);
                        return error;
                    }
                    kind = 1;
                }
            }
            out.push(kind);
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn read_group(session_ids: &[String], seqs: &[i64]) -> Vec<i64> {
    let n = session_ids.len() as i64;
    assert!(n < LIMIT && seqs.len() == session_ids.len());
    let mut out = Vec::new();
    let mut start = 0;
    while start < n {
        let mut end = start + 1;
        let mut max_seq = -1;
        if seqs[start as usize] > max_seq {
            max_seq = seqs[start as usize];
        }
        while end < n && session_ids[start as usize] == session_ids[end as usize] {
            if seqs[end as usize] > max_seq {
                max_seq = seqs[end as usize];
            }
            end += 1;
        }
        out.push(start);
        out.push(end);
        out.push(max_seq);
        start = end;
    }
    out
}

pub fn write_plan(
    item_ids: &[String], item_prints: &[String], known_ids: &[String],
    known_prints: &[String], known_max: i64,
) -> Vec<i64> {
    let n = item_ids.len() as i64;
    let k = known_ids.len() as i64;
    assert!(n < LIMIT && k < LIMIT && item_ids.len() == item_prints.len()
        && known_ids.len() == known_prints.len() && known_max <= i64::MAX - n);

    let mut last: HashMap<&str, i64> = HashMap::new();
    let mut known: HashMap<&str, i64> = HashMap::new();
    let mut i = 0;
    while i < n {
        last.insert(own(&item_ids[i as usize]), i);
        i += 1;
    }
    i = 0;
    while i < k {
        known.insert(own(&known_ids[i as usize]), i);
        i += 1;
    }

    let mut list = Vec::new();
    i = 0;
    while i < n {
        if let Some(at) = last.get(item_ids[i as usize].as_str()).copied() {
            if at == i {
                list.push(i);
            }
        }
        i += 1;
    }

    let m = list.len() as i64;
    let mut reorder = false;
    let mut cursor = 0;
    let mut saw_new = false;
    let mut p = 0;
    while p < m {
        let at = list[p as usize];
        if !known.contains_key(item_ids[at as usize].as_str()) {
            saw_new = true;
        } else {
            while cursor < k && !last.contains_key(known_ids[cursor as usize].as_str()) {
                cursor += 1;
            }
            if saw_new {
                reorder = true;
            } else {
                if cursor >= k || known_ids[cursor as usize] != item_ids[at as usize] {
                    reorder = true;
                }
                cursor += 1;
            }
        }
        p += 1;
    }

    let mut new_max = known_max;
    let mut flag = 0;
    if reorder {
        new_max = m - 1;
        flag = 1;
    }
    let mut details = Vec::new();
    p = 0;
    while p < m {
        let at = list[p as usize];
        let mut present = false;
        let mut equal = false;
        if let Some(previous) = known.get(item_ids[at as usize].as_str()).copied() {
            present = true;
            if previous >= 0 && previous < k {
                equal = known_prints[previous as usize] == item_prints[at as usize];
            }
        }
        if reorder || !equal {
            let mut seq = known_max;
            let mut kind = 1;
            if reorder {
                seq = p;
                if equal {
                    kind = 0;
                }
            } else if !present {
                new_max += 1;
                seq = new_max;
            }
            details.push(kind);
            details.push(at);
            details.push(seq);
        }
        p += 1;
    }
    let n_ops = details.len() as i64 / 3;
    let mut n_del = 0;
    i = 0;
    while i < k {
        if !last.contains_key(known_ids[i as usize].as_str()) {
            details.push(i);
            n_del += 1;
        }
        i += 1;
    }

    let mut out = Vec::new();
    out.reserve((5 + details.len() as i64 + m) as usize);
    out.push(flag);
    out.push(new_max);
    out.push(n_ops);
    out.push(n_del);
    out.push(m);
    i = 0;
    while i < details.len() as i64 {
        out.push(details[i as usize]);
        i += 1;
    }
    p = 0;
    while p < m {
        out.push(list[p as usize]);
        p += 1;
    }
    out
}
