#[derive(Clone, Copy)]
pub enum PlacementMode {
    Reset,
    Measure,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

#[derive(Clone, Copy)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub viewport: Viewport,
    pub requested_width: f64,
}

#[derive(Clone, Copy)]
pub struct PanelSize {
    pub width: i64,
    pub height: i64,
}

#[derive(Clone, Copy)]
pub struct Coordinates {
    pub top: f64,
    pub left: f64,
}

pub fn begin(has_anchor: bool) -> PlacementMode {
    if has_anchor {
        return PlacementMode::Measure;
    }
    PlacementMode::Reset
}

fn round_js(value: f64) -> f64 {
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    if rounded == 0.0 {
        return 0.0_f64.copysign(value);
    }
    rounded
}

pub fn prepare(rect: Rect, view: Option<Viewport>) -> Layout {
    let viewport = match view {
        Some(dimensions) => dimensions,
        None => Viewport {
            width: rect.right,
            height: rect.bottom,
        },
    };
    let requested_width = round_js((viewport.width - 16.0).min(320.0));
    Layout {
        viewport,
        requested_width,
    }
}

pub fn coordinates(rect: Rect, viewport: Viewport, measured: PanelSize) -> Coordinates {
    let width = measured.width as f64;
    let height = measured.height as f64;
    let below = rect.bottom + 4.0;
    let top = if below + height <= viewport.height - 8.0 {
        below
    } else {
        rect.top - 4.0 - height
    };
    let clamped_top = top.min(viewport.height - height - 8.0).max(8.0);
    let clamped_left = rect.left.min(viewport.width - width - 8.0).max(8.0);
    Coordinates {
        top: round_js(clamped_top),
        left: round_js(clamped_left),
    }
}
