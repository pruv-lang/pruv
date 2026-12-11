pub fn displacement(
    item_left: f64,
    item_right: f64,
    item_width: f64,
    box_left: f64,
    box_right: f64,
    box_width: f64,
) -> f64 {
    if item_right > box_right + 1.0 || item_width > box_width {
        item_right - box_right
    } else if item_left < box_left - 1.0 {
        item_left - box_left
    } else {
        0.0
    }
}

pub fn should_scroll(delta: f64) -> bool {
    delta.abs() > 1.0
}
