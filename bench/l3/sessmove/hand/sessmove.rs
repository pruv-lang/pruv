pub fn descendants(parent: &[i64], temporary: &[i64], root: usize) -> Vec<i64> {
    let n = parent.len();
    let mut queue = Vec::new();
    let mut seen = vec![0i64; n];
    queue.push(root as i64);
    seen[root] = 1;

    let mut head = 0;
    while head < n && head < queue.len() {
        let id = queue[head];
        let mut child = 0;
        while child < n {
            if parent[child] == id && temporary[child] == 0 && seen[child] == 0 {
                queue.push(child as i64);
                seen[child] = 1;
            }
            child += 1;
        }
        head += 1;
    }
    queue
}

pub fn move_verdict(is_null: bool, target_exists: bool) -> i64 {
    if is_null {
        return 2;
    }
    if !target_exists {
        return 1;
    }
    0
}

pub fn applied_prefix(n: i64, fail_at: i64) -> i64 {
    if fail_at < 0 || fail_at >= n {
        return n;
    }
    fail_at
}
