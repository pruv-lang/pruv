// UTF-8 byte offsets. UTF-16 unit weights and lower_hex follow viewinput.
pub fn max_depth() -> usize { return 64; }
pub fn gitfile_cap() -> usize { return 65536; }

pub fn walk_step(depth: usize, entry_kind: usize, size: usize) -> usize {
    if depth >= max_depth() { return 4; }
    if entry_kind == 1 { return 1; }
    if entry_kind == 2 {
        if size > gitfile_cap() { return 3; }
        return 2;
    }
    return 0;
}

fn at(s: &str, i: usize, prefix: &str) -> bool {
    if i > s.len() || prefix.len() > s.len() - i { return false; }
    let mut j = 0;
    while j < prefix.len() {
        if s.as_bytes()[i + j] != prefix.as_bytes()[j] { return false; }
        j = j + 1;
    }
    return true;
}

fn units(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn line_width(s: &str, i: usize) -> usize {
    if at(s, i, "\n") || at(s, i, "\r") { return 1; }
    if at(s, i, "\u{2028}") || at(s, i, "\u{2029}") { return 3; }
    return 0;
}

fn space(s: &str, i: usize) -> usize {
    let n = s.len();
    if i >= n { return 0; }
    let c = s.as_bytes()[i];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if at(s, i, "\u{a0}") { return 2; }
    if at(s, i, "\u{1680}") || at(s, i, "\u{202f}") || at(s, i, "\u{205f}")
        || at(s, i, "\u{3000}") || at(s, i, "\u{feff}") { return 3; }
    if n - i >= 3 && c == 226 && s.as_bytes()[i + 1] == 128 {
        let tail = s.as_bytes()[i + 2];
        if (tail >= 128 && tail <= 138) || tail == 168 || tail == 169 { return 3; }
    }
    return 0;
}

pub struct Span { pub kind: usize, pub start: usize, pub end: usize }
fn span(kind: usize, start: usize, end: usize) -> Span {
    return Span { kind: kind, start: start, end: end };
}

pub fn gitfile_line(text: &str) -> Span {
    let n = text.len();
    let mut i = 0;
    while i < n {
        if at(text, i, "gitdir:") && n - i >= 7 {
            let mut start = i + 7;
            let mut last = start;
            let mut width = 0;
            while start < n {
                let w = space(text, start);
                if w == 0 || w > n - start { break; }
                if line_width(text, start) == 0 {
                    last = start;
                    width = w;
                }
                start = start + w;
            }
            if start == n {
                // Greedy whitespace backtracks to the last character dot can capture.
                if width > 0 { return span(1, last, last + width); }
                return span(0, 0, 0);
            }
            let mut end = start;
            let mut j = start;
            while j < n && line_width(text, j) == 0 {
                let w = space(text, j);
                if w == 0 {
                    j = j + 1;
                    end = j;
                } else if w <= n - j {
                    j = j + w;
                } else { break; }
            }
            return span(1, start, end);
        }
        while i < n && line_width(text, i) == 0 {
            i = i + 1;
        }
        if i < n {
            let w = line_width(text, i);
            if w == 0 || w > n - i { break; }
            i = i + w;
        }
    }
    return span(0, 0, 0);
}

fn sep(c: u8, backslash: bool) -> bool {
    return c == 47 || (backslash && c == 92);
}

pub fn is_worktree_gitdir(path: &str) -> bool {
    let mut end = path.len();
    if end > 0 && sep(path.as_bytes()[end - 1], true) { end = end - 1; }
    let mut start = end;
    while start > 0 && !sep(path.as_bytes()[start - 1], true) {
        start = start - 1;
    }
    return start < end && start >= 11 && sep(path.as_bytes()[start - 11], true)
        && at(path, start - 10, "worktrees");
}

fn drive(path: &str) -> bool {
    if path.len() < 2 { return false; }
    let c = path.as_bytes()[0];
    return ((c >= 65 && c <= 90) || (c >= 97 && c <= 122)) && path.as_bytes()[1] == 58;
}

pub fn is_absolute(path: &str, backslash: bool) -> bool {
    let n = path.len();
    return (n > 0 && sep(path.as_bytes()[0], backslash))
        || (backslash && n >= 3 && drive(path) && sep(path.as_bytes()[2], true));
}

pub fn resolve_join(dir: &str, rel: &str, backslash: bool) -> String {
    let mut joined = String::new();
    if backslash && drive(rel) && is_absolute(rel, true) {
        joined.push_str(rel);
    } else if is_absolute(rel, backslash) {
        if backslash && drive(dir) && dir.len() >= 2 { joined.push_str(&dir[0..2]); }
        joined.push_str(rel);
    } else {
        joined.push_str(dir);
        joined.push_str("/");
        joined.push_str(rel);
    }
    let p = joined.as_str();
    let n = p.len();
    let mut out = String::new();
    let mut i = 0;
    if backslash && drive(p) && n >= 2 {
        out.push_str(&p[0..2]);
        i = 2;
    }
    let slash = if backslash { "\\" } else { "/" };
    out.push_str(slash);
    let mut lo: Vec<usize> = Vec::new();
    let mut hi: Vec<usize> = Vec::new();
    while i < n {
        let mut j = i;
        while j < n && !sep(p.as_bytes()[j], backslash) {
            j = j + 1;
        }
        if j - i == 2 && at(p, i, "..") {
            if lo.len() > 0 {
                lo.truncate(lo.len() - 1);
                hi.truncate(hi.len() - 1);
            }
        } else if j > i && !(j - i == 1 && at(p, i, ".")) {
            lo.push(i);
            hi.push(j);
        }
        i = if j == n { n } else { j + 1 };
    }
    let mut k = 0;
    while k < lo.len() {
        if k > 0 { out.push_str(slash); }
        let a = lo[k];
        let b = hi[k];
        if p.is_char_boundary(a) && p.is_char_boundary(b) {
            out.push_str(&p[a..b]);
        }
        k = k + 1;
    }
    return out;
}

fn lower_hex(c: u8) -> bool {
    return (c >= 48 && c <= 57) || (c >= 97 && c <= 102);
}

pub struct Head { pub kind: usize, pub offset: usize, pub len: usize }
fn head(kind: usize, offset: usize, len: usize) -> Head {
    return Head { kind: kind, offset: offset, len: len };
}

pub fn head_status(text: &str) -> Head {
    let n = text.len();
    let mut cut = 0;
    let mut count = 0;
    while cut < n {
        let w = units(text.as_bytes()[cut]);
        if w > 1024 - count { break; }
        count = count + w;
        cut = cut + 1;
    }
    let mut start = 0;
    while start < cut {
        let w = space(text, start);
        if w == 0 || w > cut - start { break; }
        start = start + w;
    }
    let mut end = start;
    let mut i = start;
    while i < cut {
        let w = space(text, i);
        if w == 0 {
            i = i + 1;
            end = i;
        } else if w <= cut - i {
            i = i + w;
        } else { break; }
    }

    if end - start >= 4 && at(text, start, "ref:") {
        let mut name = start + 4;
        while name < end {
            let w = space(text, name);
            if w == 0 || w > end - name { break; }
            name = name + w;
        }
        let mut j = name;
        let mut ref_units = 0;
        while j < end && space(text, j) == 0 {
            ref_units = ref_units + units(text.as_bytes()[j]);
            j = j + 1;
        }
        if j == end && ref_units >= 1 && ref_units <= 255 {
            if end - name >= 11 && at(text, name, "refs/heads/") { name = name + 11; }
            return head(1, name, end - name);
        }
    }
    if end - start == 40 || end - start == 64 {
        let mut j = start;
        while j < end {
            let c = text.as_bytes()[j];
            if !lower_hex(c) && !(c >= 65 && c <= 70) { return head(0, 0, 0); }
            j = j + 1;
        }
        return head(2, start, 7);
    }
    return head(0, 0, 0);
}

pub fn key_choice(git_found: bool, top_empty: bool, top_real_eq_real: bool, ignored_by_top: bool) -> usize {
    if !git_found { return 0; }
    if top_empty { return 0; }
    if !top_real_eq_real && ignored_by_top { return 0; }
    return 1;
}
