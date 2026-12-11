pub fn record_dot() -> Vec<u8> {
    let size = 32_usize;
    let mut bitmap = vec![0; size * size * 4];
    let radius = size as f64 / 2.0 - 3.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f64 + 0.5 - size as f64 / 2.0;
            let dy = y as f64 + 0.5 - size as f64 / 2.0;
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let at = (y * size + x) * 4;
            bitmap[at] = 0x30;
            bitmap[at + 1] = 0x3b;
            bitmap[at + 2] = 0xff;
            bitmap[at + 3] = 0xff;
        }
    }
    bitmap
}
