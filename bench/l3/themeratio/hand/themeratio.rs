#[derive(Clone, Copy)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

#[derive(Clone, Copy)]
pub struct Surface {
    pub lo: Rgba,
    pub hi: Rgba,
}

#[derive(Clone, Copy)]
pub struct GrayRange {
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Copy)]
pub struct ImageLayer {
    pub opacity: f64,
    pub range: Option<GrayRange>,
    pub partial: bool,
}

pub type TargetLayer = ImageLayer;

fn skip_space(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t'..=b'\r') {
        pos += 1;
    }
    pos
}

fn number_end(bytes: &[u8], mut pos: usize, dots: bool) -> usize {
    while pos < bytes.len() {
        let byte = bytes[pos];
        if !(byte.is_ascii_digit() || dots && byte == b'.') {
            break;
        }
        pos += 1;
    }
    pos
}

fn decimal(bytes: &[u8], mut pos: usize, end: usize) -> f64 {
    let mut mantissa = 0_u64;
    let mut scale = 1.0;
    let mut dot = false;
    let mut digit = false;
    while pos < end {
        let byte = bytes[pos];
        if byte == b'.' {
            if dot { return f64::NAN; }
            dot = true;
        } else {
            if mantissa >= 100_000_000_000_000 { return f64::NAN; }
            mantissa = mantissa * 10 + u64::from(byte - b'0');
            digit = true;
            if dot {
                if scale == 1e22 { return f64::NAN; }
                scale *= 10.0;
            }
        }
        pos += 1;
    }
    if digit { mantissa as f64 / scale } else { f64::NAN }
}

fn parse_channels(bytes: &[u8], mut pos: usize, srgb: bool) -> Option<Rgba> {
    let mut channels = [0.0; 3];
    let mut index = 0;
    while index < 3 {
        let end = number_end(bytes, pos, srgb);
        if end == pos { return None; }
        channels[index] = decimal(bytes, pos, end);
        pos = skip_space(bytes, end);
        if index < 2 {
            if srgb {
                if pos == end { return None; }
            } else {
                if bytes.get(pos) != Some(&b',') { return None; }
                pos = skip_space(bytes, pos + 1);
            }
        }
        index += 1;
    }
    let mut alpha = 1.0;
    let separator = if srgb { b'/' } else { b',' };
    if bytes.get(pos) == Some(&separator) {
        pos = skip_space(bytes, pos + 1);
        let end = number_end(bytes, pos, true);
        if end == pos { return None; }
        alpha = decimal(bytes, pos, end);
        pos = skip_space(bytes, end);
    }
    if bytes.get(pos) != Some(&b')') { return None; }
    pos += 1;
    if srgb { pos = skip_space(bytes, pos); }
    if pos != bytes.len() { return None; }
    if srgb {
        return Some(Rgba {
            r: channels[0] * 255.0, g: channels[1] * 255.0, b: channels[2] * 255.0, a: alpha,
        });
    }
    Some(Rgba { r: channels[0], g: channels[1], b: channels[2], a: alpha })
}

fn starts_at(bytes: &[u8], start: usize, prefix: &[u8]) -> bool {
    if prefix.len() > bytes.len() - start { return false; }
    let mut index = 0;
    while index < prefix.len() {
        if bytes[start + index] != prefix[index] { return false; }
        index += 1;
    }
    true
}

pub fn parse_css_color_text(text: &str) -> Option<Rgba> {
    let bytes = text.as_bytes();
    let start = skip_space(bytes, 0);
    if !starts_at(bytes, start, b"color(srgb") { return None; }
    let prefix = start + 10;
    let first = skip_space(bytes, prefix);
    if first == prefix { return None; }
    parse_channels(bytes, first, true)
}

pub fn parse_canvas_rgb(text: &str) -> Option<Rgba> {
    let bytes = text.as_bytes();
    if starts_at(bytes, 0, b"rgb(") {
        return parse_channels(bytes, skip_space(bytes, 4), false);
    }
    if starts_at(bytes, 0, b"rgba(") {
        return parse_channels(bytes, skip_space(bytes, 5), false);
    }
    None
}

fn composite_over(top: Rgba, base: Rgba) -> Rgba {
    let a = top.a;
    Rgba {
        r: top.r * a + base.r * (1.0 - a),
        g: top.g * a + base.g * (1.0 - a),
        b: top.b * a + base.b * (1.0 - a),
        a: 1.0,
    }
}

fn gray(value: f64, opacity: f64) -> Rgba {
    Rgba { r: value, g: value, b: value, a: opacity }
}

fn lower(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { return f64::NAN; }
    if a == 0.0 && b == 0.0 {
        return f64::from_bits(a.to_bits() | b.to_bits());
    }
    a.min(b)
}

fn upper(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { return f64::NAN; }
    if a == 0.0 && b == 0.0 {
        return f64::from_bits(a.to_bits() & b.to_bits());
    }
    a.max(b)
}

pub fn over_image(under: Surface, image: ImageLayer) -> Surface {
    let range = image.range.unwrap_or(GrayRange { min: 0.0, max: 255.0 });
    let lo = composite_over(gray(range.min, image.opacity), under.lo);
    let hi = composite_over(gray(range.max, image.opacity), under.hi);
    if !image.partial { return Surface { lo, hi }; }
    Surface {
        lo: Rgba { r: lower(lo.r, under.lo.r), g: lower(lo.g, under.lo.g), b: lower(lo.b, under.lo.b), a: 1.0 },
        hi: Rgba { r: upper(hi.r, under.hi.r), g: upper(hi.g, under.hi.g), b: upper(hi.b, under.hi.b), a: 1.0 },
    }
}

pub fn single_image_surface(area: Rgba, image: ImageLayer) -> Surface {
    let opaque = Rgba { a: 1.0, ..area };
    over_image(Surface { lo: opaque, hi: opaque }, image)
}

pub fn target_surface(chat_area: Rgba, image: TargetLayer) -> Surface {
    single_image_surface(chat_area, image)
}

fn luminance(color: Rgba) -> f64 {
    fn linear(value: f64) -> f64 {
        let s = value / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    }
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

pub fn worst_ratio(text: Rgba, surface: Surface) -> f64 {
    let base_lo = luminance(surface.lo);
    let base_hi = luminance(surface.hi);
    let ink_lo = luminance(composite_over(text, surface.lo));
    let ink_hi = luminance(composite_over(text, surface.hi));
    if ink_lo <= base_hi && base_lo <= ink_hi { return 1.0; }
    if ink_lo > base_hi {
        (ink_lo + 0.05) / (base_hi + 0.05)
    } else {
        (base_lo + 0.05) / (ink_hi + 0.05)
    }
}

pub fn worst_of(text: Rgba, surfaces: Vec<Surface>) -> f64 {
    let mut worst = f64::INFINITY;
    for surface in surfaces {
        worst = lower(worst, worst_ratio(text, surface));
    }
    worst
}

pub fn round2(value: f64) -> f64 {
    let scaled = value * 100.0;
    let floor = scaled.floor();
    let rounded = if scaled - floor >= 0.5 { floor + 1.0 } else { floor };
    let signed = if rounded == 0.0 { rounded.copysign(scaled) } else { rounded };
    signed / 100.0
}
