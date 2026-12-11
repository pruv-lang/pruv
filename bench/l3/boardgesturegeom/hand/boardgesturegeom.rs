#[derive(Clone, Copy)]
pub struct Gesture {
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub client_x: f64,
    pub client_y: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub view_w: f64,
    pub view_h: f64,
}

pub struct Delta {
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

const MIN_W: i64 = 48;
const MIN_H: i64 = 40;

// Math.max prefers positive zero, Math.min prefers negative zero.
fn js_max(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 { a + b } else { a.max(b) }
}

fn js_min(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 { -(-a + -b) } else { a.min(b) }
}

#[inline(never)]
pub fn drag_delta(scroll_left: f64, scroll_top: f64, g: Gesture) -> Delta {
    let stay_x = scroll_left - g.scroll_x;
    let stay_y = scroll_top - g.scroll_y;
    let mut dx = g.client_x - g.start_x + stay_x;
    let mut dy = g.client_y - g.start_y + stay_y;
    if g.right - g.left < g.view_w {
        dx = js_min(dx, js_max(scroll_left + g.view_w - g.right, stay_x));
        dx = js_max(dx, js_min(scroll_left - g.left, stay_x));
    }
    if g.bottom - g.top < g.view_h {
        dy = js_min(dy, js_max(scroll_top + g.view_h - g.bottom, stay_y));
        dy = js_max(dy, js_min(scroll_top - g.top, stay_y));
    }
    dx = js_max(dx, -g.left);
    dy = js_max(dy, -g.top);
    Delta { dx, dy }
}

#[inline(never)]
pub fn resized_rect(base: Rect, dir: &str, dx: f64, dy: f64, ratio: f64) -> Rect {
    let west = dir == "nw" || dir == "sw";
    let north = dir == "nw" || dir == "ne";
    let mut w = js_max(MIN_W as f64, base.w + if west { -dx } else { dx });
    let mut h = js_max(MIN_H as f64, base.h + if north { -dy } else { dy });
    if ratio > 0.0 {
        if (w - base.w).abs() / base.w >= (h - base.h).abs() / base.h {
            h = js_max(MIN_H as f64, w / ratio);
        } else {
            w = js_max(MIN_W as f64, h * ratio);
        }
    }
    Rect {
        x: if west { base.x + base.w - w } else { base.x },
        y: if north { base.y + base.h - h } else { base.y },
        w,
        h,
    }
}
