// LMAP-PX hand Rust (written first; ../root.pruv copies this shape). Lair 15d7f777
// src/desktop/browser/remote-view.ts, the pure decisions of the remote browser view:
//   constants (20-31)                      -> shot_side_min, shot_side_max, shot_quality, emu_slack, text_chunk_max
//   jpegSize (44-62)                       -> jpeg_size
//   fitParkedEmulation (201-207)           -> emu_dsf_milli, emu_keep
//   remoteCapture (266, 277)               -> shot_side, jpeg_fit
//   remoteInput (303-313, 326, 342-377)    -> input_flags, text_verdict, text_chunk_end, modifier_bits,
//                                             key_decision, click_count, mouse_plan, finite_or_zero,
//                                             viewport_ok, unit, unit_scale
//   remotePickAt / remoteCrop (432-434, 451-453) -> pick_box, crop_css
// Positions are `usize`; bytes stay `u8` (never widened to i64 in the walks).
#![allow(dead_code)]

pub const fn shot_side_min() -> i64 { 1280 }
pub const fn shot_side_max() -> i64 { 2560 }
pub const fn shot_quality(has_view: bool) -> i64 { if has_view { 80 } else { 70 } }
pub const fn emu_slack() -> i64 { 4 }
pub const fn text_chunk_max() -> i64 { 2000 }

// ------------------------------------------------------------------ jpegSize
// Node's base64 decoder on a JavaScript string: it reads the low byte of each UTF-16 unit, skips those that are not
// in the alphabet, accepts '-' and '_', stops at '=', and only the first 4096 UTF-16 units are read.
fn b64_value(b: u8) -> u8 {
    if b >= 65 && b <= 90 { return b - 65; }
    if b >= 97 && b <= 122 { return b - 71; }
    if b >= 48 && b <= 57 { return b + 4; }
    if b == 43 || b == 45 { return 62; }
    if b == 47 || b == 95 { return 63; }
    if b == 61 { return 65; }
    64
}

/// 0 when there is no size, else width * 65536 + height.
pub fn jpeg_size(base64: &str) -> i64 {
    let mut buf = [0u8; 3072];
    let bytes = base64.as_bytes();
    let mut n: usize = 0;
    let mut units: usize = 0;
    let mut acc: i64 = 0;
    let mut bits: i64 = 0;
    let mut i: usize = 0;
    let mut stop = false;
    while i < bytes.len() && !stop {
        let b = bytes[i];
        let mut width: usize = 1;
        if b >= 240 { width = 4; } else if b >= 224 { width = 3; } else if b >= 192 { width = 2; }
        if i + width > bytes.len() { break; }
        // The low byte of each UTF-16 unit of the character is what the decoder reads.
        let mut count: usize = 1;
        let mut first = b as i64;
        let mut second: i64 = 0;
        if b >= 240 {
            let (b1, b2, b3) = (bytes[i + 1] as i64, bytes[i + 2] as i64, bytes[i + 3] as i64);
            first = ((((b as i64) & 7) << 8) + ((b1 & 63) << 2) + ((b2 & 63) >> 4) + 192) & 255;
            second = (((b2 & 3) << 6) + (b3 & 63)) & 255;
            count = 2;
        } else if b >= 224 {
            first = ((((bytes[i + 1] as i64) & 3) << 6) + ((bytes[i + 2] as i64) & 63)) & 255;
        } else if b >= 192 {
            first = ((((b as i64) & 3) << 6) + ((bytes[i + 1] as i64) & 63)) & 255;
        } else if b >= 128 {
            count = 0;
        }
        let mut j: usize = 0;
        while j < count && !stop {
            if units >= 4096 {
                stop = true;
            } else {
                units += 1;
                let mut low = first;
                if j == 1 { low = second; }
                let v = b64_value(low as u8);
                if v == 65 {
                    stop = true;
                } else if v < 64 {
                    acc = ((acc << 6) | v as i64) & 8191;
                    bits += 6;
                    if bits >= 8 {
                        bits -= 8;
                        buf[n] = ((acc >> bits) & 255) as u8;
                        n += 1;
                    }
                }
            }
            j += 1;
        }
        i += width;
    }
    if n < 4 || buf[0] != 255 || buf[1] != 216 { return 0; }
    let mut at: usize = 2;
    while at + 4 <= n {
        if buf[at] != 255 { return 0; }
        let marker = buf[at + 1];
        if marker == 255 { at += 1; continue; }
        if marker == 192 || marker == 193 || marker == 194 {
            if at + 9 > n { return 0; }
            let height = ((buf[at + 5] as i64) << 8) | buf[at + 6] as i64;
            let width = ((buf[at + 7] as i64) << 8) | buf[at + 8] as i64;
            if width > 0 && height > 0 { return width * 65536 + height; }
            return 0;
        }
        if marker == 216 || marker == 1 || (marker >= 208 && marker <= 215) { at += 2; continue; }
        at += 2 + (((buf[at + 2] as usize) << 8) | buf[at + 3] as usize);
    }
    0
}

