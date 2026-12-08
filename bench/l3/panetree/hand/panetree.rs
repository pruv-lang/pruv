// LMAP-UJ hand Rust: Lair src/logic/pane-layout-tree.ts (pin e462eb0f9), arena shape.
// The tree is `nodes: &[PNode]` + `root: usize`; the host builds it with children before parents (a < i, b < i).
// A tree result is a fresh arena in post order: children before parents, the root is the LAST node.
// Fallback shape (GAPFIX-12 not on 2564aba4): `PNode` is one record with a `kind` (an enum with a String payload is
// foreign_owned_type, GAPFIX11-D2 uj1c) and paths are `Vec<bool>` (true = b; `Vec<Side>` is entry_signature, uj2c).
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir { H, V }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Leaf, Split }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge { Left, Right, Top, Bottom }
#[derive(Clone, Debug)]
pub struct PNode { pub kind: Kind, pub pane: String, pub dir: Dir, pub a: usize, pub b: usize, pub size_a: f64 }
pub struct Size { pub width: f64, pub height: f64 }
pub struct PathOut { pub found: bool, pub path: Vec<bool> }

fn size_a_min() -> f64 { 0.05 }
fn size_a_max() -> f64 { 0.95 }
fn pane_min_h() -> f64 { 240.0 }
fn pane_min_v() -> f64 { 120.0 }
// Output arena cap (KD-1): a push past it is dropped and answers the last node.
fn node_cap() -> usize { 1000000000 }

fn children_ok(node: usize, a: usize, b: usize) -> bool { a < node && b < node }

fn copy_str(s: &str) -> String { s.to_string() }
fn mk_leaf(pane: &str) -> PNode { PNode { kind: Kind::Leaf, pane: pane.to_string(), dir: Dir::H, a: 0, b: 0, size_a: 0.0 } }
fn mk_split(dir: Dir, a: usize, b: usize, size_a: f64) -> PNode { PNode { kind: Kind::Split, pane: String::new(), dir, a, b, size_a } }
fn mk_copy(n: &PNode) -> PNode { PNode { kind: n.kind, pane: copy_str(&n.pane), dir: n.dir, a: n.a, b: n.b, size_a: n.size_a } }

fn push(out: &mut Vec<PNode>, n: PNode) -> usize {
    if out.len() >= node_cap() { return out.len() - 1; }
    out.push(n);
    out.len() - 1
}

// ------------------------------------------------------------------ leaves
fn leaves_into(nodes: &[PNode], node: usize, out: &mut Vec<String>) {
    if nodes[node].kind == Kind::Leaf { out.push(nodes[node].pane.clone()); return; }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return; }
    leaves_into(nodes, a, out);
    leaves_into(nodes, b, out);
}

pub fn leaves(nodes: &[PNode], root: usize) -> Vec<String> {
    let mut out = Vec::new();
    if root < nodes.len() { leaves_into(nodes, root, &mut out); }
    out
}

fn has_leaf(nodes: &[PNode], node: usize, pane: &str) -> bool {
    if nodes[node].kind == Kind::Leaf { return nodes[node].pane == pane; }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return false; }
    has_leaf(nodes, a, pane) || has_leaf(nodes, b, pane)
}

pub fn clamp_size_a(n: f64) -> f64 {
    if n.is_finite() {
        if n < 0.05 { return 0.05; }
        if n > 0.95 { return 0.95; }
        return n;
    }
    0.5
}

// ------------------------------------------------------------------ paths
pub fn node_at_path(nodes: &[PNode], root: usize, path: &[bool]) -> Option<usize> {
    if root >= nodes.len() { return None; }
    let mut node = root;
    for &side in path {
        if nodes[node].kind != Kind::Split { return None; }
        let (a, b) = (nodes[node].a, nodes[node].b);
        if !children_ok(node, a, b) { return None; }
        node = if side { b } else { a };
    }
    Some(node)
}

fn path_into(nodes: &[PNode], node: usize, pane: &str, rev: &mut Vec<bool>) -> bool {
    if nodes[node].kind == Kind::Leaf { return nodes[node].pane == pane; }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return false; }
    if path_into(nodes, a, pane, rev) { if rev.len() < 1000000000 { rev.push(false); } return true; }
    if path_into(nodes, b, pane, rev) { if rev.len() < 1000000000 { rev.push(true); } return true; }
    false
}

