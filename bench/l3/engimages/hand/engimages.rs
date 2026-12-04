// LMAP-EI hand Rust: Lair 654d6c67 src/backend/engine-images.ts, the decision half: the type tables (l23, l24), the
// per-engine limits `ENGINE_IMAGE_INPUT` (l35), `attachmentNotice` (l45), `takesImage` (l58), `skipsOcr` (l64) and the
// pick / after-read checks of `acpImageBlocks` (l69). root.pruv has the same fns in the same order. File open / stat /
// read, `Buffer.alloc`, base64, the abort signal, the engineText texts and `clipNotice` stay on the host.
// Engine codes: 1 claude, 2 codex, 3 kiro, 4 opencode, 5 qwen, 6 grok; any other code has no limit entry (agy etc.).
// Mime codes: 0 none, 1 image/png, 2 image/jpeg, 3 image/webp, 4 image/gif. Mode codes: 0 reference, 1 copy.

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

// skipsOcr (l64)
pub fn skips_ocr(engine: i64, name: &str) -> bool {
    sure_vision(engine) && takes_image(engine, name)
}

// One attachment of the acpImageBlocks loop before any read (l74-81), with `count` blocks kept so far and `total`
// bytes: -2 stop (count cap), -1 skip (no entry, not an image, over the size or total cap), else the mime code to
// take (a copy) or to read (a file). `length` is the copy length or `file.size`.
pub fn acp_step(engine: i64, count: i64, total: i64, name: &str, length: i64) -> i64 {
    if !has_limit(engine) {
        return -1;
    }
    let cap = max_count(engine);
    if cap >= 0 && count >= cap {
        return -2;
    }
    let mime = image_mime(engine, name);
    if mime == 0 || length > max_bytes(engine) {
        return -1;
    }
    let cap_total = max_total(engine);
    if cap_total >= 0 && total + length > cap_total {
        return -1;
    }
    mime
}

// acpImageBlocks when every attachment's bytes are its pre-read size (copies, or reads that give `file.size`): the
// kept indices in order.
pub fn acp_pick(engine: i64, names: &[String], sizes: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < names.len() {
        let step = acp_step(engine, out.len() as i64, total, &names[i], sizes[i]);
        if step == -2 {
            break;
        }
        if step > 0 {
            total += sizes[i];
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// The checks after open (l88-101): the stat `size`, then the `read` bytes (at most min(size, maxBytes) + 1) against
// size, maxBytes and the total cap: 1 take (the host adds `read` to the total), 0 skip.
pub fn acp_after_read(engine: i64, total: i64, size: i64, read: i64) -> i64 {
    if !has_limit(engine) {
        return 0;
    }
    let limit = max_bytes(engine);
    if size > limit {
        return 0;
    }
    if read > size || read > limit {
        return 0;
    }
    let cap_total = max_total(engine);
    if cap_total >= 0 && total + read > cap_total {
        return 0;
    }
    1
}

// out += t[a..b] (a and b are cuts at ASCII bytes or the ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) {
        out.push_str(&t[a..b]);
    }
    out
}

fn hex_digit(d: u8) -> char {
    if d < 10 {
        return (48 + d) as char;
    }
    (87 + d) as char
}

// JSON.stringify(value): `"`, `\` and the controls below 0x20 escaped, the rest copied, in quotes
fn push_json(mut out: String, value: &str) -> String {
    let v = value.as_bytes();
    out.push('"');
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < v.len() {
        let b = v[i];
        if b == 34 || b == 92 || b < 32 {
            out = push_span(out, value, from, i);
            out.push('\\');
            if b == 34 || b == 92 {
                out.push(b as char);
            } else if b == 8 {
                out.push('b');
            } else if b == 9 {
                out.push('t');
            } else if b == 10 {
                out.push('n');
            } else if b == 12 {
                out.push('f');
            } else if b == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(b / 16));
                out.push(hex_digit(b % 16));
            }
            from = i + 1;
        }
        i += 1;
    }
    out = push_span(out, value, from, v.len());
    out.push('"');
    out
}

// `text + JSON.stringify(items.map(({ name, path, mode }) => ({ name, path, mode })))` over the attachments whose
// origin flag equals `group` (0 user, 1 ai), nothing when there are none.
fn push_group(mut out: String, names: &[String], paths: &[String], modes: &[i64], ai: &[i64], group: i64, text: &str) -> String {
    let mut first = true;
    let mut i: usize = 0;
    while i < names.len() {
        if (ai[i] != 0) as i64 == group {
            if first {
                out.push_str(text);
                out.push('[');
                first = false;
            } else {
                out.push(',');
            }
            out.push_str("{\"name\":");
            out = push_json(out, &names[i]);
            out.push_str(",\"path\":");
            out = push_json(out, &paths[i]);
            if modes[i] == 1 {
                out.push_str(",\"mode\":\"copy\"}");
            } else {
                out.push_str(",\"mode\":\"reference\"}");
            }
        }
        i += 1;
    }
    if !first {
        out.push(']');
    }
    out
}

// attachmentNotice (l45): '' without attachments, else the user group after `notice`, the ai group after `notice_ai`,
// then "\n\n" and the clip notice text when it is not empty.
pub fn attachment_notice(names: &[String], paths: &[String], modes: &[i64], ai: &[i64], notice: &str, notice_ai: &str, clips: &str) -> String {
    let mut out = String::new();
    if names.is_empty() {
        return out;
    }
    out = push_group(out, names, paths, modes, ai, 0, notice);
    out = push_group(out, names, paths, modes, ai, 1, notice_ai);
    if !clips.is_empty() {
        out.push_str("\n\n");
        out.push_str(clips);
    }
    out
}
