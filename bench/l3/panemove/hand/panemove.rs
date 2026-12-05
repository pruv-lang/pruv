#![allow(dead_code, clippy::too_many_arguments)]

pub struct Tree {
    pub kind: Vec<i64>,
    pub dir: Vec<i64>,
    pub size_a: Vec<i64>,
    pub a: Vec<i64>,
    pub b: Vec<i64>,
    pub pane: Vec<i64>,
}

fn push(t: &mut Tree, kind: i64, dir: i64, size_a: i64, a: i64, b: i64, pane: i64) -> i64 {
    let index = t.kind.len() as i64;
    t.kind.push(kind);
    t.dir.push(dir);
    t.size_a.push(size_a);
    t.a.push(a);
    t.b.push(b);
    t.pane.push(pane);
    return index;
}

fn create_leaf(t: &mut Tree, pane: i64) -> i64 {
    return push(t, 0, 0, 0, -1, -1, pane);
}

fn with_child(t: &mut Tree, node: i64, a: i64, b: i64) -> i64 {
    let dir = t.dir[node as usize];
    let size_a = t.size_a[node as usize];
    return push(t, 1, dir, size_a, a, b, -1);
}

fn children_ok(node: i64, a: i64, b: i64) -> bool {
    return 0 <= a && a < node && 0 <= b && b < node;
}

struct LeafIds { values: Vec<i64> }

fn leaves(t: &Tree, node: i64, ids: &mut LeafIds) -> bool {
    if t.kind[node as usize] == 0 {
        if ids.values.len() >= 1000000 { return false; }
        ids.values.push(t.pane[node as usize]);
        return true;
    }
    let a = t.a[node as usize];
    let b = t.b[node as usize];
    if !children_ok(node, a, b) { return false; }
    if !leaves(t, a, ids) { return false; }
    return leaves(t, b, ids);
}

fn remove_leaf(t: &mut Tree, node: i64, pane: i64) -> i64 {
    if t.kind[node as usize] == 0 { return node; }
    let a = t.a[node as usize];
    let b = t.b[node as usize];
    if !children_ok(node, a, b) { return node; }
    if t.kind[a as usize] == 0 && t.pane[a as usize] == pane { return b; }
    if t.kind[b as usize] == 0 && t.pane[b as usize] == pane { return a; }
    let next_a = remove_leaf(t, a, pane);
    if next_a != a { return with_child(t, node, next_a, b); }
    let next_b = remove_leaf(t, b, pane);
    if next_b != b { return with_child(t, node, a, next_b); }
    return node;
}

fn replace_leaf(t: &mut Tree, node: i64, pane: i64, replacement: i64) -> i64 {
    if t.kind[node as usize] == 0 {
        if t.pane[node as usize] == pane { return replacement; }
        return node;
    }
    let a = t.a[node as usize];
    let b = t.b[node as usize];
    if !children_ok(node, a, b) { return node; }
    let next_a = replace_leaf(t, a, pane, replacement);
    if next_a != a { return with_child(t, node, next_a, b); }
    let next_b = replace_leaf(t, b, pane, replacement);
    if next_b != b { return with_child(t, node, a, next_b); }
    return node;
}

fn contains(ids: &[i64], pane: i64) -> bool {
    let mut i = 0;
    while i < ids.len() {
        if ids[i] == pane { return true; }
        i += 1;
    }
    return false;
}

fn minimum(a: i64, b: i64) -> i64 {
    if a < b { return a; }
    return b;
}

fn maximum(a: i64, b: i64) -> i64 {
    if a > b { return a; }
    return b;
}

fn direction(edge: i64) -> i64 {
    if edge == 1 || edge == 2 { return 1; }
    return 2;
}

pub fn move_leaf(kind: Vec<i64>, dir: Vec<i64>, size_a: Vec<i64>, a: Vec<i64>, b: Vec<i64>,
                 pane: Vec<i64>, source: i64, target: i64, edge: i64) -> Result<Tree, i64> {
    let n = kind.len();
    if n == 0 || n > 1000000 || n != dir.len() || n != size_a.len() ||
        n != a.len() || n != b.len() || n != pane.len() || edge < 1 || edge > 4 {
        return Err(5);
    }
    let mut t = Tree { kind, dir, size_a, a, b, pane };
    let root = n as i64 - 1;
    let mut ids = LeafIds { values: Vec::new() };
    if !leaves(&t, root, &mut ids) { return Err(5); }
    if ids.values.len() < 2 { return Err(1); }
    if source == target { return Err(2); }
    if !contains(&ids.values, source) || !contains(&ids.values, target) { return Err(3); }
    let rest = remove_leaf(&mut t, root, source);
    if rest == root { return Err(4); }
    let split_dir = direction(edge);
    let src = create_leaf(&mut t, source);
    let dst = create_leaf(&mut t, target);
    let mut first = dst;
    let mut second = src;
    if edge == 1 || edge == 3 {
        first = src;
        second = dst;
    }
    let wrapped = push(&mut t, 1, split_dir, 500000, first, second, -1);
    let next = replace_leaf(&mut t, rest, target, wrapped);
    if next != t.kind.len() as i64 - 1 { return Err(5); }
    return Ok(t);
}

fn in_band(d: i64, short: i64) -> bool {
    return (5 * d <= short || d <= 24) && 3 * d <= short;
}

pub fn edge_at(x: i64, y: i64, w: i64, h: i64) -> i64 {
    let short = minimum(w, h);
    if short <= 0 { return 0; }
    let right = w - x;
    let bottom = h - y;
    if x < 0 || right < 0 || y < 0 || bottom < 0 { return 0; }
    let mut best = 0;
    let mut distance = short;
    if in_band(x, short) && x < distance {
        best = 1;
        distance = x;
    }
    if in_band(right, short) && right < distance {
        best = 2;
        distance = right;
    }
    if in_band(y, short) && y < distance {
        best = 3;
        distance = y;
    }
    if in_band(bottom, short) && bottom < distance { best = 4; }
    return best;
}

fn required_size(t: &Tree, node: i64, axis: i64, leaf_min: i64, divider_px: i64) -> i64 {
    if t.kind[node as usize] == 0 { return leaf_min; }
    let a = t.a[node as usize];
    let b = t.b[node as usize];
    if !children_ok(node, a, b) { return 1000000001; }
    let a_size = required_size(t, a, axis, leaf_min, divider_px);
    let b_size = required_size(t, b, axis, leaf_min, divider_px);
    if t.dir[node as usize] != axis { return maximum(a_size, b_size); }
    return minimum(a_size + b_size + divider_px, 1000000001);
}

pub fn dock_fits(kind: Vec<i64>, dir: Vec<i64>, size_a: Vec<i64>, a: Vec<i64>, b: Vec<i64>,
                 pane: Vec<i64>, source: i64, target: i64, edge: i64, has_box: bool,
                 box_w: i64, box_h: i64, divider_px: i64) -> bool {
    match move_leaf(kind, dir, size_a, a, b, pane, source, target, edge) {
        Err(_) => { return false; }
        Ok(t) => {
            if !has_box { return true; }
            let root = t.kind.len() as i64 - 1;
            return required_size(&t, root, 1, 240, divider_px) <= box_w &&
                required_size(&t, root, 2, 120, divider_px) <= box_h;
        }
    }
}