/// The packed size when the JPEG is kept (its long side is within `side` plus the slack), else 0.
pub fn jpeg_fit(base64: &str, side: i64) -> i64 {
    let size = jpeg_size(base64);
    if size == 0 { return 0; }
    let width = size >> 16;
    let height = size & 65535;
    let long = if width > height { width } else { height };
    if long <= side + emu_slack() { size } else { 0 }
}

// ------------------------------------------------------------------ capture side and emulation
/// round(max(view) * scale) clamped to 1280..2560; scale in thousandths.
pub fn shot_side(view_w: i64, view_h: i64, scale_milli: i64) -> i64 {
    let long = if view_w > view_h { view_w } else { view_h };
    let mut rounded = (long * scale_milli + 500) / 1000;
    if rounded < shot_side_min() { rounded = shot_side_min(); }
    if rounded > shot_side_max() { rounded = shot_side_max(); }
    rounded
}

/// The device scale factor in thousandths (dsf clamp 1..2, then the 2560 cap, never below 0.5).
pub fn emu_dsf_milli(css_w: i64, css_h: i64, scale_milli: i64) -> i64 {
    let long = if css_w > css_h { css_w } else { css_h };
    let mut dsf = scale_milli;
    if dsf < 1000 { dsf = 1000; }
    if dsf > 2000 { dsf = 2000; }
    if long * dsf > shot_side_max() * 1000 {
        dsf = (shot_side_max() * 1000 + long / 2) / long;
        if dsf < 500 { dsf = 500; }
    }
    dsf
}

/// 1 when the kept emulation is close enough (4 CSS px, 0.01 scale) that it is not set again.
pub fn emu_keep(kept_w: i64, kept_h: i64, kept_scale_milli: i64, css_w: i64, css_h: i64, dsf_milli: i64) -> i64 {
    let dw = if kept_w > css_w { kept_w - css_w } else { css_w - kept_w };
    let dh = if kept_h > css_h { kept_h - css_h } else { css_h - kept_h };
    let ds = if kept_scale_milli > dsf_milli { kept_scale_milli - dsf_milli } else { dsf_milli - kept_scale_milli };
    if dw <= 4 && dh <= 4 && ds <= 10 { 1 } else { 0 }
}

// ------------------------------------------------------------------ remoteInput
/// kind 0 mouse, 1 wheel, 2 key, 3 text; phase 0 down, 1 up, 2 move (3 none); button 0 none, 1 left, 2 right, 3 middle.
/// bit 0 takeover first, bit 1 note give-back input, bit 2 counts as a touch, bit 3 right press record.
pub fn input_flags(kind: i64, phase: i64, button: i64, has_press: bool) -> i64 {
    let down = kind == 0 && phase == 0;
    let mut flags = 0;
    if down || kind == 2 || kind == 3 { flags |= 1; }
    if !(kind == 0 && phase == 2) { flags |= 2; }
    if down || kind == 1 || kind == 2 || kind == 3 { flags |= 4; }
    if kind == 0 && button == 2 && has_press && phase != 2 { flags |= 8; }
    flags
}

/// -1 when the text has more than `total_max` code points, else the code point count (0 means nothing to send).
pub fn text_verdict(text: &str, total_max: i64) -> i64 {
    let bytes = text.as_bytes();
    let mut points: i64 = 0;
    let mut i: usize = 0;
    while i < bytes.len() {
        if bytes[i] < 128 || bytes[i] >= 192 {
            points += 1;
            if points > total_max { return -1; }
        }
        i += 1;
    }
    points
}

/// The byte offset after up to 2000 code points starting at the byte offset `at`.
pub fn text_chunk_end(text: &str, at: i64) -> i64 {
    let bytes = text.as_bytes();
    let mut i = at as usize;
    let mut points: i64 = 0;
    while i < bytes.len() && points < 2000 {
        let from = i;
        i = from + 1;
        while i < bytes.len() && bytes[i] >= 128 && bytes[i] < 192 { i += 1; }
        points += 1;
    }
    i as i64
}

