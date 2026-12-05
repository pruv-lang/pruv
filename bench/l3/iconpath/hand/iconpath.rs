// LMAP-GY. Byte cursors walk borrowed UTF-8 without allocating.
#[derive(Clone, Copy)]
struct Decimal {
    end: usize,
    order: i64,
    unit: bool,
    negative: bool,
    zero: bool,
}

fn digit(b: i64) -> bool {
    return 48 <= b && b <= 57;
}
fn letter(b: i64) -> bool {
    return (65 <= b && b <= 90) || (97 <= b && b <= 122);
}
fn hex(b: i64) -> bool {
    return digit(b) || (65 <= b && b <= 70) || (97 <= b && b <= 102);
}

fn skip(s: &str, start: usize, end: usize, comma: bool) -> usize {
    let mut at: usize = start;
    while at < end { // skip
        let b: i64 = s.as_bytes()[at] as i64;
        if !(b == 32 || (9 <= b && b <= 13) || (comma && b == 44)) {
            break;
        }
        at = at + 1;
    }
    return at;
}

fn prefix(s: &str, at: usize, word: &str) -> bool {
    let size: usize = word.len();
    return size <= s.len() - at && s.as_bytes()[at..at + size] == *word.as_bytes();
}

// For a nonzero mantissa, order is the power of ten of its first nonzero
// digit. unit means that digit is 1 and every following digit is 0.
fn scan(s: &str, start: usize, end: usize) -> Decimal {
    let mut at: usize = start;
    let mut negative: bool = false;
    if at < end && (s.as_bytes()[at] as i64 == 43 || s.as_bytes()[at] as i64 == 45) {
        negative = s.as_bytes()[at] as i64 == 45;
        at = at + 1;
    }
    let mut dot: bool = false;
    let mut any: bool = false;
    let mut before: i64 = 0;
    let mut leading: i64 = 0;
    let mut zero: bool = true;
    let mut unit: bool = false;
    while at < end { // mantissa
        let b: i64 = s.as_bytes()[at] as i64;
        if digit(b) {
            any = true;
            if !dot { before = before + 1; }
            if zero {
                if b == 48 {
                    leading = leading + 1;
                } else {
                    zero = false;
                    unit = b == 49;
                }
            } else if b != 48 {
                unit = false;
            }
        } else if b == 46 && !dot {
            dot = true;
        } else {
            break;
        }
        at = at + 1;
    }
    if !any {
        return Decimal { end: start, order: 0, unit: false, negative: false, zero: true };
    }

    let mut exponent: i64 = 0;
    if at < end && (s.as_bytes()[at] as i64 == 69 || s.as_bytes()[at] as i64 == 101) {
        let mut cursor: usize = at + 1;
        let mut minus: bool = false;
        if cursor < end && (s.as_bytes()[cursor] as i64 == 43 || s.as_bytes()[cursor] as i64 == 45) {
            minus = s.as_bytes()[cursor] as i64 == 45;
            cursor = cursor + 1;
        }
        let digits_start: usize = cursor;
        while cursor < end && digit(s.as_bytes()[cursor] as i64) { // exponent
            // Saturation starts above the Pruv string length cap (2^40).
            if exponent < 10000000000000 {
                exponent = exponent * 10 + (s.as_bytes()[cursor] as i64 - 48);
            }
            cursor = cursor + 1;
        }
        if cursor > digits_start { at = cursor; }
        if minus { exponent = -exponent; }
    }
    return Decimal { end: at, order: before - leading - 1 + exponent, unit: unit, negative: negative && !zero, zero: zero };
}

fn within(value: Decimal, power: i64) -> bool {
    return value.zero || value.order < power || (value.order == power && value.unit);
}

fn named(s: &str, suffix: &str) -> bool {
    if s.len() != 16 + suffix.len() { return false; }
    let mut at: usize = 0;
    while at < 16 { // name
        let b: i64 = s.as_bytes()[at] as i64;
        if !(digit(b) || (97 <= b && b <= 102)) { return false; }
        at = at + 1;
    }
    return prefix(s, at, suffix);
}

