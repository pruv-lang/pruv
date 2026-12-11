use menutriangle_host::{owner_left, submenu_bounds, submenu_open};

#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy)]
pub struct Owner {
    pub id: i64,
}

#[derive(Clone, Copy)]
pub struct Submenu {
    pub id: i64,
}

fn side(p1: Point, p2: Point, p3: Point) -> f64 {
    (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
}

fn same_side(d1: f64, d2: f64, d3: f64) -> bool {
    let negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(negative && positive)
}

pub fn in_safe_triangle(
    from: Point,
    to: Point,
    owner: Option<Owner>,
    submenu: Option<Submenu>,
) -> bool {
    let owner = match owner {
        Some(value) => value,
        None => return false,
    };
    let submenu = match submenu {
        Some(value) => value,
        None => return false,
    };
    triangle_when_open(from, to, owner, submenu, submenu_open(submenu.id))
}

fn triangle_when_open(from: Point, to: Point, owner: Owner, submenu: Submenu, open: bool) -> bool {
    if !open {
        return false;
    }
    let owner_left = owner_left(owner.id);
    let (left, right, top, bottom) = submenu_bounds(submenu.id);
    let near_x = if left >= owner_left { left } else { right };
    let a = Point { x: near_x, y: top };
    let b = Point {
        x: near_x,
        y: bottom,
    };
    let d1 = side(to, from, a);
    let d2 = side(to, a, b);
    let d3 = side(to, b, from);
    same_side(d1, d2, d3)
}