fn name_bit(name: &str) -> i64 {
    if name == "alt" { return 1; }
    if name == "control" { return 2; }
    if name == "meta" { return 4; }
    if name == "shift" { return 8; }
    0
}

pub fn modifier_bits(names: &[String]) -> i64 {
    let mut bits = 0;
    let mut i = 0;
    while i < names.len() {
        bits |= name_bit(&names[i]);
        i += 1;
    }
    bits
}

fn command_code(key: &str) -> i64 {
    let bytes = key.as_bytes();
    if bytes.len() != 1 { return 0; }
    let mut b = bytes[0];
    if b >= 65 && b <= 90 { b += 32; }
    if b == 97 { return 1; }
    if b == 99 { return 2; }
    if b == 120 { return 3; }
    if b == 122 { return 4; }
    if b == 121 { return 5; }
    0
}

/// bit 0: the key text is sent; bits 1..: the editing command (0 none, 1 selectAll, 2 copy, 3 cut, 4 undo, 5 redo).
pub fn key_decision(bits: i64, has_text: bool, mac: bool, key: &str) -> i64 {
    let text = has_text && bits & 7 == 0;
    let chord = bits & (if mac { 4 } else { 2 }) != 0 && bits & 9 == 0;
    let shifted_redo = mac && bits & 4 != 0 && bits & 3 == 0 && bits & 8 != 0 && command_code(key) == 4;
    let mut command = 0;
    if chord { command = command_code(key); } else if shifted_redo { command = 5; }
    (if text { 1 } else { 0 }) + command * 2
}

/// Math.round of a thousandths value, clamped to 1..3.
pub fn click_count(raw_milli: i64) -> i64 {
    if raw_milli < 500 { return 1; }
    let rounded = (raw_milli + 500) / 1000;
    if rounded > 3 { 3 } else { rounded }
}

/// phase 0 down, 1 up, 2 move; button 0 none, 1 left, 2 right, 3 middle.
/// type (0 pressed, 1 released, 2 moved) | named button << 2 | buttons << 4 | click count << 8.
pub fn mouse_plan(phase: i64, button: i64, click_milli: i64) -> i64 {
    let mut named = button;
    if button == 0 && phase != 2 { named = 1; }
    let mut buttons = 0;
    if phase != 1 {
        if named == 1 { buttons = 1; } else if named == 2 { buttons = 2; } else if named == 3 { buttons = 4; }
    }
    let count = if phase == 2 { 0 } else { click_count(click_milli) };
    phase + named * 4 + buttons * 16 + count * 256
}

// ------------------------------------------------------------------ f64 decisions
pub fn finite_or_zero(value: f64) -> f64 { if value.is_finite() { value } else { 0.0 } }

pub fn viewport_ok(width: f64, height: f64) -> bool {
    width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0
}

pub fn unit(value: f64) -> f64 {
    if !value.is_finite() { return 0.0; }
    if !(value > 0.0) { return 0.0; }
    if value > 1.0 { 1.0 } else { value }
}

pub fn unit_scale(value: f64, extent: f64) -> f64 { unit(value) * extent }

pub struct Box4 { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

fn non_negative(value: f64) -> f64 { if value > 0.0 { value } else { 0.0 } }

/// The 0..1 box of a CSS rect inside the viewport (remotePickAt).
pub fn pick_box(rx: f64, ry: f64, rw: f64, rh: f64, view_w: f64, view_h: f64) -> Box4 {
    let left = unit(rx / view_w);
    let top = unit(ry / view_h);
    Box4 {
        x: left,
        y: top,
        w: non_negative(unit((rx + rw) / view_w) - left),
        h: non_negative(unit((ry + rh) / view_h) - top),
    }
}

fn min_f(a: f64, b: f64) -> f64 { if b < a { b } else { a } }

/// The CSS crop rectangle of a 0..1 rect (remoteCrop).
pub fn crop_css(rx: f64, ry: f64, rw: f64, rh: f64, view_w: f64, view_h: f64) -> Box4 {
    let left = unit(rx);
    let top = unit(ry);
    Box4 {
        x: left * view_w,
        y: top * view_h,
        w: min_f(unit(rw), 1.0 - left) * view_w,
        h: min_f(unit(rh), 1.0 - top) * view_h,
    }
}
