use std::collections::HashMap;

pub fn legacy_null_sha(parse_ok: bool, is_array: bool, entry_kind: &[i64]) -> bool {
    if !parse_ok || !is_array { return false; }
    let mut i = 0;
    while i < entry_kind.len() {
        if entry_kind[i] == 2 { return false; }
        if entry_kind[i] == 1 { return true; }
        i += 1;
    }
    false
}

fn first(ids: &Vec<String>, id: &str) -> i64 {
    let mut i = 0;
    while i < ids.len() {
        if ids[i].as_str() == id { return i as i64; }
        i += 1;
    }
    -1
}

fn pick(code: i64, index: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(2);
    out.push(code);
    out.push(index);
    out
}

pub fn find_attachment(
    batch_ids: &Vec<String>, spec_ids: &Vec<String>, pending_ids: &Vec<String>, id: &str,
) -> Vec<i64> {
    let batch = first(batch_ids, id);
    if batch >= 0 { return pick(0, batch); }
    let spec = first(spec_ids, id);
    if spec >= 0 { return pick(1, spec); }
    let pending = first(pending_ids, id);
    if pending >= 0 { return pick(2, pending); }
    Vec::new()
}

fn sequential(code: i64, n: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity((2 * n) as usize);
    let mut i = 0;
    while i < n {
        out.push(code);
        out.push(i);
        i += 1;
    }
    out
}

pub fn source(
    has_batch: bool, batch_ids: &Vec<String>, spec_len: i64, pending_len: i64,
) -> Vec<i64> {
    if !has_batch {
        if spec_len != 0 { return sequential(1, spec_len); }
        return sequential(2, pending_len);
    }

    let mut slots: HashMap<String, i64> = HashMap::new();
    let mut order = Vec::with_capacity(2 * batch_ids.len());
    let mut i = 0;
    while i < batch_ids.len() {
        let id = batch_ids[i].as_str();
        match slots.get(id) {
            Some(&slot) => order[slot as usize + 1] = i as i64,
            None => {
                slots.insert(id.to_owned(), order.len() as i64);
                order.push(0);
                order.push(i as i64);
            }
        }
        i += 1;
    }
    order
}
