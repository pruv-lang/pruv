pub fn normalize(mode: u32, delta: f64) -> f64 {
    let unit = if mode == 1 {
        40.0
    } else if mode == 2 {
        800.0
    } else {
        1.0
    };
    delta * unit
}
