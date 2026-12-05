pub fn attention_rank(kind: i64) -> i64 {
    if kind == 0 || kind == 1 || kind == 12 {
        return 0;
    }
    if kind == 4 {
        return 4;
    }
    if kind == 5 {
        return 5;
    }
    if kind == 6 {
        return 6;
    }
    if kind == 7 {
        return 3;
    }
    return 2;
}

fn left_first(lk: i64, lt: i64, rk: i64, rt: i64) -> bool {
    let left_rank: i64 = attention_rank(lk);
    let right_rank: i64 = attention_rank(rk);
    if left_rank != right_rank {
        return left_rank < right_rank;
    }
    if left_rank == 0 || lk == 5 {
        return lt <= rt;
    }
    return lt >= rt;
}

fn advance(at: i64, width: i64, n: i64) -> i64 {
    if width >= n - at {
        return n;
    }
    return at + width;
}

pub fn sort_attention(kinds: &[i64], at_ms: &[i64]) -> Vec<i64> {
    let n: i64 = kinds.len() as i64;
    let mut order: Vec<i64> = Vec::new();
    let mut scratch: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < n {
        order.push(i);
        scratch.push(i);
        i = i + 1;
    }
    let mut width: i64 = 1;
    while width < n {
        let mut start: i64 = 0;
        while start < n {
            let mid: i64 = advance(start, width, n);
            let end: i64 = advance(mid, width, n);
            let mut left: i64 = start;
            let mut right: i64 = mid;
            let mut slot: i64 = start;
            while slot < end {
                let mut take_left: bool = right == end;
                if left < mid && right < end {
                    let a: i64 = order[left as usize];
                    let b: i64 = order[right as usize];
                    take_left = left_first(
                        kinds[a as usize], at_ms[a as usize], kinds[b as usize], at_ms[b as usize],
                    );
                }
                let chosen: i64;
                if take_left {
                    chosen = order[left as usize];
                    left = left + 1;
                } else {
                    chosen = order[right as usize];
                    right = right + 1;
                }
                scratch[slot as usize] = chosen;
                slot = slot + 1;
            }
            start = end;
        }
        std::mem::swap(&mut order, &mut scratch);
        width = advance(width, width, n);
    }
    return order;
}

pub fn hidden_ok(visibility: i64, grade: i64) -> bool {
    return visibility == 2 || (visibility == 0 && (grade == 1 || grade == 2));
}

pub fn participant_code(
    has_run_as: bool,
    has_participant: bool,
    person_id: &str,
    run_person_id: &str,
    project_id: &str,
    participant_projects: &[String],
    has_attachments: bool,
    has_prepared: bool,
    has_plan_revision: bool,
    has_draft_revision: bool,
    has_mode: bool,
) -> i64 {
    if !has_run_as {
        if has_participant {
            return 1;
        }
        return 0;
    }
    if !has_participant || person_id.is_empty() || person_id != run_person_id || project_id.is_empty() {
        return 2;
    }
    let mut i: i64 = 0;
    while i < participant_projects.len() as i64 {
        if participant_projects[i as usize] == project_id {
            if has_attachments || has_prepared || has_plan_revision || has_draft_revision || has_mode {
                return 3;
            }
            return 4;
        }
        i = i + 1;
    }
    return 2;
}

pub fn from_schedule(run: &[i64], budget: &[i64], starts: &[i64], edges: &[i64], root: i64) -> bool {
    if run[root as usize] != 0 || budget[root as usize] != 0 {
        return true;
    }
    let n: i64 = run.len() as i64;
    let mut visited: Vec<bool> = Vec::new();
    // Each visited node can enter the stack once, so its link has a dedicated slot.
    let mut links: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < n {
        visited.push(i == root);
        links.push(-1);
        i = i + 1;
    }
    let mut head: i64 = root;
    for _step in 0..n {
        if head == -1 {
            return false;
        }
        let node: i64 = head;
        head = links[node as usize];
        let mut edge: i64 = starts[node as usize];
        let end: i64 = starts[(node + 1) as usize];
        while edge < end {
            let next: i64 = edges[edge as usize];
            if !visited[next as usize] {
                if run[next as usize] != 0 || budget[next as usize] != 0 {
                    return true;
                }
                visited[next as usize] = true;
                links[next as usize] = head;
                head = next;
            }
            edge = edge + 1;
        }
    }
    return false;
}
