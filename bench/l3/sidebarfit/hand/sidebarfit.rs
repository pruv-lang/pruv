const CHIP_GAP: f64 = 4.0;

// A wrap exceeds the pinned one-row budget immediately.
pub fn fits(widths: &[f64], available: f64) -> bool {
    let mut occupied = 0.0;
    for &width in widths {
        if occupied == 0.0 {
            occupied = width;
        } else if occupied + CHIP_GAP + width > available - 0.5 {
            return false;
        } else {
            // The source groups the gap and width before adding to the accumulator.
            occupied += CHIP_GAP + width;
        }
    }
    true
}