pub fn pack_name_ok(s: &str) -> bool {
    return named(s, ".json");
}
pub fn notice_name_ok(s: &str) -> bool {
    return named(s, ".txt");
}
pub fn license_ok(s: &str) -> bool {
    return s == "MIT" || s == "ISC" || s == "Apache-2.0" || s == "OFL-1.1"
        || s == "CC0-1.0" || s == "user" || s == "own";
}
pub fn element_ok(s: &str) -> bool {
    return s == "g" || s == "path" || s == "circle" || s == "ellipse" || s == "rect"
        || s == "line" || s == "polyline" || s == "polygon";
}
pub fn attr_code(s: &str) -> i64 {
    if s == "cx" { return 0; }
    if s == "cy" { return 1; }
    if s == "r" { return 2; }
    if s == "rx" { return 3; }
    if s == "ry" { return 4; }
    if s == "x" { return 5; }
    if s == "y" { return 6; }
    if s == "width" { return 7; }
    if s == "height" { return 8; }
    if s == "x1" { return 9; }
    if s == "y1" { return 10; }
    if s == "x2" { return 11; }
    if s == "y2" { return 12; }
    if s == "stroke-width" { return 13; }
    if s == "opacity" { return 14; }
    if s == "stroke-miterlimit" { return 15; }
    if s == "fill-opacity" { return 16; }
    if s == "stroke-opacity" { return 17; }
    if s == "stroke-dashoffset" { return 18; }
    if s == "fill" { return 19; }
    if s == "stroke" { return 20; }
    if s == "stroke-linecap" { return 21; }
    if s == "stroke-linejoin" { return 22; }
    if s == "fill-rule" { return 23; }
    if s == "clip-rule" { return 24; }
    if s == "shape-rendering" { return 25; }
    if s == "vector-effect" { return 26; }
    if s == "d" { return 27; }
    if s == "points" { return 28; }
    if s == "transform" { return 29; }
    if s == "stroke-dasharray" { return 30; }
    return -1;
}
pub fn root_attr_ok(code: i64) -> bool {
    return (13 <= code && code <= 26) || code == 30;
}
pub fn icon_source_bytes() -> i64 { return 16384; }
pub fn icon_elements() -> i64 { return 64; }
pub fn icon_max_depth() -> i64 { return 8; }

pub fn number_ok(s: &str) -> bool {
    let end: usize = s.len();
    let value: Decimal = scan(s, 0, end);
    return end > 0 && value.end == end && within(value, 6);
}

fn list(s: &str, start: usize, end: usize, nonnegative: bool) -> i64 {
    let mut at: usize = skip(s, start, end, true);
    let mut count: i64 = 0;
    while at < end { // list
        let value: Decimal = scan(s, at, end);
        if value.end == at || (nonnegative && value.negative) { return -1; }
        let next: usize = skip(s, value.end, end, true);
        if (next == value.end && next < end) || !within(value, 6) { return -1; }
        count = count + 1;
        at = next;
    }
    return count;
}
pub fn number_list_count(s: &str) -> i64 {
    return list(s, 0, s.len(), false);
}

fn path_args(command: i64) -> i64 {
    if command == 109 || command == 108 || command == 116 { return 2; }
    if command == 104 || command == 118 { return 1; }
    if command == 99 { return 6; }
    if command == 115 || command == 113 { return 4; }
    if command == 97 { return 7; }
    if command == 122 { return 0; }
    return -1;
}
pub fn path_data_ok(s: &str) -> bool {
    let end: usize = s.len();
    if end == 0 || end > 16384 { return false; }
    let mut at: usize = skip(s, 0, end, true);
    let mut first: bool = true;
    while at < end { // commands
        let mut command: i64 = s.as_bytes()[at] as i64;
        if 65 <= command && command <= 90 { command = command + 32; }
        let count: i64 = path_args(command);
        if count < 0 || (first && command != 109) { return false; }
        first = false;
        at = at + 1;
        if count == 0 {
            at = skip(s, at, end, true);
        } else {
            let mut repeat: bool = true;
            while repeat { // groups
                let mut index: i64 = 0;
                while index < count { // args
                    at = skip(s, at, end, true);
                    if at == end { return false; }
                    if command == 97 && (index == 3 || index == 4) {
                        let flag: i64 = s.as_bytes()[at] as i64;
                        if flag != 48 && flag != 49 { return false; }
                        at = at + 1;
                    } else {
                        let value: Decimal = scan(s, at, end);
                        if value.end == at || !within(value, 6) { return false; }
                        at = value.end;
                    }
                    index = index + 1;
                }
                at = skip(s, at, end, true);
                repeat = at < end && !letter(s.as_bytes()[at] as i64);
            }
        }
    }
    return !first;
}

