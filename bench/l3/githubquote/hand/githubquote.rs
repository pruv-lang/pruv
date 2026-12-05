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


pub fn composer_max() -> i64 { 50000 }

fn control_at(s: &[u8], i: usize) -> usize {
    let c = s[i];
    if c <= 8 || (c >= 10 && c <= 31) || c == 127 { return 1; }
    if c == 194 && i + 1 < s.len() && s[i + 1] == 133 { return 2; }
    if c == 226 && i + 2 < s.len() && s[i + 1] == 128
        && (s[i + 2] == 168 || s[i + 2] == 169) { return 3; }
    0
}

fn run_at(s: &[u8], i: usize, controls: bool) -> usize {
    let w = space_at(s, i);
    if w == 0 && controls { return control_at(s, i); }
    w
}

fn trim_end(s: &[u8], lo: usize, mut end: usize, controls: bool) -> usize {
    while end > lo {
        let mut i = end - 1;
        while i > lo && width(s[i]) == 0 { i -= 1; }
        if run_at(s, i, controls) == 0 { break; }
        end = i;
    }
    end
}

fn skip_space(s: &[u8], mut i: usize, end: usize) -> usize {
    while i < end {
        let w = space_at(s, i);
        if w == 0 { break; }
        i += w;
    }
    i
}

pub fn one_line(text: &str) -> String {
    let s = text.as_bytes();
    let end = trim_end(s, 0, s.len(), true);
    let mut i = 0;
    while i < end {
        let w = run_at(s, i, true);
        if w == 0 { break; }
        i += w;
    }
    let mut out = String::new();
    while i < end {
        let start = i;
        if run_at(s, i, true) == 0 {
            i += 1;
            while i < end && run_at(s, i, true) == 0 { i += 1; }
            out.push_str(&text[start..i]);
        } else {
            let mut has_control = false;
            while i < end {
                let w = space_at(s, i);
                if w == 0 { break; }
                if control_at(s, i) > 0 { has_control = true; }
                i += w;
            }
            if i < end && control_at(s, i) > 0 {
                has_control = true;
                while i < end {
                    let w = control_at(s, i);
                    if w == 0 { break; }
                    i += w;
                }
                i = skip_space(s, i, end);
            }
            if has_control { out.push(' '); }
            else { out.push_str(&text[start..i]); }
        }
    }
    out
}

fn line_break_at(s: &[u8], i: usize) -> usize {
    let c = s[i];
    if c == 13 && i + 1 < s.len() && s[i + 1] == 10 { return 2; }
    if c == 13 || c == 10 { return 1; }
    if c == 194 || c == 226 { return control_at(s, i); }
    0
}

pub fn clip(text: &str, max: i64) -> String {
    let mut flat = one_line(text);
    let s = flat.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < s.len() {
        let w = width(s[i]);
        if units + w > max { break; }
        units += w;
        i += 1;
    }
    if i < s.len() {
        flat.truncate(i);
        flat.push('…');
    }
    flat
}

fn windows(s: &[u8]) -> bool {
    s.len() >= 2 && ((s[0].is_ascii_alphabetic() && s[1] == b':')
        || (s[0] == b'\\' && s[1] == b'\\') || (s[0] == b'/' && s[1] == b'/'))
}

fn path_byte(c: u8, win: bool) -> u8 {
    if win && c == b'\\' { return b'/'; }
    if win && c >= b'A' && c <= b'Z' { return c + 32; }
    c
}

fn has_prefix(s: &str, p: &str) -> bool {
    if p.len() > s.len() { return false; }
    let mut i = 0;
    while i < p.len() {
        if s.as_bytes()[i] != p.as_bytes()[i] { return false; }
        i += 1;
    }
    true
}

fn path_range(path: &str, win: bool) -> (usize, usize) {
    let s = path.as_bytes();
    let mut end = s.len();
    while end > 0 && path_byte(s[end - 1], win) == b'/' { end -= 1; }
    let mut start = 0;
    if !win && end >= 12 && (has_prefix(path, "/private/tmp") || has_prefix(path, "/private/var")
        || has_prefix(path, "/private/etc")) && (end == 12 || s[12] == b'/') { start = 8; }
    (start, end)
}

pub fn same_folder_path(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() { return false; }
    let aw = windows(a.as_bytes());
    let bw = windows(b.as_bytes());
    let (lo, hi) = path_range(a, aw);
    let (start, end) = path_range(b, bw);
    if hi - lo != end - start { return false; }
    let mut i = 0;
    while i < hi - lo {
        if path_byte(a.as_bytes()[lo + i], aw) != path_byte(b.as_bytes()[start + i], bw) { return false; }
        i += 1;
    }
    true
}

