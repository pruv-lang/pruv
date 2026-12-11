pub fn edge_tolerance() -> f64 { 4.0 }
pub fn tie() -> f64 { 2.0 }
pub fn unit() -> f64 { 1000.0 }
fn id_eq(a: &str, b: &str) -> bool { a == b }
fn copy_id(id: &str) -> String { id.to_owned() }

fn better_candidate(best: i64, overlap: bool, best_overlap: bool, gap: f64,
                    best_gap: f64, offset: f64, best_offset: f64, tolerance: f64) -> bool {
    if best < 0 { return true; }
    if overlap != best_overlap { return overlap; }
    if (gap - best_gap).abs() > tolerance / tie() { return gap < best_gap; }
    offset < best_offset
}

struct Along { valid: bool, gap: f64 }
fn along(start: f64, end: f64, from_start: f64, from_end: f64, forward: f64, tolerance: f64) -> Along {
    let delta = (start + end) / 2.0 - (from_start + from_end) / 2.0;
    if forward * delta <= 0.0 { return Along { valid: false, gap: 0.0 }; }
    let gap = if forward > 0.0 { start - from_end } else { from_start - end };
    Along { valid: !(gap < -tolerance), gap }
}

pub fn nearest_pane(l: &[f64], t: &[f64], r: &[f64], b: &[f64], ids: &[String],
                    target: &str, dir: i64, tolerance: f64) -> i64 {
    if ids.len() <= 1 { return -1; }
    let mut from = 0;
    while from < ids.len() && !id_eq(&ids[from], target) { from += 1; }
    if from == ids.len() { return -1; }
    let horizontal = dir <= 2;
    let forward = if dir == 2 || dir == 4 { 1.0 } else { -1.0 };
    let mut best = -1;
    let mut best_overlap = false;
    let mut best_gap = 0.0;
    let mut best_offset = 0.0;
    let mut i = 0;
    while i < ids.len() {
        let j = i;
        i += 1;
        if id_eq(&ids[j], target) { continue; }
        let position = if horizontal {
            along(l[j], r[j], l[from], r[from], forward, tolerance)
        } else {
            along(t[j], b[j], t[from], b[from], forward, tolerance)
        };
        if !position.valid { continue; }
        let overlap = (if horizontal {
            b[j].min(b[from]) - t[j].max(t[from])
        } else {
            r[j].min(r[from]) - l[j].max(l[from])
        }) > 0.0;
        let gap = 0.0_f64.max(position.gap);
        let offset = (if horizontal {
            (t[j] + b[j]) / 2.0 - (t[from] + b[from]) / 2.0
        } else {
            (l[j] + r[j]) / 2.0 - (l[from] + r[from]) / 2.0
        }).abs();
        let better = better_candidate(best, overlap, best_overlap, gap, best_gap, offset, best_offset, tolerance);
        if better {
            best = j as i64;
            best_overlap = overlap;
            best_gap = gap;
            best_offset = offset;
        }
    }
    best
}

pub fn reading_order(l: &[f64], t: &[f64], n: i64) -> i64 {
    if n < 1 || n as usize > l.len() { return -1; }
    let mut order = Vec::new();
    let mut i = 0;
    while i < l.len() {
        order.push(i as i64);
        let mut j = i;
        while j > 0 {
            let k = order[j - 1] as usize;
            if k >= l.len() { return -1; }
            let dy = t[i] - t[k];
            let cmp = if dy.abs() > 1.0 { dy } else { l[i] - l[k] };
            if !(cmp < 0.0) { break; }
            order[j] = k as i64;
            j -= 1;
        }
        order[j] = i as i64;
        i += 1;
    }
    order[n as usize - 1]
}

pub fn dir_by_code(code: &str) -> i64 {
    if code == "ArrowLeft" || code == "KeyH" { return 1; }
    if code == "ArrowRight" || code == "KeyL" { return 2; }
    if code == "ArrowUp" || code == "KeyK" { return 3; }
    if code == "ArrowDown" || code == "KeyJ" { return 4; }
    0
}

pub fn nth_by_letter(code: &str) -> i64 {
    if code == "KeyA" { return 10; }
    if code == "KeyB" { return 11; }
    if code == "KeyC" { return 12; }
    if code == "KeyD" { return 13; }
    if code == "KeyE" { return 14; }
    if code == "KeyF" { return 15; }
    if code == "KeyG" { return 16; }
    0
}

fn digit_key(code: &str) -> i64 {
    let bytes = code.as_bytes();
    let mut end = 0;
    if bytes.len() == 6 && &bytes[..5] == b"Digit" { end = 5; }
    if bytes.len() == 7 && &bytes[..6] == b"Numpad" { end = 6; }
    if end == 0 { return 0; }
    let digit = bytes[end];
    if (b'1'..=b'9').contains(&digit) { return i64::from(digit - b'0'); }
    0
}

