pub fn max_windows() -> usize { 12 }
pub fn max_saved() -> usize { 32 }
pub fn max_id_units() -> usize { 128 }
pub fn min_visible_width() -> i64 { 200 }
pub fn min_visible_height() -> i64 { 120 }
pub fn coordinate_limit() -> i64 { 100000 }
pub fn min_size() -> i64 { 100 }
pub fn max_safe_integer() -> i64 { 9007199254740991 }

#[derive(Clone, Copy, PartialEq)]
pub enum IdSource { Saved, Opened, Neither }

#[derive(Clone, Copy)]
pub enum Slot { Absent, Given(i64) }

#[derive(Clone, Copy)]
pub struct Rect { pub x: i64, pub y: i64, pub width: i64, pub height: i64 }

#[derive(Clone, Copy)]
pub struct RawWindow { pub target_ok: bool, pub numbers_ok: bool, pub bounds: Rect, pub maximized: bool, pub slot: Option<i64> }

#[derive(Clone, Copy)]
pub struct Placement { pub bounds: Rect, pub maximized: bool, pub slot: Slot }

pub fn finite(v: i64) -> bool { -coordinate_limit() <= v && v <= coordinate_limit() }

pub fn window_ok(w: RawWindow) -> bool {
    w.target_ok && w.numbers_ok && finite(w.bounds.x) && finite(w.bounds.y) && finite(w.bounds.width) && finite(w.bounds.height)
        && w.bounds.width >= min_size() && w.bounds.height >= min_size()
}

pub fn parse_window(w: RawWindow) -> Option<Placement> {
    if !window_ok(w) {
        return None;
    }
    let mut slot = Slot::Absent;
    if let Some(n) = w.slot {
        if n >= 1 && n <= max_safe_integer() { slot = Slot::Given(n); }
    }
    Some(Placement { bounds: w.bounds, maximized: w.maximized, slot })
}

pub fn window_plan(ws: &[RawWindow]) -> Vec<usize> {
    let mut start = ws.len();
    let mut count = 0;
    while start > 0 && count < max_windows() {
        start -= 1;
        if window_ok(ws[start]) {
            count += 1;
        }
    }
    let mut output = Vec::new();
    let mut i = start;
    while i < ws.len() && output.len() < max_windows() {
        if window_ok(ws[i]) {
            output.push(i);
        }
        i += 1;
    }
    output
}

pub fn utf16_units(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut at = 0;
    let mut units = 0;
    while at < bytes.len() {
        let c = bytes[at];
        if c >= 240 { units += 2; } else if c < 128 || c >= 192 { units += 1; }
        at += 1;
    }
    units
}

pub fn id_ok(s: &str) -> bool {
    let units = utf16_units(s);
    units > 0 && units <= max_id_units()
}

pub fn saved_ids(source: IdSource, ids: &[String], target: &str) -> Vec<String> {
    let mut output = Vec::new();
    if source != IdSource::Neither {
        let mut start = ids.len();
        let mut count = 0;
        while start > 0 && count < max_saved() {
            start -= 1;
            if id_ok(&ids[start]) {
                count += 1;
            }
        }
        let mut i = start;
        while i < ids.len() && output.len() < max_saved() {
            if id_ok(&ids[i]) && (source == IdSource::Saved || ids[i] != target) {
                output.push(ids[i].clone());
            }
            i += 1;
        }
    }
    if source != IdSource::Saved {
        output.push(target.to_string());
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

fn overlap(a: Rect, b: Rect) -> Common {
    Common {
        width: max(0, min(a.x + a.width, b.x + b.width) - max(a.x, b.x)),
        height: max(0, min(a.y + a.height, b.y + b.height) - max(a.y, b.y)),
    }
}

pub fn overlap_area(a: Rect, b: Rect) -> i64 {
    let common = overlap(a, b);
    common.width * common.height
}

pub fn valid_rect(r: Rect) -> bool {
    finite(r.x) && finite(r.y) && 0 <= r.width && r.width <= coordinate_limit() && 0 <= r.height && r.height <= coordinate_limit()
}

pub fn fit_bounds(b: Rect, areas: &[Rect]) -> Option<Rect> {
    if areas.is_empty() { return Some(b); }
    let mut best = 0;
    let mut best_area = -1;
    let mut i = 0;
    while i < areas.len() {
        if !valid_rect(areas[i]) { return None; }
        let area = overlap_area(b, areas[i]);
        if area > best_area {
            best = i;
            best_area = area;
        }
        i += 1;
    }
    let chosen = areas[best];
    let common = overlap(b, chosen);
    let width = min(b.width, chosen.width);
    let height = min(b.height, chosen.height);
    let visible = common.width >= min(b.width, min_visible_width()) && common.height >= min(b.height, min_visible_height());
    if !visible {
        let primary = areas[0];
        return Some(Rect { x: primary.x + round_half(primary.width - width), y: primary.y + round_half(primary.height - height), width, height });
    }
    Some(Rect { x: clamp(b.x, chosen.x, chosen.width, width), y: clamp(b.y, chosen.y, chosen.height, height), width, height })
}
