pub fn fallback_end(scroll_height: f64, sent_room: f64) -> f64 {
    scroll_height - sent_room
}

pub fn measured_end(
    scroll_top: f64,
    element_top: f64,
    scroller_top: f64,
    heights: &[f64],
    padding: f64,
) -> f64 {
    let mut end = (scroll_top + element_top) - scroller_top;
    for &height in heights {
        end += height;
    }
    end + padding
}