pub struct Action { pub kind: i64, pub arg: i64 }
fn action(kind: i64, arg: i64) -> Action { Action { kind, arg } }
pub fn leader_action(code: &str, leader: bool, ctrl: bool, meta: bool, alt: bool,
                     shift: bool, many: bool, set: i64) -> Action {
    if leader { return action(1, 0); }
    if ctrl || meta || alt { return action(0, 0); }
    let dir = dir_by_code(code);
    if dir != 0 { return action(if shift { 3 } else { 2 }, dir); }
    let digit = digit_key(code);
    if digit != 0 { return action(4, digit); }
    let nth = nth_by_letter(code);
    if nth != 0 { return action(4, nth); }
    if code == "Semicolon" { return action(1, 0); }
    if code == "KeyZ" { return action(if many { 5 } else { 0 }, 0); }
    if code == "KeyX" { return action(6, 0); }
    if code == "KeyS" { return action(if shift { 8 } else { 7 }, 0); }
    if code == "Equal" { return action(9, 0); }
    if set != 0 { return action(10, set); }
    if code == "Slash" { return action(11, 0); }
    action(0, 0)
}

pub struct Segment { pub kind: i64, pub cut: f64, pub rest: f64 }
pub fn segment_specs(dir: i64, hvv: bool, vhh: bool, a: f64, b: f64) -> Segment {
    if hvv || vhh {
        let cut = 5.0_f64.max(95.0_f64.min((a + b) / 2.0 * 100.0));
        return Segment { kind: if hvv { 1 } else { 2 }, cut, rest: 100.0 - cut };
    }
    Segment { kind: if dir == 2 { 3 } else { 4 }, cut: 0.0, rest: 0.0 }
}

#[derive(Clone, Copy)]
struct Frame { node: i64, l: f64, t: f64, r: f64, b: f64 }

pub fn tree_boxes(kind: &[i64], dir: &[i64], size: &[f64], a: &[i64], b: &[i64],
                  nodes: &mut [i64], left: &mut [f64], top: &mut [f64],
                  right: &mut [f64], bottom: &mut [f64]) -> i64 {
    if kind.is_empty() { return 0; }
    if kind[0] == 0 {
        nodes[0] = 0;
        left[0] = 0.0; top[0] = 0.0; right[0] = unit(); bottom[0] = unit();
        return 1;
    }
    let mut stack = Vec::new();
    stack.push(Frame { node: 0, l: 0.0, t: 0.0, r: unit(), b: unit() });
    let mut count = 0;
    let mut visited = 0;
    while !stack.is_empty() && visited < kind.len() {
        let end = stack.len() - 1;
        let Frame { node, l, t, r, b: bot } = stack[end];
        stack.truncate(end);
        if node >= 0 && (node as usize) < kind.len() {
            let i = node as usize;
            if kind[i] == 0 {
                nodes[count] = node;
                left[count] = l; top[count] = t; right[count] = r; bottom[count] = bot;
                count += 1;
            } else if dir[i] == 1 {
                let mid = l + (r - l) * size[i];
                stack.push(Frame { node: b[i], l: mid, t, r, b: bot });
                stack.push(Frame { node: a[i], l, t, r: mid, b: bot });
            } else {
                let mid = t + (bot - t) * size[i];
                stack.push(Frame { node: b[i], l, t: mid, r, b: bot });
                stack.push(Frame { node: a[i], l, t, r, b: mid });
            }
        }
        visited += 1;
    }
    count as i64
}

fn walk(kind: &[i64], a: &[i64], b: &[i64], ids: &Vec<String>, id: &str,
        node: i64, depth: usize, path: &mut [i64]) -> i64 {
    let i = node as usize;
    if kind[i] == 0 { return if ids[i] == id { depth as i64 } else { -1 }; }
    if a[i] > node && a[i] < kind.len() as i64 {
        path[depth] = 0;
        let found = walk(kind, a, b, ids, id, a[i], depth + 1, path);
        if found >= 0 { return found; }
    }
    if b[i] > node && b[i] < kind.len() as i64 {
        path[depth] = 1;
        return walk(kind, a, b, ids, id, b[i], depth + 1, path);
    }
    -1
}

pub fn path_to_leaf(kind: &[i64], a: &[i64], b: &[i64], ids: &Vec<String>, id: &str,
                    path: &mut [i64]) -> i64 {
    if kind.is_empty() { return -1; }
    walk(kind, a, b, ids, id, 0, 0, path)
}

pub fn share_split(axis: i64, dirs: &[i64]) -> i64 {
    let dir = if axis == 2 { 2 } else { 1 };
    let mut len = dirs.len();
    while len > 0 {
        len -= 1;
        if dirs[len] == dir { return len as i64; }
    }
    -1
}
pub fn share_begin(gesture: bool, tree: bool, found: bool) -> i64 {
    if gesture { return 1; }
    if !tree || !found { return 2; }
    0
}
pub fn share_ready(length: i64, visible: bool, range: bool) -> i64 {
    if length < 0 { return 2; }
    if !visible { return 3; }
    if !range { return 4; }
    0
}
fn clamp_abs(value: f64, min: f64, max: f64) -> f64 { max.min(min.max(value)) }