fn quote_line(mut out: String, line: &str, lo: usize, hi: usize) -> String {
    let end = trim_end(line.as_bytes(), lo, hi, false);
    out.push_str("\n>");
    if end > lo {
        out.push(' ');
        out.push_str(&line[lo..end]);
    }
    out
}

fn quote_block_into(
    mut out: String, h0: &str, h1: &str, h2: &str, h3: &str, source: &str,
    author: &str, unknown: &str, url: &str, no_url: &str, notice: &str,
    title: &str, kind_text: &str, body: &str,
) -> String {
    let author = one_line(author);
    let url = one_line(url);
    out.push_str(h0);
    out.push_str(source);
    out.push_str(h1);
    if author.is_empty() { out.push_str(unknown); } else { out.push_str(&author); }
    out.push_str(h2);
    if url.is_empty() { out.push_str(no_url); } else { out.push_str(&url); }
    out.push_str(h3);
    out.push('\n');
    out.push_str(notice);
    if title.is_empty() {
        out = quote_line(out, kind_text, 0, kind_text.len());
    } else {
        let first = one_line(title);
        out = quote_line(out, &first, 0, first.len());
    }
    let s = body.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < s.len() {
        let w = line_break_at(s, i);
        if w == 0 { i += 1; }
        else {
            out = quote_line(out, body, start, i);
            i += w;
            start = i;
        }
    }
    quote_line(out, body, start, s.len())
}

pub fn quote_block(
    h0: &str, h1: &str, h2: &str, h3: &str, source: &str, author: &str, unknown: &str,
    url: &str, no_url: &str, notice: &str, title: &str, kind_text: &str, body: &str,
) -> String {
    quote_block_into(String::new(), h0, h1, h2, h3, source, author, unknown, url,
        no_url, notice, title, kind_text, body)
}

fn push_number(mut out: String, n: i64) -> String {
    use std::fmt::Write;
    write!(out, "{n}").unwrap();
    out
}

pub fn fit_to_composer(existing: &str, text: &str, drop_pre: &str, drop_post: &str) -> Option<String> {
    let mut base = 0;
    let end = trim_end(existing.as_bytes(), 0, existing.len(), false);
    if end > 0 {
        base = 2;
        let mut i = 0;
        while i < end {
            base += width(existing.as_bytes()[i]);
            i += 1;
        }
    }
    let s = text.as_bytes();
    let mut first = s.len();
    let mut rest = 0;
    let mut i = 0;
    while i < s.len() {
        if s[i] == 10 {
            if first < s.len() { rest = i + 1; break; }
            first = i;
        }
        i += 1;
    }
    // With fewer than two newlines the reverse scan covers the entire text.
    if rest == 0 {
        first = 0;
    }
    let mut keep_units = 0;
    i = 0;
    while i + 1 < rest {
        keep_units += width(s[i]);
        i += 1;
    }
    let room = composer_max() - base - keep_units - 40;
    let mut units = 0;
    let mut tail = s.len();
    let mut tail_units = 0;
    let mut after_newline = 0;
    let mut suffix_units = 0;
    i = s.len();
    while i > rest {
        i -= 1;
        let w = width(s[i]);
        units += w;
        if w > 0 && units <= room {
            tail = i;
            tail_units = units;
            if s[i] == 10 {
                after_newline = i + 1;
                suffix_units = units - 1;
            }
        }
    }
    let separator = if rest > 0 { 1 } else { 0 };
    if base + keep_units + separator + units <= composer_max() { return Some(text.to_owned()); }
    if room < 200 { return None; }
    if after_newline > 0 && after_newline < s.len() {
        tail = after_newline;
        tail_units = suffix_units;
    }
    let mut out = String::new();
    out.push_str(&text[..first]);
    out.push('\n');
    out.push_str(drop_pre);
    out = push_number(out, units - tail_units);
    out.push_str(drop_post);
    if rest > 0 {
        out.push('\n');
        out.push_str(&text[first + 1..rest - 1]);
    }
    out.push('\n');
    out.push_str(&text[tail..]);
    Some(out)
}

