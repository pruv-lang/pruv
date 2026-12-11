#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn js_min(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 {
        -(-a + -b)
    } else {
        a.min(b)
    }
}

pub fn drag_rect(start: Point, end: Point) -> Rect {
    Rect {
        x: js_min(start.x, end.x),
        y: js_min(start.y, end.y),
        width: (end.x - start.x).abs(),
        height: (end.y - start.y).abs(),
    }
}
