// LMAP-ACL: Lair dc75b4738 src/desktop/browser/import/detect.ts, `parseIni` and the pure profile selection and
// ordering of `detectFirefoxProfiles` (README.md). Reading files and joining paths stay with the host.

#[derive(Debug)]
pub struct Profile { pub id: String, pub name: String, pub relative: bool }

#[derive(Clone, Copy)]
struct Span { start: usize, end: usize }

#[derive(Clone, Copy, PartialEq)]
enum Header { Profile, Install, Other }

// the current section: the last value written for each key; an empty span is absent (JS truthiness)
struct Section { header: Header, path: Span, name: Span, relative: Span, default: Span }

struct Entry { path: Span, name: Span, relative: bool }

struct Ranked { rank: usize, at: usize }

pub const TEXT_LIMIT: usize = 400000000;

fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let c1 = b[k + 1];
    let c2 = b[k + 2];
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    return 0;
}

fn trim(b: &[u8], mut start: usize, mut end: usize) -> Span {
    while start < end {
        let width = space_len(b, start);
        if width == 0 || width > end - start { break; }
        start = start + width;
    }
    while start < end {
        if space_len(b, end - 1) == 1 {
            end = end - 1;
        } else if end - start >= 2 && space_len(b, end - 2) == 2 {
            end = end - 2;
        } else if end - start >= 3 && space_len(b, end - 3) == 3 {
            end = end - 3;
        } else { break; }
    }
    return Span { start: start, end: end };
}

fn bytes_equal(a: &[u8], start: usize, end: usize, b: &[u8], other: usize, last: usize) -> bool {
    if end - start != last - other { return false; }
    let mut i = 0;
    while i < end - start {
        if a[start + i] != b[other + i] { return false; }
        i = i + 1;
    }
    return true;
}

fn profile(b: &[u8], start: usize, end: usize) -> bool {
    if end - start < 8 || !bytes_equal(b, start, start + 7, "Profile".as_bytes(), 0, 7) {
        return false;
    }
    let mut i = start + 7;
    while i < end {
        if b[i] < 48 || b[i] > 57 { return false; }
        i = i + 1;
    }
    return true;
}

fn header_of(b: &[u8], start: usize, end: usize) -> Header {
    if profile(b, start, end) {
        return Header::Profile;
    }
    if end - start >= 7 && bytes_equal(b, start, start + 7, "Install".as_bytes(), 0, 7) {
        return Header::Install;
    }
    return Header::Other;
}

fn open_section(header: Header) -> Section {
    return Section { header: header, path: Span { start: 0, end: 0 }, name: Span { start: 0, end: 0 }, relative: Span { start: 0, end: 0 }, default: Span { start: 0, end: 0 } };
}

fn push_entry(mut out: Vec<Entry>, b: &[u8], s: &Section) -> Vec<Entry> {
    if s.path.start < s.path.end {
        let relative = !bytes_equal(b, s.relative.start, s.relative.end, "0".as_bytes(), 0, 1);
        let mut shown = s.path;
        if s.name.start < s.name.end {
            shown = s.name;
        }
        out.push(Entry { path: s.path, name: shown, relative: relative });
    }
    return out;
}

fn push_default(mut out: Vec<Span>, _b: &[u8], s: &Section) -> Vec<Span> {
    if s.default.start < s.default.end {
        out.push(Span { start: s.default.start, end: s.default.end });
    }
    return out;
}

// the first default equal to the path, else the number of defaults
fn rank_of(b: &[u8], path: Span, defaults: &Vec<Span>) -> usize {
    let mut i = 0;
    while i < defaults.len() {
        let d = defaults[i];
        if bytes_equal(b, path.start, path.end, b, d.start, d.end) { return i; }
        i = i + 1;
    }
    return i;
}

fn rank_key(r: &Ranked) -> i64 {
    if r.rank > 4611686018427387903 {
        return 4611686018427387903;
    }
    return r.rank as i64;
}

fn copy_span(s: &str, lo: usize, hi: usize) -> String {
    if !s.is_char_boundary(lo) || !s.is_char_boundary(hi) {
        return String::new();
    }
    let mut out = String::new();
    out.push_str(&s[lo..hi]);
    return out;
}

pub fn firefox_profiles(text: &str) -> Vec<Profile> {
    let b = text.as_bytes();
    let mut entries = Vec::new();
    let mut defaults = Vec::new();
    let mut section = open_section(Header::Other);
    let mut start = 0;
    let mut end = 0;
    while end <= b.len() {
        if end == b.len() || b[end] == 10 {
            let line = trim(b, start, end);
            if line.start < line.end && b[line.start] != 59 && b[line.start] != 35 {
                if line.end - line.start >= 2 && b[line.start] == 91 && b[line.end - 1] == 93 {
                    if section.header == Header::Profile {
                        entries = push_entry(entries, b, &section);
                    } else if section.header == Header::Install {
                        defaults = push_default(defaults, b, &section);
                    }
                    section = open_section(header_of(b, line.start + 1, line.end - 1));
                } else if section.header != Header::Other {
                    let mut eq = line.start;
                    while eq < line.end && b[eq] != 61 {
                        eq = eq + 1;
                    }
                    if eq > line.start && eq < line.end {
                        let key = trim(b, line.start, eq);
                        let value = trim(b, eq + 1, line.end);
                        if section.header == Header::Profile {
                            if bytes_equal(b, key.start, key.end, "Path".as_bytes(), 0, 4) {
                                section.path = value;
                            } else if bytes_equal(b, key.start, key.end, "Name".as_bytes(), 0, 4) {
                                section.name = value;
                            } else if bytes_equal(b, key.start, key.end, "IsRelative".as_bytes(), 0, 10) {
                                section.relative = value;
                            }
                        } else if bytes_equal(b, key.start, key.end, "Default".as_bytes(), 0, 7) {
                            section.default = value;
                        }
                    }
                }
            }
            if end == b.len() { break; }
            start = end + 1;
        }
        end = end + 1;
    }
    if section.header == Header::Profile {
        entries = push_entry(entries, b, &section);
    } else if section.header == Header::Install {
        defaults = push_default(defaults, b, &section);
    }
    let mut ranked = Vec::with_capacity(entries.len());
    let mut i = 0;
    while i < entries.len() {
        let path = entries[i].path;
        ranked.push(Ranked { rank: rank_of(b, path, &defaults), at: i });
        i = i + 1;
    }
    ranked.sort_by_key(rank_key);
    let mut out = Vec::with_capacity(ranked.len());
    let mut o = 0;
    while o < ranked.len() {
        let at = ranked[o].at;
        if at < entries.len() {
            let e = &entries[at];
            out.push(Profile { id: copy_span(text, e.path.start, e.path.end), name: copy_span(text, e.name.start, e.name.end), relative: e.relative });
        }
        o = o + 1;
    }
    return out;
}
