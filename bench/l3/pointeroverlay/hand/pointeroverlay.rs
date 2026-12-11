#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub at: Point,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy)]
pub struct Size {
    pub page_w: f64,
    pub page_h: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy)]
pub enum Action {
    Move,
    Click,
    Type,
    Scroll,
    Press,
}

#[derive(Clone, Copy)]
pub struct Sample {
    pub at: Point,
    pub action: Action,
    pub rect: Option<Rect>,
}

#[derive(Clone, Copy)]
pub struct Previous {
    pub last: Option<Sample>,
    pub shown_at: Option<Point>,
    pub hidden: bool,
    pub idle: bool,
    pub box_hidden: bool,
}

pub enum BoxUpdate {
    Keep,
    Hide,
    Show(Rect),
}

pub struct Projection {
    pub last: Sample,
    pub shown_at: Point,
    pub cursor: Point,
    pub motion_from: Option<Point>,
    pub box_update: BoxUpdate,
}

fn scale_of(size: Size) -> Option<Point> {
    if size.page_w > 0.0 && size.page_h > 0.0 && size.w > 0.0 && size.h > 0.0 {
        Some(Point { x: size.w / size.page_w, y: size.h / size.page_h })
    } else {
        None
    }
}

fn clamp_to(value: f64, high: f64) -> f64 {
    if value.is_nan() {
        return value;
    }
    if value <= 0.0 {
        return 0.0;
    }
    value.min(high)
}

fn js_round(value: f64) -> f64 {
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 { rounded.copysign(value) } else { rounded }
}

fn translate(at: Point) -> Point {
    Point { x: js_round(at.x), y: js_round(at.y) }
}

fn min_extent(value: f64) -> f64 {
    let rounded = js_round(value);
    if rounded < 2.0 { 2.0 } else { rounded }
}

fn put_box(rect: Option<Rect>, scale: Point) -> BoxUpdate {
    let Some(rect) = rect else { return BoxUpdate::Hide };
    BoxUpdate::Show(Rect {
        at: translate(Point { x: rect.at.x * scale.x, y: rect.at.y * scale.y }),
        w: min_extent(rect.w * scale.x),
        h: min_extent(rect.h * scale.y),
    })
}

fn project(at: Point, size: Size, scale: Point) -> Point {
    Point { x: clamp_to(at.x * scale.x, size.w), y: clamp_to(at.y * scale.y, size.h) }
}

#[inline(never)]
pub fn place(previous: Previous, at: Sample, size: Option<Size>, draw_box: bool) -> Option<Projection> {
    let Some(size) = size else { return None };
    let Some(scale) = scale_of(size) else { return None };
    let to = project(at.at, size, scale);
    let cursor = translate(to);
    let motion_from = if let Some(shown) = previous.shown_at {
        if !previous.hidden && !previous.idle { Some(translate(shown)) } else { None }
    } else {
        None
    };
    let box_update = match at.action {
        Action::Type => {
            if draw_box && at.rect.is_some() { put_box(at.rect, scale) } else { BoxUpdate::Keep }
        }
        _ => BoxUpdate::Hide,
    };
    Some(Projection { last: at, shown_at: to, cursor, motion_from, box_update })
}

#[inline(never)]
pub fn resize_projection(previous: Previous, size: Option<Size>) -> Option<Projection> {
    let Some(size) = size else { return None };
    let Some(scale) = scale_of(size) else { return None };
    let Some(last) = previous.last else { return None };
    if previous.hidden {
        return None;
    }
    let to = project(last.at, size, scale);
    let cursor = translate(to);
    let box_update = if previous.box_hidden { BoxUpdate::Keep } else { put_box(last.rect, scale) };
    Some(Projection { last, shown_at: to, cursor, motion_from: None, box_update })
}
