use std::collections::{HashMap, HashSet};

fn start_slack_ms() -> i64 {
    2000
}

fn eligible(has_start: bool, start: i64, low: i64, pid: i64, self_pid: i64, live: bool) -> bool {
    has_start && start >= low && pid != self_pid && !live
}

pub fn select(
    pids: &[i64], pgids: &[i64], has_start: &[bool], starts: &[i64],
    leader: &[bool], root_pids: &[i64], has_ended: &[bool], ended_at: &[i64],
    started_at: &[i64], owner_running: &[bool], live_pids: &[i64], self_pid: i64,
) -> Vec<i64> {
    let mut present = HashSet::new();
    let mut i = 0;
    while i < pids.len() {
        present.insert(pids[i]);
        i += 1;
    }
    let mut live = HashSet::new();
    i = 0;
    while i < live_pids.len() {
        live.insert(live_pids[i]);
        i += 1;
    }
    // Build the group chains backwards to preserve table order.
    let mut heads: HashMap<i64, i64> = HashMap::new();
    let mut next = vec![-1; pids.len()];
    i = pids.len();
    while i > 0 {
        i -= 1;
        next[i] = match heads.get(&pgids[i]) {
            Some(&first) => first,
            None => -1,
        };
        heads.insert(pgids[i], i as i64);
    }

    let mut picked = HashSet::new();
    let mut out = Vec::new();
    let mut r = 0;
    while r < root_pids.len() {
        let root = root_pids[r];
        if leader[r] && has_ended[r] && !present.contains(&root) && !owner_running[r] {
            let mut head = -1;
            if let Some(&first) = heads.get(&root) {
                head = first;
            }
            let low = started_at[r] - start_slack_ms();
            let high = ended_at[r] + start_slack_ms();
            let mut row = head;
            let mut found = false;
            while row >= 0 && !found {
                let j = row as usize;
                let pid = pids[j];
                if eligible(has_start[j], starts[j], low, pid, self_pid, live.contains(&pid))
                    && starts[j] <= high
                {
                    found = true;
                }
                row = next[j];
            }
            // The upper time bound applies to the witness for the group.
            if found {
                row = head;
                while row >= 0 {
                    let j = row as usize;
                    let pid = pids[j];
                    if eligible(has_start[j], starts[j], low, pid, self_pid, live.contains(&pid))
                        && !picked.contains(&pid)
                    {
                        picked.insert(pid);
                        out.push(row);
                        out.push(r as i64);
                    }
                    row = next[j];
                }
            }
        }
        r += 1;
    }
    out
}

pub fn summary(picked_rows: &[i64], memory: &[i64]) -> Vec<i64> {
    let mut i = 0;
    let mut sum = 0;
    while i < picked_rows.len() {
        sum += memory[picked_rows[i] as usize];
        i += 1;
    }
    let mut out = Vec::with_capacity(2);
    out.push(i as i64);
    out.push(sum);
    out
}
