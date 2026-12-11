pub fn sidebar_max_width(viewport: f64, docked: bool, panel_open: bool) -> f64 {
    if viewport <= 640.0 {
        return (viewport * 0.85).floor().min(320.0);
    }

    let mut max = (viewport * 0.5).floor();
    if docked {
        let panel = if panel_open { 320.0 } else { 0.0 };
        max = max.min(viewport - 360.0 - panel).max(220.0);
    }
    max
}

pub fn clamp_sidebar_width(width: f64, viewport: f64, docked: bool, panel_open: bool) -> f64 {
    let max = sidebar_max_width(viewport, docked, panel_open);
    let min = 220.0_f64.min(max);
    // Match CSS pixel rounding, including ties toward positive infinity.
    let floor = width.floor();
    let rounded = if width - floor >= 0.5 { floor + 1.0 } else { floor };
    let rounded = if rounded == 0.0 { rounded.copysign(width) } else { rounded };
    rounded.min(max).max(min)
}
