const PIXELS: i64 = 1560 * 920;

fn push_strip(mut out: Vec<i64>, edge: i64, x: i64, y: i64, w: i64, h: i64) -> Vec<i64> {
    out.push(edge);
    out.push(x);
    out.push(y);
    out.push(w);
    out.push(h);
    out
}

pub fn reserved_strips(bx: i64, by: i64, bw: i64, bh: i64, wx: i64, wy: i64, ww: i64, wh: i64) -> Vec<i64> {
    let top = wy - by;
    let bottom = by + bh - (wy + wh);
    let left = wx - bx;
    let right = bx + bw - (wx + ww);
    let mut out = Vec::with_capacity(20);
    if top > 0 { out = push_strip(out, 0, bx, by, bw, top); }
    if bottom > 0 { out = push_strip(out, 1, bx, wy + wh, bw, bottom); }
    if left > 0 { out = push_strip(out, 2, bx, wy, left, wh); }
    if right > 0 { out = push_strip(out, 3, wx + ww, wy, right, wh); }
    out
}

fn units(byte: u8) -> i64 {
    if byte >= 240 { return 2; }
    if byte >= 128 && byte < 192 { return 0; }
    1
}

fn utf16_len(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let mut i: usize = 0;
    let mut count = 0;
    while i < bytes.len() {
        count += units(bytes[i]);
        i += 1;
    }
    count
}

fn id_ok(text: &str) -> bool {
    let count = utf16_len(text);
    count > 0 && count <= 512
}

fn edge_code(strip: &str) -> i64 {
    if strip == "top" { return 0; }
    if strip == "bottom" { return 1; }
    if strip == "left" { return 2; }
    if strip == "right" { return 3; }
    -1
}

fn allowed_key(group: i64, key: &str) -> bool {
    if group == 4 {
        return key == "x" || key == "y" || key == "width" || key == "height";
    }
    if key == "kind" { return true; }
    if group == 1 { return key == "windowId"; }
    key == "displayId" || (group == 3 && (key == "rect" || key == "strip"))
}

fn only_keys(group: i64, keys: &[String]) -> bool {
    let mut i: usize = 0;
    while i < keys.len() {
        if !allowed_key(group, &keys[i]) { return false; }
        i += 1;
    }
    true
}

pub fn parse_target(object: bool, kind: i64, keys: &[String], window_type: i64, window_id: &str,
                    display_type: i64, display_id: &str, strip_type: i64, strip: &str,
                    rect_type: i64, rect_keys: &[String], finite: bool) -> i64 {
    if !object { return 0; }
    if kind == 1 {
        if !only_keys(1, keys) || window_type != 1 || !id_ok(window_id) { return 0; }
        return 2;
    }
    if kind != 2 && kind != 3 { return 0; }
    if display_type != 0 && (display_type != 1 || !id_ok(display_id)) { return 0; }
    if kind == 2 {
        if !only_keys(2, keys) { return 0; }
        return 3;
    }
    if !only_keys(3, keys) { return 0; }
    if (rect_type == 0) == (strip_type == 0) { return 1; }
    if strip_type != 0 {
        if strip_type != 1 || edge_code(strip) < 0 { return 0; }
        return 4;
    }
    if rect_type != 1 || !only_keys(4, rect_keys) || !finite { return 0; }
    5
}

pub fn fill_rect(data: &mut [u8], x: i64, y: i64, width: i64, height: i64, r: u8, g: u8, b: u8) {
    let mut row = y;
    while row < y + height {
        let start = row * 1560 + x;
        // Clip the linear pixel address, including row spill.
        let mut pixel = if start < 0 { 0 } else { start };
        let stop = if start + width > PIXELS { PIXELS } else { start + width };
        while pixel < stop {
            let at = (4 * pixel) as usize;
            data[at] = r;
            data[at + 1] = g;
            data[at + 2] = b;
            data[at + 3] = 255;
            pixel += 1;
        }
        row += 1;
    }
}

pub fn text_width(text: &str) -> i64 {
    utf16_len(text) * 12 - 2
}

fn glyph_code(byte: u8) -> i64 {
    if byte >= 48 && byte <= 57 { return i64::from(byte) - 48; }
    if byte == 58 { return 10; }
    if byte == 46 { return 11; }
    -1
}

fn glyph_row(glyph: i64, row: i64) -> i64 {
    let rows = [
        14, 17, 19, 21, 25, 17, 14,
        4, 12, 4, 4, 4, 4, 14,
        14, 17, 1, 2, 4, 8, 31,
        30, 1, 1, 14, 1, 1, 30,
        2, 6, 10, 18, 31, 2, 2,
        31, 16, 30, 1, 1, 17, 14,
        6, 8, 16, 30, 17, 17, 14,
        31, 1, 2, 4, 8, 8, 8,
        14, 17, 17, 14, 17, 17, 14,
        14, 17, 17, 15, 1, 2, 12,
        0, 4, 4, 0, 4, 4, 0,
        0, 0, 0, 0, 0, 12, 12,
    ];
    rows[(glyph * 7 + row) as usize]
}

pub fn draw_text(data: &mut [u8], x: i64, y: i64, text: &str) {
    let bytes = text.as_bytes();
    let mut i: usize = 0;
    let mut left = x;
    while i < bytes.len() {
        let byte = bytes[i];
        if units(byte) != 0 {
            let glyph = glyph_code(byte);
            if glyph >= 0 {
                let mut row = 0;
                while row < 7 {
                    let bits = glyph_row(glyph, row);
                    let mut col = 0;
                    let mut mask = 16;
                    while col < 5 {
                        if bits / mask % 2 == 1 {
                            fill_rect(data, left + col * 2, y + row * 2, 2, 2, 255, 255, 255);
                        }
                        mask /= 2;
                        col += 1;
                    }
                    row += 1;
                }
            }
            left += 12;
        }
        i += 1;
    }
}

fn floor_half(n: i64) -> i64 {
    if n < 0 { return -((-n + 1) / 2); }
    n / 2
}

fn decimal_len(number: i64) -> i64 {
    // Track magnitude minus one to represent the smallest i64.
    let mut n = if number < 0 { -(number + 1) } else { number - 1 };
    let mut digits = if number < 0 { 2 } else { 1 };
    while n >= 9 && digits < 20 {
        n = (n - 9) / 10;
        digits += 1;
    }
    digits
}

pub fn sheet_layout(labels: &[String], numbers: &[i64]) -> Vec<i64> {
    let count = labels.len();
    if count == 0 || count > 4 || numbers.len() != count { return Vec::new(); }
    let mut out = Vec::with_capacity(count * 9);
    let mut i: i64 = 0;
    while i < count as i64 {
        let left = 8 + (i % 2) * 776;
        let top = 8 + (i / 2) * 460;
        let strip = top + 432;
        out.push(left);
        out.push(top);
        out.push(strip);
        out.push(left + floor_half(768 - text_width(&labels[i as usize])));
        out.push(strip + 3);
        out.push(decimal_len(numbers[i as usize]) * 12 + 6);
        out.push(22);
        out.push(left + 4);
        out.push(top + 4);
        i += 1;
    }
    out
}
