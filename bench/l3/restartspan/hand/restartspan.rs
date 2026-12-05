use std::collections::HashMap;

pub fn restart_ask_document_limit() -> i64 { 20 }
pub fn restart_next_limit() -> i64 { 8000 }
pub fn restart_chain_limit() -> i64 { 8 }
pub fn restart_new_work_tokens() -> i64 { 100000 }
pub fn restart_new_work_requests() -> i64 { 20 }

pub fn next_ok(kind: i64, unit_len: i64) -> bool {
    unit_len <= restart_next_limit() && (unit_len > 0 || kind == 0)
}

fn map_key(text: &str) -> &str { text }

pub fn boundary(
    turn_ids: &[String], rec_after: &[String], rec_completed: &[i64],
    rec_restart: &[i64], rec_compact_same_slot: &[i64],
) -> Vec<i64> {
    let n = turn_ids.len() as i64;
    let m = rec_after.len() as i64;
    let mut positions: HashMap<&str, i64> = HashMap::new();
    let mut i = 0;
    while i < n {
        positions.insert(map_key(&turn_ids[i as usize]), i);
        i += 1;
    }
    let mut turn = -1;
    let mut record = -1;
    let mut j = 0;
    while j < m {
        if rec_completed[j as usize] == 1 && !rec_after[j as usize].is_empty()
            && (rec_restart[j as usize] == 1 || rec_compact_same_slot[j as usize] == 1)
        {
            match positions.get(rec_after[j as usize].as_str()).copied() {
                Some(index) => {
                    if 0 <= index && index < n && index >= turn {
                        turn = index;
                        record = j;
                    }
                }
                None => {}
            }
        }
        j += 1;
    }
    let mut out = Vec::new();
    out.push(turn);
    out.push(record);
    out
}

pub fn length_of(
    boundary: i64, has_exec: &[i64], same_slot: &[i64], tokens_has: &[i64],
    tokens: &[i64], is_user: &[i64], boundary_restart: i64, post_has: i64, post: i64,
) -> Vec<i64> {
    let n = has_exec.len() as i64;
    let start = boundary + 1;
    let mut requests = 0;
    let mut i = start;
    while i < n {
        if has_exec[i as usize] == 1 && same_slot[i as usize] == 1 && is_user[i as usize] == 1 {
            requests += 1;
        }
        i += 1;
    }
    let mut has_tokens = 0;
    let mut value = 0;
    let mut j = n;
    while j > start && has_tokens == 0 {
        j -= 1;
        if has_exec[j as usize] == 1 && same_slot[j as usize] == 1 && tokens_has[j as usize] == 1 {
            has_tokens = 1;
            value = tokens[j as usize];
        }
    }
    if has_tokens == 0 && boundary_restart == 0 && post_has == 1 {
        has_tokens = 1;
        value = post;
    }
    let mut out = Vec::new();
    out.push(has_tokens);
    out.push(value);
    out.push(requests);
    out
}