pub fn path_to_leaf(nodes: &[PNode], root: usize, pane: &str) -> PathOut {
    let mut rev = Vec::new();
    if root < nodes.len() && path_into(nodes, root, pane, &mut rev) {
        let mut path = Vec::new();
        let mut i = rev.len();
        while i > 0 { i -= 1; path.push(rev[i]); }
        return PathOut { found: true, path };
    }
    PathOut { found: false, path: Vec::new() }
}

// ------------------------------------------------------------------ rebuild primitives
fn copy_tree(nodes: &[PNode], node: usize, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf { return push(out, mk_copy(&nodes[node])); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let na = copy_tree(nodes, a, out);
    let nb = copy_tree(nodes, b, out);
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

fn copy_all(nodes: &[PNode], root: usize) -> Vec<PNode> {
    let mut out = Vec::new();
    if root < nodes.len() { copy_tree(nodes, root, &mut out); }
    out
}

// ------------------------------------------------------------------ setSizeAtPath
fn set_size_into(nodes: &[PNode], node: usize, path: &[bool], at: usize, value: f64, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf { return push(out, mk_copy(&nodes[node])); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    if at >= path.len() {
        let na = copy_tree(nodes, a, out);
        let nb = copy_tree(nodes, b, out);
        return push(out, mk_split(nodes[node].dir, na, nb, value));
    }
    let go_b = path[at];
    let (na, nb) = if go_b {
        let na = copy_tree(nodes, a, out);
        (na, set_size_into(nodes, b, path, at + 1, value, out))
    } else {
        let na = set_size_into(nodes, a, path, at + 1, value, out);
        (na, copy_tree(nodes, b, out))
    };
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

pub fn set_size_at_path(nodes: &[PNode], root: usize, path: &[bool], size_a: f64) -> Vec<PNode> {
    let mut out = Vec::new();
    if root < nodes.len() { set_size_into(nodes, root, path, 0, clamp_size_a(size_a), &mut out); }
    out
}

// ------------------------------------------------------------------ splitLeaf
fn split_into(nodes: &[PNode], node: usize, pane: &str, dir: Dir, new_pane: &str, done: &mut bool, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf {
        let l = push(out, mk_copy(&nodes[node]));
        if !*done && nodes[node].pane == pane {
            *done = true;
            let r = push(out, mk_leaf(new_pane));
            return push(out, mk_split(dir, l, r, 0.5));
        }
        return l;
    }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let na = split_into(nodes, a, pane, dir, new_pane, done, out);
    let nb = split_into(nodes, b, pane, dir, new_pane, done, out);
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

pub fn split_leaf(nodes: &[PNode], root: usize, pane: &str, dir: Dir, new_pane: &str) -> Vec<PNode> {
    let mut out = Vec::new();
    let mut done = false;
    if root < nodes.len() { split_into(nodes, root, pane, dir, new_pane, &mut done, &mut out); }
    out
}

// ------------------------------------------------------------------ removeLeaf
fn remove_into(nodes: &[PNode], node: usize, pane: &str, done: &mut bool, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf { return push(out, mk_copy(&nodes[node])); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    if !*done {
        if nodes[a].kind == Kind::Leaf && nodes[a].pane == pane { *done = true; return copy_tree(nodes, b, out); }
        if nodes[b].kind == Kind::Leaf && nodes[b].pane == pane { *done = true; return copy_tree(nodes, a, out); }
    }
    let na = remove_into(nodes, a, pane, done, out);
    let nb = remove_into(nodes, b, pane, done, out);
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

pub fn remove_leaf(nodes: &[PNode], root: usize, pane: &str) -> Vec<PNode> {
    let mut out = Vec::new();
    let mut done = false;
    if root < nodes.len() { remove_into(nodes, root, pane, &mut done, &mut out); }
    out
}

// ------------------------------------------------------------------ siblingFirstLeaf
fn first_leaf(nodes: &[PNode], node: usize) -> Option<String> {
    if nodes[node].kind == Kind::Leaf { return Some(copy_str(&nodes[node].pane)); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return None; }
    first_leaf(nodes, a)
}

fn sibling_walk(nodes: &[PNode], node: usize, pane: &str) -> Option<String> {
    if nodes[node].kind == Kind::Leaf { return None; }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return None; }
    if nodes[a].kind == Kind::Leaf && nodes[a].pane == pane { return first_leaf(nodes, b); }
    if nodes[b].kind == Kind::Leaf && nodes[b].pane == pane { return first_leaf(nodes, a); }
    match sibling_walk(nodes, a, pane) { Some(x) => Some(x), None => sibling_walk(nodes, b, pane) }
}

pub fn sibling_first_leaf(nodes: &[PNode], root: usize, pane: &str) -> Option<String> {
    if root >= nodes.len() { return None; }
    sibling_walk(nodes, root, pane)
}

// ------------------------------------------------------------------ swapLeaves
fn swap_into(nodes: &[PNode], node: usize, pa: &str, pb: &str, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf {
        let p = if nodes[node].pane == pa { pb } else if nodes[node].pane == pb { pa } else { nodes[node].pane.as_str() };
        return push(out, mk_leaf(p));
    }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let na = swap_into(nodes, a, pa, pb, out);
    let nb = swap_into(nodes, b, pa, pb, out);
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

pub fn swap_leaves(nodes: &[PNode], root: usize, pane_a: &str, pane_b: &str) -> Vec<PNode> {
    let mut out = Vec::new();
    if root >= nodes.len() { return out; }
    if pane_a == pane_b || !has_leaf(nodes, root, pane_a) || !has_leaf(nodes, root, pane_b) { copy_tree(nodes, root, &mut out); }
    else { swap_into(nodes, root, pane_a, pane_b, &mut out); }
    out
}

// ------------------------------------------------------------------ clampRatioMinPx
pub fn clamp_ratio_min_px(dir: Dir, ratio: f64, total: f64, divider: f64, min_a: Option<f64>, min_b: Option<f64>) -> f64 {
    let single = if dir == Dir::V { pane_min_v() } else { pane_min_h() };
    if !(total > 0.0) { return clamp_size_a(ratio); }
    let gap = if divider > 0.0 { divider } else { 0.0 };
    let share = total + gap;
    let lo = (min_a.unwrap_or(single) + gap) / share;
    let hi = 1.0 - (min_b.unwrap_or(single) + gap) / share;
    if lo > hi + 1e-9 { return 0.5; }
    let r = if ratio.is_finite() { ratio } else { 0.5 };
    clamp_size_a(hi.min(lo.max(r)))
}

// ------------------------------------------------------------------ splitSizes, withSplitSizes
fn sizes_into(nodes: &[PNode], node: usize, out: &mut Vec<f64>) {
    if nodes[node].kind == Kind::Leaf { return; }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return; }
    out.push(nodes[node].size_a);
    sizes_into(nodes, a, out);
    sizes_into(nodes, b, out);
}

pub fn split_sizes(nodes: &[PNode], root: usize) -> Vec<f64> {
    let mut out = Vec::new();
    if root < nodes.len() { sizes_into(nodes, root, &mut out); }
    out
}

fn with_sizes_into(nodes: &[PNode], node: usize, sizes: &[f64], at: &mut usize, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf { return push(out, mk_copy(&nodes[node])); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let mut size_a = 0.5;
    if *at < sizes.len() { size_a = clamp_size_a(sizes[*at]); }
    if *at < 1099511627775 { *at += 1; }
    let na = with_sizes_into(nodes, a, sizes, at, out);
    let nb = with_sizes_into(nodes, b, sizes, at, out);
    push(out, mk_split(nodes[node].dir, na, nb, size_a))
}

pub fn with_split_sizes_ok(nodes: &[PNode], root: usize, sizes: &[f64]) -> bool {
    root < nodes.len() && split_sizes(nodes, root).len() == sizes.len()
}

// null (a count mismatch) is an empty result; `with_split_sizes_ok` tells the two apart (Option<Vec<record>> is foreign_owned_type, uk3).
pub fn with_split_sizes(nodes: &[PNode], root: usize, sizes: &[f64]) -> Vec<PNode> {
    let mut out = Vec::new();
    if root >= nodes.len() { return out; }
    if !with_split_sizes_ok(nodes, root, sizes) { return out; }
    let mut at = 0;
    with_sizes_into(nodes, root, sizes, &mut at, &mut out);
    out
}

// ------------------------------------------------------------------ renameLeaf
fn rename_into(nodes: &[PNode], node: usize, from: &str, to: &str, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf {
        return push(out, if nodes[node].pane == from { mk_leaf(to) } else { mk_copy(&nodes[node]) });
    }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let na = rename_into(nodes, a, from, to, out);
    let nb = rename_into(nodes, b, from, to, out);
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

pub fn rename_leaf(nodes: &[PNode], root: usize, from: &str, to: &str) -> Vec<PNode> {
    let mut out = Vec::new();
    if root < nodes.len() { rename_into(nodes, root, from, to, &mut out); }
    out
}

// ------------------------------------------------------------------ moveLeaf (replaceLeaf is private)
fn dir_of(edge: Edge) -> Dir { if edge == Edge::Left || edge == Edge::Right { Dir::H } else { Dir::V } }

fn replace_into(nodes: &[PNode], node: usize, target: &str, source: &str, edge: Edge, done: &mut bool, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf {
        if !*done && nodes[node].pane == target {
            *done = true;
            let s = push(out, mk_leaf(source));
            let t = push(out, mk_leaf(target));
            return if edge == Edge::Left || edge == Edge::Top { push(out, mk_split(dir_of(edge), s, t, 0.5)) }
                   else { push(out, mk_split(dir_of(edge), t, s, 0.5)) };
        }
        return push(out, mk_copy(&nodes[node]));
    }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let na = replace_into(nodes, a, target, source, edge, done, out);
    let nb = replace_into(nodes, b, target, source, edge, done, out);
    push(out, mk_split(nodes[node].dir, na, nb, nodes[node].size_a))
}

fn can_move(nodes: &[PNode], root: usize, source: &str, target: &str) -> bool {
    root < nodes.len() && nodes[root].kind == Kind::Split && source != target && has_leaf(nodes, root, source) && has_leaf(nodes, root, target)
}

// An unchanged tree (nothing to move) comes back as a plain copy; `can_move` tells the two apart.
pub fn move_leaf(nodes: &[PNode], root: usize, source: &str, target: &str, edge: Edge) -> Vec<PNode> {
    if !can_move(nodes, root, source, target) { return copy_all(nodes, root); }
    let rest = remove_leaf(nodes, root, source);
    let mut out = Vec::new();
    if rest.is_empty() { return out; }
    let mut done = false;
    replace_into(&rest, rest.len() - 1, target, source, edge, &mut done, &mut out);
    out
}

// ------------------------------------------------------------------ required size
fn req_w(nodes: &[PNode], node: usize, gap: f64) -> f64 {
    if nodes[node].kind == Kind::Leaf { return pane_min_h(); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return 0.0; }
    let wa = req_w(nodes, a, gap);
    let wb = req_w(nodes, b, gap);
    if nodes[node].dir == Dir::V { wa.max(wb) } else { wa + wb + gap }
}

pub fn tree_required_width(nodes: &[PNode], root: usize, gap: f64) -> f64 {
    if root >= nodes.len() { return 0.0; }
    req_w(nodes, root, gap)
}

fn req_h(nodes: &[PNode], node: usize, gap: f64) -> f64 {
    if nodes[node].kind == Kind::Leaf { return pane_min_v(); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return 0.0; }
    let ha = req_h(nodes, a, gap);
    let hb = req_h(nodes, b, gap);
    if nodes[node].dir == Dir::H { ha.max(hb) } else { ha + hb + gap }
}

pub fn tree_required_height(nodes: &[PNode], root: usize, gap: f64) -> f64 {
    if root >= nodes.len() { return 0.0; }
    req_h(nodes, root, gap)
}

// ------------------------------------------------------------------ equalizeSizes
#[derive(Clone, Copy)]
struct Need { cols: usize, rows: usize, width: f64, height: f64 }
fn leaf_need() -> Need { Need { cols: 1, rows: 1, width: pane_min_h(), height: pane_min_v() } }

// Children come before parents, so one forward pass fills `needs` by pushing in index order (no in-place replace, MAIN-RI1).
fn measure_all(nodes: &[PNode], gap: f64) -> Vec<Need> {
    let mut needs: Vec<Need> = Vec::new();
    let mut i = 0;
    while i < nodes.len() {
        let mut need = leaf_need();
        if nodes[i].kind == Kind::Split {
            let (a, b) = (nodes[i].a, nodes[i].b);
            if children_ok(i, a, b) {
                let na = needs[a];
                let nb = needs[b];
                let dir = nodes[i].dir;
                let mut cols = 1;
                let mut rows = 1;
                // Saturating at 1e9 (the node cap): counts of a tree under the cap never reach it, so no result changes.
                if dir == Dir::H { if na.cols < 1000000000 && nb.cols < 1000000000 { cols = na.cols + nb.cols; } else { cols = 1000000000; } }
                if dir == Dir::V { if na.rows < 1000000000 && nb.rows < 1000000000 { rows = na.rows + nb.rows; } else { rows = 1000000000; } }
                let mut width = na.width + nb.width + gap;
                if dir == Dir::V { width = na.width.max(nb.width); }
                let mut height = na.height + nb.height + gap;
                if dir == Dir::H { height = na.height.max(nb.height); }
                need = Need { cols, rows, width, height };
            }
        }
        needs.push(need);
        i += 1;
    }
    needs
}

fn need_of(nodes: &[PNode], needs: &[Need], node: usize) -> Need {
    if nodes[node].kind == Kind::Leaf { return leaf_need(); }
    let n = needs[node];
    let mut cols = n.cols;
    let mut rows = n.rows;
    if cols < 1 { cols = 1; }
    if cols > 1000000000 { cols = 1000000000; }
    if rows < 1 { rows = 1; }
    if rows > 1000000000 { rows = 1000000000; }
    Need { cols, rows, width: n.width, height: n.height }
}

fn build_even(nodes: &[PNode], needs: &[Need], node: usize, width: f64, height: f64, gap: f64, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Leaf { return push(out, mk_copy(&nodes[node])); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let na = need_of(nodes, needs, a);
    let nb = need_of(nodes, needs, b);
    let dir = nodes[node].dir;
    let horizontal = dir == Dir::H;
    let mut total = height;
    if horizontal { total = width; }
    let mut ratio = na.rows as f64 / (na.rows + nb.rows) as f64;
    let mut min_a = na.height;
    let mut min_b = nb.height;
    if horizontal {
        ratio = na.cols as f64 / (na.cols + nb.cols) as f64;
        min_a = na.width;
        min_b = nb.width;
    }
    let size_a = clamp_ratio_min_px(dir, ratio, total, gap, Some(min_a), Some(min_b));
    let mut a_px = 0.0;
    let mut b_px = 0.0;
    if total > 0.0 {
        a_px = size_a * (total + gap) - gap;
        b_px = (1.0 - size_a) * (total + gap) - gap;
    }
    let (mut aw, mut ah, mut bw, mut bh) = (width, a_px, width, b_px);
    if horizontal { aw = a_px; ah = height; bw = b_px; bh = height; }
    let ia = build_even(nodes, needs, a, aw, ah, gap, out);
    let ib = build_even(nodes, needs, b, bw, bh, gap, out);
    push(out, mk_split(dir, ia, ib, size_a))
}

pub fn equalize_sizes(nodes: &[PNode], root: usize, has_box: bool, box_w: f64, box_h: f64, gap: f64) -> Vec<PNode> {
    let mut out = Vec::new();
    if root >= nodes.len() { return out; }
    let needs = measure_all(nodes, gap);
    if needs.len() < nodes.len() { return out; }
    let mut w = 0.0;
    let mut h = 0.0;
    if has_box { w = box_w.max(0.0); h = box_h.max(0.0); }
    build_even(nodes, &needs, root, w, h, gap, &mut out);
    out
}

// ------------------------------------------------------------------ growTree
// Counts saturate at 1e9 (the node cap); a tree under the cap never reaches it.
fn count_of(nodes: &[PNode], node: usize, dir: Dir) -> usize {
    if nodes[node].kind == Kind::Split && nodes[node].dir == dir {
        let (a, b) = (nodes[node].a, nodes[node].b);
        if !children_ok(node, a, b) { return 1; }
        let ca = count_of(nodes, a, dir);
        let cb = count_of(nodes, b, dir);
        if ca + cb > 1000000000 { return 1000000000; }
        return ca + cb;
    }
    1
}

// counts_into: the number of `c`-cells of every `m`-line (the TS pieces), in order.
fn counts_into(nodes: &[PNode], node: usize, m: Dir, c: Dir, out: &mut Vec<usize>) -> bool {
    if nodes[node].kind == Kind::Split && nodes[node].dir == m {
        let (a, b) = (nodes[node].a, nodes[node].b);
        if children_ok(node, a, b) {
            let ok_a = counts_into(nodes, a, m, c, out);
            let ok_b = counts_into(nodes, b, m, c, out);
            return ok_a && ok_b;
        }
    }
    if out.len() < 1099511627775 { out.push(count_of(nodes, node, c)); }
    true
}

// evenChain of the subtree at `node`, appended to `out`; returns the new index.
fn even_chain(nodes: &[PNode], node: usize, dir: Dir, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind != Kind::Split || nodes[node].dir != dir { return copy_tree(nodes, node, out); }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return push(out, mk_leaf("")); }
    let ratio = count_of(nodes, a, dir) as f64 / count_of(nodes, node, dir) as f64;
    let na = even_chain(nodes, a, dir, out);
    let nb = even_chain(nodes, b, dir, out);
    push(out, mk_split(dir, na, nb, size_a_max().min(size_a_min().max(ratio))))
}

// fillTree(index): the `index`-th line (in order) gets {split C, line, new leaf, 0.5} re-chained along C.
fn fill_into(nodes: &[PNode], node: usize, m: Dir, c: Dir, index: usize, at: &mut usize, new_pane: &str, out: &mut Vec<PNode>) -> usize {
    if nodes[node].kind == Kind::Split && nodes[node].dir == m {
        let (a, b) = (nodes[node].a, nodes[node].b);
        if children_ok(node, a, b) {
            let na = fill_into(nodes, a, m, c, index, at, new_pane, out);
            let nb = fill_into(nodes, b, m, c, index, at, new_pane, out);
            return push(out, mk_split(m, na, nb, nodes[node].size_a));
        }
    }
    let here = *at;
    if *at < 1099511627775 { *at += 1; }
    if here != index { return copy_tree(nodes, node, out); }
    let mut tmp = Vec::new();
    let l = copy_tree(nodes, node, &mut tmp);
    let r = push(&mut tmp, mk_leaf(new_pane));
    let top = push(&mut tmp, mk_split(c, l, r, 0.5));
    if top >= tmp.len() { return push(out, mk_leaf("")); }
    even_chain(&tmp, top, c, out)
}

fn new_line_tree(nodes: &[PNode], root: usize, m: Dir, new_pane: &str) -> Vec<PNode> {
    let mut tmp = Vec::new();
    let l = copy_tree(nodes, root, &mut tmp);
    let r = push(&mut tmp, mk_leaf(new_pane));
    let top = push(&mut tmp, mk_split(m, l, r, 0.5));
    let mut out = Vec::new();
    if top < tmp.len() { even_chain(&tmp, top, m, &mut out); }
    out
}

fn fill_tree(nodes: &[PNode], root: usize, m: Dir, c: Dir, index: usize, new_pane: &str) -> Vec<PNode> {
    let mut out = Vec::new();
    let mut at = 0;
    fill_into(nodes, root, m, c, index, &mut at, new_pane, &mut out);
    out
}

#[derive(Clone, Copy)]
struct Leaf2 { width: f64, height: f64 }

fn smallest_walk(nodes: &[PNode], node: usize, width: f64, height: f64, gap: f64, min: &mut Leaf2) -> bool {
    if nodes[node].kind == Kind::Leaf {
        *min = Leaf2 { width: min.width.min(width), height: min.height.min(height) };
        return true;
    }
    let (a, b) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, a, b) { return false; }
    let horizontal = nodes[node].dir == Dir::H;
    let mut total = height;
    if horizontal { total = width; }
    let size_a = nodes[node].size_a;
    let a_px = size_a * (total + gap) - gap;
    let b_px = (1.0 - size_a) * (total + gap) - gap;
    let (mut aw, mut ah, mut bw, mut bh) = (width, a_px, width, b_px);
    if horizontal { aw = a_px; ah = height; bw = b_px; bh = height; }
    let ok_a = smallest_walk(nodes, a, aw, ah, gap, min);
    let ok_b = smallest_walk(nodes, b, bw, bh, gap, min);
    ok_a && ok_b
}

fn smallest_leaf(nodes: &[PNode], root: usize, w: f64, h: f64, gap: f64) -> Leaf2 {
    let mut min = Leaf2 { width: 1.0 / 0.0, height: 1.0 / 0.0 };
    smallest_walk(nodes, root, w, h, gap, &mut min);
    min
}

// KD-1: SPEC has no f64_ln; |ln(w / h / (4/3))| is compared as max(r, 1/r) with r = w / h / (4/3) (same order except last-ulp ties).
fn distance(leaf: Leaf2) -> f64 {
    let r = leaf.width / leaf.height / (4.0 / 3.0);
    if r > 1.0 { return r; }
    1.0 / r
}

fn fits(candidate: &[PNode], before: Leaf2, w: f64, h: f64, gap: f64) -> bool {
    if candidate.is_empty() { return false; }
    let after = smallest_leaf(candidate, candidate.len() - 1, w, h, gap);
    (after.width >= pane_min_h() - 0.000001 || after.width >= before.width - 0.000001)
        && (after.height >= pane_min_v() - 0.000001 || after.height >= before.height - 0.000001)
}

// null (nothing fits) is an empty result; the host tells it apart by the length (Option<Vec<record>> is foreign_owned_type, uk3).
pub fn grow_tree(nodes: &[PNode], root: usize, new_pane: &str, box_w: f64, box_h: f64, gap: f64) -> Vec<PNode> {
    let none = Vec::new();
    if root >= nodes.len() { return none; }
    let mut m = Dir::H;
    if nodes[root].kind == Kind::Split && nodes[root].dir == Dir::V { m = Dir::V; }
    let mut c = Dir::V;
    if m == Dir::V { c = Dir::H; }
    let mut counts = Vec::new();
    counts_into(nodes, root, m, c, &mut counts);
    let before = smallest_leaf(nodes, root, box_w, box_h, gap);
    let mut widest = 0;
    let mut i = 0;
    while i < counts.len() {
        if counts[i] > widest { widest = counts[i]; }
        i += 1;
    }
    // order[0] of the TS (short lines sorted by (count, index)) is the first line with the smallest count below `widest`.
    let mut first_short: Option<usize> = None;
    let mut best = 0;
    i = 0;
    while i < counts.len() {
        let n = counts[i];
        if n < widest {
            match first_short {
                Some(_) => { if n < best { first_short = Some(i); best = n; } }
                None => { first_short = Some(i); best = n; }
            }
        }
        i += 1;
    }
    match first_short {
        Some(k) => {
            let cand = fill_tree(nodes, root, m, c, k, new_pane);
            if fits(&cand, before, box_w, box_h, gap) { return cand; }
            let cand2 = new_line_tree(nodes, root, m, new_pane);
            if fits(&cand2, before, box_w, box_h, gap) { return cand2; }
            none
        }
        None => {
            let new_line = new_line_tree(nodes, root, m, new_pane);
            let first_fill = fill_tree(nodes, root, m, c, 0, new_pane);
            if new_line.is_empty() || first_fill.is_empty() { return none; }
            let line_leaf = smallest_leaf(&new_line, new_line.len() - 1, box_w, box_h, gap);
            let fill_leaf = smallest_leaf(&first_fill, first_fill.len() - 1, box_w, box_h, gap);
            let usable = line_leaf.width > 0.0 && line_leaf.height > 0.0 && fill_leaf.width > 0.0 && fill_leaf.height > 0.0;
            let fill_first = usable && distance(fill_leaf) < distance(line_leaf);
            if fill_first {
                if fits(&first_fill, before, box_w, box_h, gap) { return first_fill; }
                if fits(&new_line, before, box_w, box_h, gap) { return new_line; }
            } else {
                if fits(&new_line, before, box_w, box_h, gap) { return new_line; }
                if fits(&first_fill, before, box_w, box_h, gap) { return first_fill; }
            }
            let mut index = 1;
            while index < counts.len() {
                let cand = fill_tree(nodes, root, m, c, index, new_pane);
                if fits(&cand, before, box_w, box_h, gap) { return cand; }
                index += 1;
            }
            none
        }
    }
}

// ------------------------------------------------------------------ leavesFitBox, dockFits, dockNewFits, boxAtPath
fn fit_walk(nodes: &[PNode], node: usize, width: f64, height: f64, gap: f64) -> bool {
    if nodes[node].kind == Kind::Leaf { return width >= pane_min_h() - 0.5 && height >= pane_min_v() - 0.5; }
    let (ia, ib) = (nodes[node].a, nodes[node].b);
    if !children_ok(node, ia, ib) { return false; }
    let horizontal = nodes[node].dir == Dir::H;
    let total = if horizontal { width } else { height };
    let mut a = nodes[node].size_a * (total + gap) - gap;
    if horizontal {
        a = a.max(req_w(nodes, ia, gap));
        a = a.min(total - gap - req_w(nodes, ib, gap));
    }
    let b = total - a - gap;
    if horizontal { fit_walk(nodes, ia, a, height, gap) && fit_walk(nodes, ib, b, height, gap) }
    else { fit_walk(nodes, ia, width, a, gap) && fit_walk(nodes, ib, width, b, gap) }
}

pub fn leaves_fit_box(nodes: &[PNode], root: usize, w: f64, h: f64, gap: f64) -> bool {
    root < nodes.len() && fit_walk(nodes, root, w, h, gap)
}

pub fn dock_fits(nodes: &[PNode], root: usize, source: &str, target: &str, edge: Edge, has_box: bool, w: f64, h: f64, gap: f64) -> bool {
    if !can_move(nodes, root, source, target) { return false; }
    if !has_box { return true; }
    let next = move_leaf(nodes, root, source, target, edge);
    if next.is_empty() { return false; }
    let last = next.len() - 1;
    tree_required_width(&next, last, gap) <= w && tree_required_height(&next, last, gap) <= h
}

pub fn dock_new_fits(nodes: &[PNode], root: usize, target: &str, edge: Edge, w: f64, h: f64, gap: f64, temp: &str) -> bool {
    let cand = split_leaf(nodes, root, target, dir_of(edge), temp);
    if cand.is_empty() { return false; }
    dock_fits(&cand, cand.len() - 1, temp, target, edge, true, w, h, gap)
}

pub fn box_at_path(nodes: &[PNode], root: usize, path: &[bool], w: f64, h: f64, gap: f64) -> Option<Size> {
    if root >= nodes.len() { return None; }
    let (mut width, mut height) = (w, h);
    let mut node = root;
    for &side in path {
        if nodes[node].kind != Kind::Split { return None; }
        let (ia, ib) = (nodes[node].a, nodes[node].b);
        if !children_ok(node, ia, ib) { return None; }
        let horizontal = nodes[node].dir == Dir::H;
        let total = if horizontal { width } else { height };
        let mut a = nodes[node].size_a * (total + gap) - gap;
        if horizontal { a = a.max(req_w(nodes, ia, gap)).min(total - gap - req_w(nodes, ib, gap)); }
        let length = if side { total - a - gap } else { a };
        if horizontal { width = length; } else { height = length; }
        node = if side { ib } else { ia };
    }
    Some(Size { width, height })
}

// ------------------------------------------------------------------ treeFingerprint, layoutRev
fn hex_digit(d: u32) -> char { char::from_digit(d, 16).unwrap() }

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => { out.push_str("\\u00"); out.push(hex_digit((c as u32) / 16)); out.push(hex_digit((c as u32) % 16)); }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn finger_into(nodes: &[PNode], node: usize, out: &mut String) {
    if nodes[node].kind == Kind::Leaf { json_str(out, &nodes[node].pane); return; }
    let (a, b) = (nodes[node].a, nodes[node].b);
    out.push('[');
    out.push_str(if nodes[node].dir == Dir::H { "\"h\"," } else { "\"v\"," });
    if children_ok(node, a, b) { finger_into(nodes, a, out); out.push(','); finger_into(nodes, b, out); }
    out.push(']');
}

pub fn tree_fingerprint(nodes: &[PNode], root: usize) -> String {
    let mut out = String::new();
    if root < nodes.len() { finger_into(nodes, root, &mut out); }
    out
}

// FNV-1a 32 over the UTF-16 units of `text`, base 36.
pub fn layout_rev(text: &str) -> String {
    let mut hash: u32 = 0x811c9dc5;
    for u in text.encode_utf16() {
        hash ^= u as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    if hash == 0 { return "0".to_string(); }
    let mut digits = Vec::new();
    let mut n = hash;
    while n > 0 { digits.push(hex_digit36(n % 36)); n /= 36; }
    digits.iter().rev().collect()
}

fn hex_digit36(d: u32) -> char { char::from_digit(d, 36).unwrap() }