pub fn review_state_code(state: &str) -> i64 {
    if state == "APPROVED" { return 0; }
    if state == "CHANGES_REQUESTED" { return 1; }
    if state == "COMMENTED" { return 2; }
    if state == "DISMISSED" { return 3; }
    if state == "PENDING" { return 4; }
    -1
}

fn review_block(
    mut out: String, words: &[String], author: &str, url: &str, pr_url: &str,
    title: &str, body: &str,
) -> String {
    if out.len() > 274877906944 || author.len() > 1073741824 || url.len() > 1073741824
        || pr_url.len() > 1073741824 || title.len() > 1073741824 || body.len() > 1073741824 {
        return String::new();
    }
    let h0 = &words[0];
    let h1 = &words[1];
    let h2 = &words[2];
    let h3 = &words[3];
    let unknown = &words[4];
    let no_url = &words[5];
    let notice = &words[6];
    let kind = &words[7];
    if h0.len() + h1.len() + h2.len() + h3.len() + unknown.len() + no_url.len() + notice.len() + kind.len()
        > 1073741824 { return String::new(); }
    if !out.is_empty() { out.push_str("\n\n"); }
    if url.is_empty() {
        return quote_block_into(out, h0, h1, h2, h3, "GitHub", author, unknown, pr_url,
            no_url, notice, title, kind, body);
    }
    quote_block_into(out, h0, h1, h2, h3, "GitHub", author, unknown, url,
        no_url, notice, title, kind, body)
}

pub fn review_text(
    words: &[String], pr_url: &str,
    path: &[String], line: &[i64], original_line: &[i64], outdated: &[bool], ends: &[i64],
    picked: &[bool], author: &[String], body: &[String], url: &[String], truncated: &[bool],
    r_author: &[String], r_url: &[String], state: &[String], r_body: &[String],
    r_truncated: &[bool], r_picked: &[bool],
) -> String {
    let n = path.len();
    let m = author.len();
    let r = r_author.len();
    let mut out = String::new();
    if words.len() < 18 || line.len() != n || original_line.len() != n || outdated.len() != n
        || ends.len() != n || picked.len() != n || body.len() != m || url.len() != m
        || truncated.len() != m || r_url.len() != r || state.len() != r || r_body.len() != r
        || r_truncated.len() != r || r_picked.len() != r { return out; }
    let old = &words[8];
    let trunc = &words[9];
    let pre = &words[10];
    let post = &words[11];
    let apply = &words[12];
    if old.len() > 1073741824 || trunc.len() > 1073741824 || pre.len() > 1073741824
        || post.len() > 1073741824 || apply.len() > 1073741824 { return out; }
    let mut lo = 0;
    let mut i = 0;
    while i < n {
        let Ok(hi) = usize::try_from(ends[i]) else { return String::new(); };
        if hi > m || hi < lo { return String::new(); }
        if picked[i] && lo < hi {
            if path[i].len() > 1073741824 { return String::new(); }
            let mut title = path[i].clone();
            let effective = if line[i] == -1 { original_line[i] } else { line[i] };
            if effective > 0 {
                title.push(':');
                title = push_number(title, effective);
            }
            if outdated[i] { title.push_str(old); }
            let mut joined = String::new();
            let mut j = lo;
            while j < hi {
                if joined.len() + author[j].len() + body[j].len() > 1073741824 {
                    return String::new();
                }
                if j > lo { joined.push_str("\n\n"); }
                joined.push_str(&author[j]);
                joined.push_str(": ");
                joined.push_str(&body[j]);
                if truncated[j] { joined.push_str(trunc); }
                j += 1;
            }
            out = review_block(out, words, &author[lo], &url[lo], pr_url, &title, &joined);
        }
        lo = hi;
        i += 1;
    }
    i = 0;
    while i < r {
        if r_picked[i] {
            let mut title = pre.clone();
            let st = &state[i];
            let code = review_state_code(st);
            let b = &r_body[i];
            if st.len() > 1073741824 || b.len() > 1073741824 { return String::new(); }
            if code >= 0 {
                let label = &words[13 + code as usize];
                if label.len() > 1073741824 { return String::new(); }
                title.push_str(label);
            } else { title.push_str(st); }
            title.push_str(post);
            let mut joined = b.clone();
            if r_truncated[i] { joined.push_str(trunc); }
            out = review_block(out, words, &r_author[i], &r_url[i], pr_url, &title, &joined);
        }
        i += 1;
    }
    if out.len() > 274877906944 { return String::new(); }
    out.push_str("\n\n");
    out.push_str(apply);
    out
}
