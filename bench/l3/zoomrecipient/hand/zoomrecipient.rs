// These stages let the host keep the winner alive and defer Electron observations.
pub fn can_probe(closed: bool, suspended: bool, leased: bool) -> bool {
    !closed && !suspended && !leased
}

pub fn can_read_shown(destroyed: bool) -> bool {
    !destroyed
}

pub fn replaces(last_used: f64, winner_used: f64) -> bool {
    last_used > winner_used
}

pub fn needs_focus(active: bool) -> bool {
    !active
}

pub fn needs_host(has_bounds: bool, covered: bool, has_host: bool) -> bool {
    has_bounds && !covered && has_host
}

#[derive(Clone, Copy)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn hit(bounds: Bounds, origin_x: f64, origin_y: f64, point_x: f64, point_y: f64) -> bool {
    let x = point_x - origin_x;
    let y = point_y - origin_y;
    x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
}
