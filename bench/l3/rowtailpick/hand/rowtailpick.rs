pub fn keyed_end(line: &str) -> i64 {
    let n = line.len() as i64;
    if n >= 2 && line.as_bytes()[(n - 2) as usize] == 58 && line.as_bytes()[(n - 1) as usize] == 32 {
        return n - 2;
    }
    n
}

pub fn tool_key_code(kind: i64, action: i64) -> i64 {
    if kind == 0 {
        if action == 0 { return 1; }
        if action == 1 { return 2; }
        if action == 2 { return 3; }
        return 4;
    }
    if kind == 1 { return 5; }
    if kind == 2 { return 6; }
    if kind == 3 { return 7; }
    if kind == 4 { return 8; }
    0
}

fn text_before(a: &str, b: &str) -> bool {
    let mut i = 0i64;
    while i < a.len() as i64 && i < b.len() as i64 {
        let left = i64::from(a.as_bytes()[i as usize]);
        let right = i64::from(b.as_bytes()[i as usize]);
        if left != right { return left < right; }
        i += 1;
    }
    (a.len() as i64) < b.len() as i64
}

pub fn earliest_pending(statuses: &[i64], created: &Vec<String>) -> i64 {
    if statuses.len() != created.len() { return -1; }
    let mut best = -1;
    let mut i = 0i64;
    while i < statuses.len() as i64 {
        if statuses[i as usize] == 0
            && (best == -1 || text_before(&created[i as usize], &created[best as usize])) {
            best = i;
        }
        i += 1;
    }
    best
}

pub fn agent_pick(kinds: &[i64], statuses: &[i64]) -> Vec<i64> {
    let mut count = 0;
    let mut last = -1;
    if kinds.len() == statuses.len() {
        let mut i = 0i64;
        while i < kinds.len() as i64 {
            if kinds[i as usize] == 5 && statuses[i as usize] == 0 {
                count += 1;
                last = i;
            }
            i += 1;
        }
    }
    let mut out = Vec::new();
    out.push(count);
    out.push(last);
    out
}

pub fn last_running(kinds: &[i64], statuses: &[i64]) -> i64 {
    if kinds.len() != statuses.len() { return -1; }
    let mut i = kinds.len() as i64;
    while i > 0 {
        i -= 1;
        if statuses[i as usize] != 0 { continue; }
        if tool_key_code(kinds[i as usize], 3) == 0 { continue; }
        return i;
    }
    -1
}

pub fn running_code(has_approval: bool, approval_is_question: bool, agents: i64,
                    agent_titled_i18n: bool, tool: i64, tool_titled_i18n: bool,
                    has_progress: bool) -> i64 {
    if has_approval {
        if approval_is_question { return 0; }
        return 1;
    }
    if agents > 0 {
        if agent_titled_i18n {
            if agents == 1 { return 2; }
            return 3;
        }
        if agents == 1 { return 4; }
        return 5;
    }
    if tool != 0 {
        if tool_titled_i18n { return 6; }
        return 7;
    }
    if has_progress { return 8; }
    9
}

pub fn streaming(turn_status: i64) -> bool {
    turn_status == 0 || turn_status == 1 || turn_status == 2
}

fn space(b: i64) -> bool {
    b == 32 || b == 9 || (b >= 11 && b <= 13)
}

fn fence(reply: &str, i: i64, end: i64) -> bool {
    if end - i < 3 { return false; }
    let b = i64::from(reply.as_bytes()[i as usize]);
    (b == 96 || b == 126)
        && i64::from(reply.as_bytes()[(i + 1) as usize]) == b
        && i64::from(reply.as_bytes()[(i + 2) as usize]) == b
}

pub fn drop_fence_lines(reply: &str) -> String {
    let n = reply.len() as i64;
    let mut out = String::with_capacity(n as usize);
    let mut kept = false;
    let mut start = 0;
    let mut prefix = 0;
    let mut end = 0;
    while end <= n {
        if end == n || reply.as_bytes()[end as usize] == 10 {
            if !fence(reply, prefix, end) {
                if kept { out.push_str("\n"); }
                out.push_str(&reply[start as usize..end as usize]);
                kept = true;
            }
            if end == n { return out; }
            start = end + 1;
            prefix = start;
        } else if prefix == end && space(i64::from(reply.as_bytes()[end as usize])) {
            prefix += 1;
        }
        end += 1;
    }
    out
}

pub fn preview_code(has_turn: bool, turn_status: i64, has_reply: bool, has_error: bool,
                    attention_has_question: bool) -> i64 {
    if !has_turn { return 0; }
    if turn_status == 2 {
        if attention_has_question { return 1; }
        return 2;
    }
    if turn_status == 3 {
        if has_error { return 3; }
        return 4;
    }
    if has_reply { return 5; }
    if turn_status == 0 { return 6; }
    if turn_status == 1 { return 7; }
    if turn_status == 4 { return 8; }
    if turn_status == 5 { return 9; }
    10
}

pub fn attention_has(kinds: &[i64], code: i64) -> bool {
    let mut i = 0i64;
    while i < kinds.len() as i64 {
        if kinds[i as usize] == code { return true; }
        i += 1;
    }
    false
}

pub fn deepest_project(roots_contain: &[i64], path_unit_lens: &[i64]) -> i64 {
    if roots_contain.len() != path_unit_lens.len() { return -1; }
    let mut best = -1;
    let mut i = 0i64;
    while i < roots_contain.len() as i64 {
        if roots_contain[i as usize] == 1
            && (best == -1 || path_unit_lens[i as usize] > path_unit_lens[best as usize]) {
            best = i;
        }
        i += 1;
    }
    best
}

pub fn worktree_origin_code(has_worktree: bool, record_registered: bool, has_root: bool, best: i64) -> i64 {
    if !has_worktree { return 0; }
    if record_registered { return 1; }
    if has_root && best >= 0 { return 2; }
    3
}