pub fn transform_ok(s: &str) -> bool {
    let end: usize = s.len();
    if end > 512 { return false; }
    let mut at: usize = 0;
    let mut any: bool = false;
    while at < end { // transforms
        at = skip(s, at, end, false);
        if at == end { return any; }
        let mut kind: i64 = 0;
        if prefix(s, at, "matrix") {
            at = at + 6;
        } else if prefix(s, at, "translate") {
            kind = 1;
            at = at + 9;
        } else if prefix(s, at, "scale") {
            kind = 1;
            at = at + 5;
        } else if prefix(s, at, "rotate") {
            kind = 2;
            at = at + 6;
        } else {
            return false;
        }
        at = skip(s, at, end, false);
        if at == end || s.as_bytes()[at] as i64 != 40 { return false; }
        at = at + 1;
        let start: usize = at;
        while at < end && s.as_bytes()[at] as i64 != 41 { // inner
            if s.as_bytes()[at] as i64 == 40 { return false; }
            at = at + 1;
        }
        if at == end { return false; }
        let count: i64 = list(s, start, at, false);
        if !((kind == 0 && count == 6)
            || (kind == 1 && (count == 1 || count == 2))
            || (kind == 2 && (count == 1 || count == 3))) {
            return false;
        }
        at = skip(s, at + 1, end, false);
        if at < end && s.as_bytes()[at] as i64 == 44 { at = at + 1; }
        any = true;
    }
    return any;
}

fn hex_color(s: &str) -> bool {
    let end: usize = s.len();
    if !(end == 4 || end == 5 || end == 7 || end == 9) || s.as_bytes()[0] as i64 != 35 {
        return false;
    }
    let mut at: usize = 1;
    while at < end { // color
        if !hex(s.as_bytes()[at] as i64) { return false; }
        at = at + 1;
    }
    return true;
}
pub fn attr_ok(code: i64, s: &str) -> bool {
    let end: usize = s.len();
    if end > 16384 { return false; }
    if 0 <= code && code <= 18 {
        let start: usize = skip(s, 0, end, false);
        let value: Decimal = scan(s, start, end);
        if value.end == start || skip(s, value.end, end, false) != end { return false; }
        let opacity: bool = code == 14 || code == 16 || code == 17;
        let nonnegative: bool = opacity || code == 2 || code == 3 || code == 4 || code == 7
            || code == 8 || code == 13 || code == 15;
        if nonnegative && value.negative { return false; }
        if opacity { return within(value, 0); }
        return within(value, 6);
    }
    if (code == 19 || code == 20) && hex_color(s) { return true; }
    if code == 30 { return list(s, 0, end, true) > 0; }
    if code == 19 || code == 20 { return s == "none" || s == "currentColor"; }
    if code == 21 { return s == "butt" || s == "round" || s == "square"; }
    if code == 22 { return s == "miter" || s == "round" || s == "bevel"; }
    if code == 23 || code == 24 { return s == "nonzero" || s == "evenodd"; }
    if code == 25 {
        return s == "auto" || s == "optimizeSpeed" || s == "crispEdges" || s == "geometricPrecision";
    }
    if code == 26 { return s == "none" || s == "non-scaling-stroke"; }
    if code == 27 { return path_data_ok(s); }
    if code == 28 {
        let count: i64 = list(s, 0, end, false);
        return count >= 2 && count % 2 == 0;
    }
    if code == 29 { return transform_ok(s); }
    return false;
}

pub fn el_step(left: i64, depth: i64, is_known: bool, is_group: bool, has_children: bool) -> i64 {
    let remaining: i64 = left - 1;
    if !is_known || remaining < 0 || (has_children && (!is_group || depth + 1 > 8)) {
        return -1;
    }
    return remaining;
}

pub fn view_box_ok(x: f64, y: f64, w: f64, h: f64) -> bool {
    return x.abs() <= 1000000.0 && y.abs() <= 1000000.0
        && w.abs() <= 1000000.0 && h.abs() <= 1000000.0 && w > 0.0 && h > 0.0;
}
pub fn src_ok(src: i64, source_count: i64) -> bool {
    return 0 <= src && src < source_count;
}
