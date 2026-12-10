// The pure parts of Lair session moves at dc75b4738.
#[derive(Clone, Debug)]
pub struct Node {
    pub parent: Option<usize>,
    pub temporary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveVerdict {
    Apply,
    Missing,
    Clear,
}

// The host supplies sessions in Map insertion order. A parent outside the list is any index >= len.
pub fn descendants(nodes: &[Node], root: usize) -> Vec<usize> {
    let n = nodes.len();
    let mut queue = Vec::new();
    let mut seen = vec![false; n];
    queue.push(root);
    seen[root] = true;

    let mut head = 0;
    while head < n && head < queue.len() {
        let id = queue[head];
        let mut child = 0;
        while child < n {
            let node = &nodes[child];
            let s = seen[child];
            let mut hit = false;
            match node.parent {
                Some(p) => hit = p == id,
                None => {}
            }
            if hit && !node.temporary && !s {
                queue.push(child);
                seen[child] = true;
            }
            child += 1;
        }
        head += 1;
    }
    queue
}

pub fn move_verdict(is_null: bool, target_exists: bool) -> MoveVerdict {
    if is_null {
        return MoveVerdict::Clear;
    }
    if !target_exists {
        return MoveVerdict::Missing;
    }
    MoveVerdict::Apply
}

pub fn applied_prefix(n: usize, fail_at: Option<usize>) -> usize {
    match fail_at {
        Some(k) => {
            if k < n {
                return k;
            }
            n
        }
        None => n,
    }
}