pub fn share_abs(dir: i64, second: bool, percent: f64, width: f64, height: f64,
                 left: f64, top: f64, thick: f64, min: f64, max: f64) -> f64 {
    let want_a = if second { 1.0 - percent / 100.0 } else { percent / 100.0 };
    let total = if dir == 2 { height } else { width };
    let origin = if dir == 2 { top } else { left };
    clamp_abs(origin + want_a * (total - thick), min, max)
}
pub fn share_percent(second: bool, value: f64) -> f64 {
    let x = (if second { 1.0 - value } else { value }) * 100.0;
    let low = x.floor();
    if x - low >= 0.5 { (low + 1.0).copysign(x) } else { low }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis { Width, Height }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side { A, B }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Grid { Missing, Visible, Hidden }
#[derive(Clone, Copy)]
pub enum ShareStatus { Ready, Gesture, Missing, Hidden, Range }
#[derive(Clone, Copy)]
pub enum Effect { None, CommitSize, ApplyTreeSizes, SizeCommitted }

pub struct ShareStep { pub axis: Axis, pub side: Side }
pub struct ShareSelection { pub status: ShareStatus, pub index: Option<usize>, pub side: Side }
pub struct ShareReadings {
    pub grid: Grid, pub line: bool, pub parent: bool, pub range: bool,
    pub width: f64, pub height: f64, pub left: f64, pub top: f64, pub gap: f64,
    pub low: f64, pub high: f64, pub min_width_a: f64, pub min_width_b: f64,
    pub min_height_a: f64, pub min_height_b: f64, pub previous: f64,
}
pub struct ShareDecision {
    pub status: ShareStatus, pub first: Effect, pub second: Effect,
    pub before: f64, pub after: f64, pub ratio: f64, pub absolute: f64,
    pub min_a: f64, pub min_b: f64,
}

pub fn select_share(gesture: bool, path: &[ShareStep], axis: Axis) -> ShareSelection {
    if gesture { return ShareSelection { status: ShareStatus::Gesture, index: None, side: Side::A }; }
    let mut i = path.len();
    while i > 0 {
        i -= 1;
        let step = &path[i];
        if step.axis == axis {
            return ShareSelection { status: ShareStatus::Ready, index: Some(i), side: step.side };
        }
    }
    ShareSelection { status: ShareStatus::Missing, index: None, side: Side::A }
}

fn clamp_size(ratio: f64) -> f64 {
    if !ratio.is_finite() { return 0.5; }
    clamp_abs(ratio, 0.05, 0.95)
}

fn clamp_saved(ratio: f64, total: f64, thickness: f64, min_a: f64, min_b: f64) -> f64 {
    if !(total > 0.0) { return clamp_size(ratio); }
    let gap = 0.0_f64.max(thickness);
    let share = total + gap;
    let low = (min_a + gap) / share;
    let high = 1.0 - (min_b + gap) / share;
    if low > high + 1e-9 { return 0.5; }
    let finite = if ratio.is_finite() { ratio } else { 0.5 };
    clamp_size(clamp_abs(finite, low, high))
}

fn share_error(status: ShareStatus) -> ShareDecision {
    ShareDecision { status, first: Effect::None, second: Effect::None,
        before: 0.0, after: 0.0, ratio: 0.0, absolute: 0.0, min_a: 0.0, min_b: 0.0 }
}

pub fn decide_share(axis: Axis, side: Side, percent: f64, input: &ShareReadings) -> ShareDecision {
    let vertical = axis == Axis::Height;
    let total = if vertical { input.height } else { input.width };
    let second = side == Side::B;
    let min_a = if vertical { input.min_height_a } else { input.min_width_a };
    let min_b = if vertical { input.min_height_b } else { input.min_width_b };
    let (ratio, absolute, first, last);
    if input.grid == Grid::Visible {
        if !input.line || !input.parent { return share_error(ShareStatus::Hidden); }
        if !input.range { return share_error(ShareStatus::Range); }
        let dir = if vertical { 2 } else { 1 };
        absolute = share_abs(dir, second, percent, input.width, input.height,
                             input.left, input.top, input.gap, input.low, input.high);
        let origin = if vertical { input.top } else { input.left };
        let gap = 0.0_f64.max(input.gap);
        ratio = if total > 0.0 { clamp_saved((absolute - origin + gap) / (total + gap),
                                              total, gap, min_a, min_b) } else { 0.5 };
        first = Effect::CommitSize;
        last = Effect::None;
    } else {
        if input.grid == Grid::Missing { return share_error(ShareStatus::Hidden); }
        if total < min_a + min_b + input.gap { return share_error(ShareStatus::Range); }
        let requested = if second { 1.0 - percent / 100.0 } else { percent / 100.0 };
        ratio = clamp_saved(requested, total, input.gap, min_a, min_b);
        absolute = 0.0;
        (first, last) = if ratio != input.previous {
            (Effect::ApplyTreeSizes, Effect::SizeCommitted)
        } else {
            (Effect::None, Effect::None)
        };
    }
    ShareDecision { status: ShareStatus::Ready, first, second: last,
        before: share_percent(second, input.previous), after: share_percent(second, ratio),
        ratio, absolute, min_a, min_b }
}
