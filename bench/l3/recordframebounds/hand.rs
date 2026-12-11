#[derive(Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub fn same_rect(a: Option<Rect>, b: Option<Rect>) -> bool {
    let Some(a) = a else { return false };
    let Some(b) = b else { return false };
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height
}

pub fn intersects(target: Rect, bounds: Rect) -> bool {
    i64::from(target.x) < i64::from(bounds.x) + i64::from(bounds.width)
        && i64::from(target.x) + i64::from(target.width) > i64::from(bounds.x)
        && i64::from(target.y) < i64::from(bounds.y) + i64::from(bounds.height)
        && i64::from(target.y) + i64::from(target.height) > i64::from(bounds.y)
}
