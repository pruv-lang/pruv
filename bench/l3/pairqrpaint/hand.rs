use qr_host::{fill_rect, is_dark, scale, set_color};

pub fn paint(matrix: u64, count: usize, size: usize, cell: usize, device_scale: usize, canvas: u64) {
    scale(canvas, device_scale, device_scale);
    set_color(canvas, "#ffffff");
    fill_rect(canvas, 0, 0, size, size);
    set_color(canvas, "#000000");
    for y in 0..count {
        for x in 0..count {
            if is_dark(matrix, y, x) {
                fill_rect(canvas, (x + 4) * cell, (y + 4) * cell, cell, cell);
            }
        }
    }
}
