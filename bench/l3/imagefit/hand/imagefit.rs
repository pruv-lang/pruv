// LMAP-GQ hand Rust. Limit and extension callees copied from engimages.

const MIB20: i64 = 20971520;

// Whether the engine has an `ENGINE_IMAGE_INPUT` entry.
pub fn has_limit(engine: i64) -> bool {
    engine >= 1 && engine <= 6
}

// The entry's `maxBytes`, -1 without an entry.
pub fn max_bytes(engine: i64) -> i64 {
    if engine == 1 {
        return 3700000;
    }
    if engine == 2 || engine == 4 {
        return MIB20;
    }
    if engine == 3 {
        return 9999999;
    }
    if engine == 5 || engine == 6 {
        return 5000000;
    }
    -1
}

// The entry's `maxTotal`, -1 when absent.
pub fn max_total(engine: i64) -> i64 {
    if engine == 1 {
        return 15000000;
    }
    if engine == 4 {
        return MIB20;
    }
    if engine == 5 || engine == 6 {
        return 20000000;
    }
    -1
}

// The entry's `maxCount`, -1 when absent.
pub fn max_count(engine: i64) -> i64 {
    if engine == 3 {
        return 10;
    }
    -1
}

// The entry's `byPath`.
pub fn by_path(engine: i64) -> bool {
    engine == 2
}

// The entry's `sureVision`.
pub fn sure_vision(engine: i64) -> bool {
    engine == 1 || engine == 2
}

// PNG_JPEG_WEBP_GIF (l23) for claude, codex, kiro, opencode; PNG_JPEG (l24) for qwen, grok.
fn wide_types(engine: i64) -> bool {
    engine >= 1 && engine <= 4
}

// ASCII lower case of a byte (`toLowerCase` on the extension: no non-ASCII char lower-cases to a letter of the table
// extensions, README "Unit choice").
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

// Whether name[at..at + lit.len()] equals the lower-case ASCII `lit` after lower-casing.
fn ext_is(name: &[u8], at: usize, lit: &[u8]) -> bool {
    let mut k: usize = 0;
    while k < lit.len() {
        if lower(name[at + k]) != lit[k] {
            return false;
        }
        k += 1;
    }
    true
}

// A byte range [a, b) of a text.
pub struct Span {
    pub a: i64,
    pub b: i64,
}

// Node posix `path.extname(name)` as a byte range of name (a == b: ''): the last `.` after the last `/` (trailing `/`
// ignored), not when the dot opens the base name (only dots before it) or the base is `..`.
fn ext_span(name: &[u8]) -> Span {
    let mut start_dot: i64 = -1;
    let mut start_part: i64 = 0;
    let mut end: i64 = -1;
    let mut matched_slash = true;
    let mut pre_dot: i64 = 0;
    let mut i: i64 = name.len() as i64 - 1;
    while i >= 0 {
        let c = name[i as usize];
        if c == 47 {
            if !matched_slash {
                start_part = i + 1;
                break;
            }
            i -= 1;
            continue;
        }
        if end == -1 {
            matched_slash = false;
            end = i + 1;
        }
        if c == 46 {
            if start_dot == -1 {
                start_dot = i;
            } else if pre_dot != 1 {
                pre_dot = 1;
            }
        } else if start_dot != -1 {
            pre_dot = -1;
        }
        i -= 1;
    }
    if start_dot == -1 || end == -1 || pre_dot == 0 || (pre_dot == 1 && start_dot == end - 1 && start_dot == start_part + 1) {
        return Span { a: 0, b: 0 };
    }
    Span { a: start_dot, b: end }
}

// The table mime code of the extension of name over both tables (0: not an image extension).
fn ext_code(name: &[u8]) -> i64 {
    let s = ext_span(name);
    let a = s.a as usize;
    let n = s.b - s.a;
    if n == 4 {
        if ext_is(name, a, b".png") {
            return 1;
        }
        if ext_is(name, a, b".jpg") {
            return 2;
        }
        if ext_is(name, a, b".gif") {
            return 4;
        }
        return 0;
    }
    if n == 5 {
        if ext_is(name, a, b".jpeg") {
            return 2;
        }
        if ext_is(name, a, b".webp") {
            return 3;
        }
    }
    0
}

// `limit.types[extname(name).toLowerCase()]` as a mime code, 0 without an entry or outside the engine's table.
pub fn image_mime(engine: i64, name: &str) -> i64 {
    if !has_limit(engine) {
        return 0;
    }
    let m = ext_code(name.as_bytes());
    if m >= 3 && !wide_types(engine) {
        return 0;
    }
    m
}

// takesImage (l58)
pub fn takes_image(engine: i64, name: &str) -> bool {
    image_mime(engine, name) != 0
}


pub fn shrinkable_name(engine: i64, name: &str, has_shrinker: bool) -> bool {
    has_shrinker && has_limit(engine) && !by_path(engine) && ext_code(name.as_bytes()) == 2
}

pub fn first_pass(engine: i64, sizes: &[i64], shrinkable: &[bool]) -> Vec<i64> {
    let mut out = Vec::new();
    if !has_limit(engine) {
        return out;
    }
    let limit = max_bytes(engine);
    let mut i = 0;
    while i < sizes.len() {
        if shrinkable[i] && sizes[i] > limit {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn next_shrink(engine: i64, sizes: &[i64], tried: &[bool], shrinkable: &[bool]) -> i64 {
    let cap = max_total(engine);
    if cap < 0 {
        return -1;
    }
    let limit = max_bytes(engine);
    let mut total = 0;
    let mut i = 0;
    while i < sizes.len() {
        if sizes[i] <= limit {
            total += sizes[i];
        }
        i += 1;
    }
    if total <= cap {
        return -1;
    }
    let mut best: i64 = -1;
    i = 0;
    while i < sizes.len() {
        if !tried[i] && shrinkable[i] && sizes[i] <= limit {
            if best < 0 || sizes[i] > sizes[best as usize] {
                best = i as i64;
            }
        }
        i += 1;
    }
    best
}

pub fn reduced_size(old: i64, copy_ok: bool, copy_len: i64) -> i64 {
    if copy_ok && copy_len < old {
        return copy_len;
    }
    old
}

pub fn admit(engine: i64, sizes: &[i64]) -> Vec<i64> {
    if !has_limit(engine) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(sizes.len());
    let limit = max_bytes(engine);
    let cap_count = max_count(engine);
    let cap_total = max_total(engine);
    let mut used = 0;
    let mut total = 0;
    let mut i = 0;
    while i < sizes.len() {
        let size = sizes[i];
        if size > limit || (cap_count >= 0 && used >= cap_count) || (cap_total >= 0 && total + size > cap_total) {
            out.push(0);
        } else {
            used += 1;
            total += size;
            out.push(1);
        }
        i += 1;
    }
    out
}

pub fn activity_limit() -> i64 {
    200
}

pub fn note_code(unsent: i64, activity_len: i64) -> i64 {
    if unsent <= 0 {
        return 0;
    }
    if activity_len >= activity_limit() {
        return 1;
    }
    2
}

pub fn turn_gate(run_as: bool, engine: i64) -> bool {
    !run_as && has_limit(engine)
}
