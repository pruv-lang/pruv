#[derive(Clone, Copy)]
pub struct Dimensions {
    pub nat_w: f64,
    pub nat_h: f64,
    pub stage_w: f64,
    pub stage_h: f64,
}

#[derive(Clone, Copy)]
pub struct Transform {
    pub min: f64,
    pub scale: f64,
    pub x: f64,
    pub y: f64,
    pub touched: bool,
}

pub struct Outcome {
    pub min: f64,
    pub scale: f64,
    pub x: f64,
    pub y: f64,
    pub touched: bool,
    pub scheduled: bool,
}

const MAX_SCALE: f64 = 8.0;
const EPSILON: f64 = 0.000001;

fn js_min(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 { -(-a + -b) } else { a.min(b) }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 { a + b } else { a.max(b) }
}

fn outcome(s: Transform, scheduled: bool) -> Outcome {
    Outcome { min: s.min, scale: s.scale, x: s.x, y: s.y, touched: s.touched, scheduled }
}

fn recompute_min(d: Dimensions, s: &mut Transform) {
    if d.nat_w == 0.0 || d.nat_h == 0.0 || d.stage_w <= 0.0 || d.stage_h <= 0.0 {
        return;
    }
    s.min = js_min(js_min(1.0, d.stage_w / d.nat_w), d.stage_h / d.nat_h);
}

fn clamp(d: Dimensions, s: &mut Transform) {
    let width = d.nat_w * s.scale;
    let height = d.nat_h * s.scale;
    s.x = if width <= d.stage_w {
        (d.stage_w - width) / 2.0
    } else {
        js_min(0.0, js_max(d.stage_w - width, s.x))
    };
    s.y = if height <= d.stage_h {
        (d.stage_h - height) / 2.0
    } else {
        js_min(0.0, js_max(d.stage_h - height, s.y))
    };
}

#[inline(never)]
pub fn fit(d: Dimensions, mut s: Transform) -> Outcome {
    if d.nat_w == 0.0 || d.stage_w <= 0.0 || d.stage_h <= 0.0 {
        return outcome(s, false);
    }
    recompute_min(d, &mut s);
    s.scale = s.min;
    s.touched = false;
    clamp(d, &mut s);
    outcome(s, true)
}

#[inline(never)]
pub fn zoom_at(d: Dimensions, mut s: Transform, next: f64, cx: f64, cy: f64) -> Outcome {
    if d.nat_w == 0.0 {
        return outcome(s, false);
    }
    let target = js_min(js_max(next, s.min), js_max(MAX_SCALE, s.min));
    if (target - s.scale).abs() < EPSILON {
        return outcome(s, false);
    }
    let ratio = target / s.scale;
    s.x = cx - (cx - s.x) * ratio;
    s.y = cy - (cy - s.y) * ratio;
    s.scale = target;
    s.touched = s.scale > s.min + EPSILON;
    clamp(d, &mut s);
    outcome(s, true)
}
