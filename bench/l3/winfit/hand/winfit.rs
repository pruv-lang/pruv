pub fn max_windows() -> i64 { 12 }
pub fn min_visible_width() -> i64 { 200 }
pub fn min_visible_height() -> i64 { 120 }
pub fn coordinate_limit() -> i64 { 100000 }
pub fn min_size() -> i64 { 100 }
pub fn max_safe_integer() -> i64 { 9007199254740991 }

pub fn finite(v: i64) -> bool { -coordinate_limit() <= v && v <= coordinate_limit() }

pub fn parse_window(flags: i64, x: i64, y: i64, w: i64, h: i64, slot: i64) -> i64 {
    if (flags != 31 && flags != 63) || !finite(x) || !finite(y) || !finite(w) || !finite(h)
        || w < min_size() || h < min_size() {
        return -1;
    }
    if flags == 63 && slot >= 1 && slot <= max_safe_integer() { return slot; }
    0
}

pub fn parse_window_plan(flags: &[i64], x: &[i64], y: &[i64], w: &[i64], h: &[i64], slot: &[i64]) -> Vec<i64> {
    let mut start = flags.len();
    let mut count = 0;
    while start > 0 && count < max_windows() {
        start -= 1;
        if parse_window(flags[start], x[start], y[start], w[start], h[start], slot[start]) >= 0 {
            count += 1;
        }
    }
    let mut output = Vec::new();
    let mut i = start;
    while i < flags.len() && (output.len() as i64) < max_windows() {
        if parse_window(flags[i], x[i], y[i], w[i], h[i], slot[i]) >= 0 {
            output.push(i as i64);
        }
        i += 1;
    }
    output
}

pub fn min(a: i64, b: i64) -> i64 { if a <= b { return a; } b }
pub fn max(a: i64, b: i64) -> i64 { if a >= b { return a; } b }
pub fn round_half(d: i64) -> i64 { if d >= 0 { return d / 2 + d % 2; } -((-1 - d) / 2) - (-1 - d) % 2 }
pub fn clamp(v: i64, origin: i64, extent: i64, size: i64) -> i64 {
    min(max(v, origin), origin + extent - size)
}

struct Common { width: i64, height: i64 }

fn overlap(ax: i64, ay: i64, aw: i64, ah: i64, bx: i64, by: i64, bw: i64, bh: i64) -> Common {
    Common {
        width: max(0, min(ax + aw, bx + bw) - max(ax, bx)),
        height: max(0, min(ay + ah, by + bh) - max(ay, by)),
    }
}

pub fn overlap_area(ax: i64, ay: i64, aw: i64, ah: i64, bx: i64, by: i64, bw: i64, bh: i64) -> i64 {
    let common = overlap(ax, ay, aw, ah, bx, by, bw, bh);
    common.width * common.height
}

fn rectangle(x: i64, y: i64, w: i64, h: i64) -> Vec<i64> {
    let mut output = Vec::new();
    output.push(x);
    output.push(y);
    output.push(w);
    output.push(h);
    output
}

pub fn valid_rect(x: i64, y: i64, w: i64, h: i64) -> bool {
    finite(x) && finite(y) && 0 <= w && w <= coordinate_limit() && 0 <= h && h <= coordinate_limit()
}

pub fn fit_bounds(x: i64, y: i64, w: i64, h: i64, area_x: &[i64], area_y: &[i64], area_w: &[i64], area_h: &[i64]) -> Vec<i64> {
    if area_x.is_empty() { return rectangle(x, y, w, h); }
    let mut best = 0;
    let mut best_area = -1;
    let mut i = 0;
    while i < area_x.len() {
        if !valid_rect(area_x[i], area_y[i], area_w[i], area_h[i]) { return Vec::new(); }
        let area = overlap_area(x, y, w, h, area_x[i], area_y[i], area_w[i], area_h[i]);
        if area > best_area {
            best = i;
            best_area = area;
        }
        i += 1;
    }
    let common = overlap(x, y, w, h, area_x[best], area_y[best], area_w[best], area_h[best]);
    let width = min(w, area_w[best]);
    let height = min(h, area_h[best]);
    let visible = common.width >= min(w, min_visible_width()) && common.height >= min(h, min_visible_height());
    if !visible {
        return rectangle(area_x[0] + round_half(area_w[0] - width), area_y[0] + round_half(area_h[0] - height), width, height);
    }
    rectangle(clamp(x, area_x[best], area_w[best], width), clamp(y, area_y[best], area_h[best], height), width, height)
}
