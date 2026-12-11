fn hex_digit(byte: i64) -> i64 {
    if byte <= 57 {
        return byte - 48;
    }
    return byte - 87;
}

fn to_rgb(hex: &str) -> [f64; 3] {
    let bytes = hex.as_bytes();
    return [
        (16 * hex_digit(bytes[1] as i64) + hex_digit(bytes[2] as i64)) as f64,
        (16 * hex_digit(bytes[3] as i64) + hex_digit(bytes[4] as i64)) as f64,
        (16 * hex_digit(bytes[5] as i64) + hex_digit(bytes[6] as i64)) as f64,
    ];
}

pub fn to_linear(channel: f64) -> f64 {
    let value = channel / 255.0;
    if value <= 0.04045 {
        return value / 12.92;
    }
    return ((value + 0.055) / 1.055).powf(2.4);
}

fn luminance(rgb: [f64; 3]) -> f64 {
    return 0.2126 * to_linear(rgb[0]) + 0.7152 * to_linear(rgb[1]) + 0.0722 * to_linear(rgb[2]);
}

fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let x = luminance(a);
    let y = luminance(b);
    return (x.max(y) + 0.05) / (x.min(y) + 0.05);
}

fn mix(front: [f64; 3], amount: f64, base: [f64; 3]) -> [f64; 3] {
    return [
        front[0] * amount + base[0] * (1.0 - amount),
        front[1] * amount + base[1] * (1.0 - amount),
        front[2] * amount + base[2] * (1.0 - amount),
    ];
}

pub fn weakest(hex: &str, dark: bool) -> f64 {
    let bg_hex = if dark { "#161b22" } else { "#f2f2f0" };
    let raised_hex = if dark { "#21262d" } else { "#e7e7e3" };
    let amount = if dark { 0.2 } else { 0.16 };
    let color = to_rgb(hex);
    let bg = to_rgb(bg_hex);
    let tint = mix(color, amount, bg);
    let bg_ratio = ratio(color, bg);
    let raised_ratio = ratio(color, to_rgb(raised_hex));
    let tint_ratio = ratio(color, tint);
    let least = bg_ratio.min(raised_ratio).min(tint_ratio);
    if dark {
        return least.min(ratio(to_rgb("#0d1117"), color));
    }
    return least;
}

// Judge adapters expose internal fixed arrays without adding a production ABI.
pub fn judge_rgb(hex: &str, channel: i64) -> f64 {
    return to_rgb(hex)[channel as usize];
}

pub fn judge_luminance(red: f64, green: f64, blue: f64) -> f64 {
    return luminance([red, green, blue]);
}

pub fn judge_ratio(a: &str, b: &str) -> f64 {
    return ratio(to_rgb(a), to_rgb(b));
}

pub fn judge_mix(front: &str, amount: f64, base: &str, channel: i64) -> f64 {
    return mix(to_rgb(front), amount, to_rgb(base))[channel as usize];
}
