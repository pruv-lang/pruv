// Units a byte adds (copied unchanged from bench/l3/chunks `width`): 0 for a continuation byte (128..=191), 2 for a
// 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

// JS `\s` at byte `i`: the byte length of the char there if it is one of TAB, LF, VT, FF, CR, SP, U+00A0, U+1680,
// U+2000..=U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF, else 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if c < 128 {
        if c == 32 || (c >= 9 && c <= 13) {
            return 1;
        }
        return 0;
    }
    if c == 0xC2 {
        if i + 1 < n && s[i + 1] == 0xA0 {
            return 2;
        }
        return 0;
    }
    if i + 2 >= n {
        return 0;
    }
    let d = s[i + 1];
    let e = s[i + 2];
    if c == 0xE2 {
        if d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF) {
            return 3;
        }
        if d == 0x81 && e == 0x9F {
            return 3;
        }
        return 0;
    }
    if (c == 0xE1 && d == 0x9A && e == 0x80) || (c == 0xE3 && d == 0x80 && e == 0x80) || (c == 0xEF && d == 0xBB && e == 0xBF) {
        return 3;
    }
    0
}

// oneLine(text, max): `text.replace(/\s+/g, ' ').trim().slice(0, max)` in one pass. A non-space run is pushed as one
// borrowed copy, a gap between runs as one ' ' (only once a later run starts: so no leading or trailing space), and
// the pass stops at the first char that would pass `max` UTF-16 units (a 4-byte char that would split stops before
// it: KD-1).
pub fn one_line(text: &str, max: i64) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = String::new();
    let mut units: i64 = 0;
    let mut gap = false;
    let mut run = false;
    let mut end: usize = n;
    let mut a: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        if c >= 128 && c < 192 {
            i += 1;
        } else {
            let w = space_at(b, i);
            if w > 0 {
                if run {
                    out.push_str(&text[a..i]);
                    run = false;
                    gap = true;
                }
                i += w;
            } else if gap && units >= max {
                end = i;
                i = n;
            } else {
                if gap {
                    out.push(' ');
                    units += 1;
                    gap = false;
                }
                let u = width(c);
                if units + u > max {
                    end = i;
                    i = n;
                } else {
                    if !run {
                        a = i;
                        run = true;
                    }
                    units += u;
                    i += 1;
                }
            }
        }
    }
    if run {
        out.push_str(&text[a..end]);
    }
    out
}


pub fn open_window_ms() -> i64 { 120000 }

pub fn maybe_open(updated_ms: i64, now: i64) -> bool {
    updated_ms > 0 && now - updated_ms < open_window_ms()
}

pub fn folder_key(folder: &str, win32: bool) -> String {
    let bytes = folder.as_bytes();
    let n = bytes.len();
    let mut end = n;
    while end > 0 && (bytes[end-1] == b'/' || (win32 && bytes[end-1] == b'\\')) {
        end -= 1;
    }
    if end == 0 { end = n; }
    if !win32 { return folder[..end].to_string(); }
    let mut out = String::with_capacity(end);
    let mut start = 0;
    let mut i = 0;
    while i < end {
        if bytes[i] == b'/' {
            out.push_str(&folder[start..i]);
            out.push('\\');
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&folder[start..end]);
    out
}

fn has_prefix(s: &str, p: &str) -> bool {
    let bytes = s.as_bytes();
    let prefix = p.as_bytes();
    if bytes.len() < prefix.len() { return false; }
    let mut i = 0;
    while i < prefix.len() {
        if bytes[i] != prefix[i] { return false; }
        i += 1;
    }
    true
}

pub fn clean_title(title: &str) -> String {
    if title.is_empty() || has_prefix(title, "New session - ") || has_prefix(title, "Child session - ") {
        return String::new();
    }
    one_line(title, 120)
}

pub fn is_blank(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let w = space_at(bytes, i);
        if w == 0 { return false; }
        i += w;
    }
    true
}

fn part_picked(types: &[i64], texts: &[String], synthetic: &[i64], ignored: &[i64], i: usize, skip_marked: bool) -> bool {
    types[i] == 1 && !is_blank(&texts[i]) && !(skip_marked && (synthetic[i] == 1 || ignored[i] == 1))
}

pub fn text_of(types: &[i64], texts: &[String], synthetic: &[i64], ignored: &[i64], lo: i64, hi: i64, skip_marked: bool) -> String {
    let limit = 1099511627776usize;
    let mut size = 0;
    let end = hi as usize;
    let mut i = lo as usize;
    while i < end {
        if part_picked(types, texts, synthetic, ignored, i, skip_marked) {
            let mut gap = 0;
            if size > 0 { gap = 2; }
            let text = &texts[i];
            if size + gap > limit || text.len() > limit - size - gap {
                return String::new();
            }
            size += gap + text.len();
        }
        i += 1;
    }
    let mut out = String::with_capacity(size);
    i = lo as usize;
    while i < end {
        if part_picked(types, texts, synthetic, ignored, i, skip_marked) {
            let text = &texts[i];
            let mut gap = 0;
            if !out.is_empty() { gap = 2; }
            if out.len() + gap > size || text.len() > size - out.len() - gap {
                return String::new();
            }
            if gap > 0 { out.push_str("\n\n"); }
            out.push_str(text);
        }
        i += 1;
    }
    out
}

pub struct Fold {
    pub kinds: Vec<i64>,
    pub msgs: Vec<i64>,
    pub counts: Vec<i64>,
    pub texts: Vec<String>,
    pub model: i64,
}

pub fn fold(roles: &[i64], summary: &[i64], providers: &[String], models: &[String], ends: &[i64],
            types: &[i64], texts: &[String], synthetic: &[i64], ignored: &[i64]) -> Fold {
    let mut kinds = Vec::new();
    let mut msgs = Vec::new();
    let mut counts = Vec::new();
    let mut output = Vec::new();
    let mut model = -1;
    let mut open = false;
    let mut lo = 0;
    let mut i = 0;
    while i < roles.len() {
        let mut hi = ends[i];
        if hi < lo { hi = lo; }
        if hi > types.len() as i64 { hi = types.len() as i64; }
        if roles[i] == 1 {
            let prompt = text_of(types, texts, synthetic, ignored, lo, hi, true);
            open = !prompt.is_empty();
            if open {
                kinds.push(2);
                msgs.push(i as i64);
                counts.push(0);
                output.push(prompt);
            }
        } else if roles[i] == 2 && summary[i] != 1 {
            let provider = &providers[i];
            let name = &models[i];
            if !provider.is_empty() && !name.is_empty() { model = i as i64; }
            kinds.push(1);
            msgs.push(i as i64);
            counts.push(0);
            output.push(String::new());
            if open {
                let answer = text_of(types, texts, synthetic, ignored, lo, hi, false);
                kinds.push(3);
                msgs.push(i as i64);
                counts.push(0);
                output.push(answer);
                let mut tools = 0;
                let mut j = lo as usize;
                while j < hi as usize {
                    if types[j] == 2 { tools += 1; }
                    j += 1;
                }
                if tools > 0 {
                    kinds.push(4);
                    msgs.push(i as i64);
                    counts.push(tools);
                    output.push(String::new());
                }
            }
        }
        lo = hi;
        i += 1;
    }
    Fold { kinds, msgs, counts, texts: output, model }
}
