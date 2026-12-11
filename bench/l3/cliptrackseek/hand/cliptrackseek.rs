pub fn seek_seconds(client_x: f64, left: f64, width: f64, duration_ms: f64) -> f64 {
    let fraction = if width > 0.0 {
        let position = (client_x - left) / width;
        if position > 0.0 {
            if position < 1.0 { position } else { 1.0 }
        } else {
            0.0
        }
    } else {
        0.0
    };
    fraction * duration_ms / 1000.0
}
