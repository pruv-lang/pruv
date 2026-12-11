#[derive(Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct Placement {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

fn min(a: i64, b: i64) -> i64 {
    if a <= b { return a; }
    return b;
}

fn max(a: i64, b: i64) -> i64 {
    if a >= b { return a; }
    return b;
}

fn band_on_area(y: i32, left: i64, right: i64, area: &Rect) -> bool {
    if y < area.y || (y as i64) + 32 > (area.y as i64) + (area.height as i64) {
        return false;
    }
    return min(right, (area.x as i64) + (area.width as i64)) - max(left, (area.x as i64)) >= 100;
}

pub fn band_fits(bounds: Rect, areas: &[Rect]) -> bool {
    let left: i64 = (bounds.x as i64) + 40;
    let right: i64 = (bounds.x as i64) + (bounds.width as i64) - 40;
    for area in areas.iter() {
        if band_on_area(bounds.y, left, right, area) {
            return true;
        }
    }
    return false;
}

pub fn primary_fit(bounds: Rect, area: Rect) -> Placement {
    let width: i64 = min((bounds.width as i64), (area.width as i64));
    let height: i64 = min((bounds.height as i64), (area.height as i64));
    return Placement {
        x: (area.x as i64) + ((area.width as i64) - width + 1) / 2,
        y: (area.y as i64) + ((area.height as i64) - height + 1) / 2,
        width: width,
        height: height,
    };
}
