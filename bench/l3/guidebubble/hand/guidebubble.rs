#[derive(Clone, Copy)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

pub struct Spot {
    pub left: f64,
    pub top: f64,
}

const PAD: i64 = 6;
const GAP: i64 = 10;

fn clamp_axis(value: f64, viewport: f64, bubble: f64) -> f64 {
    (PAD as f64).max(value.min(viewport - bubble - PAD as f64))
}

#[inline(never)]
pub fn bubble_spot(viewport: Size, target: Rect, bubble: Size) -> Spot {
    let pad = PAD as f64;
    let gap = GAP as f64;
    let below = target.bottom + gap;
    let above = target.top - gap - bubble.height;
    let right = target.right + gap;
    let left = target.left - gap - bubble.width;
    let spot = if below + bubble.height + pad <= viewport.height {
        Spot { left: clamp_axis(target.left, viewport.width, bubble.width), top: below }
    } else if above >= pad {
        Spot { left: clamp_axis(target.left, viewport.width, bubble.width), top: above }
    } else if right + bubble.width + pad <= viewport.width {
        Spot { left: right, top: clamp_axis(target.top, viewport.height, bubble.height) }
    } else if left >= pad {
        Spot { left, top: clamp_axis(target.top, viewport.height, bubble.height) }
    } else {
        Spot { left: clamp_axis(target.left, viewport.width, bubble.width), top: below }
    };
    Spot {
        left: clamp_axis(spot.left, viewport.width, bubble.width),
        top: clamp_axis(spot.top, viewport.height, bubble.height),
    }
}

fn js_round(value: f64) -> f64 {
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 { 0.0_f64.copysign(value) } else { rounded }
}

#[inline(never)]
pub fn css_pixels(spot: Spot) -> Spot {
    Spot { left: js_round(spot.left), top: js_round(spot.top) }
}
