const REPLY_MIN: i64 = 200;

#[derive(Clone, Copy)]
pub struct Layout {
    pub has_prompt: bool,
    pub has_main: bool,
    pub min: f64,
    pub main_height: f64,
    pub main_bottom: f64,
    pub textarea_height: f64,
    pub has_area: bool,
    pub area_top: f64,
    pub area_bottom: f64,
    pub margin: f64,
    pub has_view: bool,
    pub view_top: f64,
    pub view_height: f64,
}

#[derive(Clone, Copy)]
pub struct Bounds {
    pub min: f64,
    pub max: f64,
}

fn layout_bounds(layout: Layout) -> Option<Bounds> {
    if !layout.has_prompt || !layout.has_main || layout.min == 0.0 || layout.min.is_nan() {
        return None;
    }
    if layout.main_height == 0.0 || layout.main_height.is_nan() {
        return None;
    }
    let mut slack = 0.0;
    if layout.has_area {
        let mut margin = layout.margin;
        if margin.is_nan() || margin == 0.0 {
            margin = 0.0;
        }
        let area_bottom = layout.area_bottom + margin;
        slack = layout.main_bottom - area_bottom;
        if layout.has_view && layout.view_top < layout.area_top {
            slack += layout.view_height - REPLY_MIN as f64;
        }
    }
    let max = (layout.textarea_height + slack).floor();
    return Some(Bounds { min: layout.min, max: layout.min.max(max) });
}

pub fn clamp_to(value: f64, bounds: Bounds) -> f64 {
    return bounds.max.min(bounds.min.max(value)).round();
}

#[derive(Clone, Copy)]
pub struct Judgment {
    pub present: bool,
    pub min: f64,
    pub max: f64,
    pub height: f64,
}

pub fn judge_bounds(layout: Layout, value: f64) -> Judgment {
    match layout_bounds(layout) {
        Some(bounds) => {
            let height = clamp_to(value, bounds);
            return Judgment { present: true, min: bounds.min, max: bounds.max, height: height };
        }
        None => {
            return Judgment { present: false, min: 0.0, max: 0.0, height: 0.0 };
        }
    }
}
