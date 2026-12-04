// LMAP-AI hand Rust (written first): Lair 657ef63e import checks. parseCsv and mapPasswordRows
// (src/desktop/browser/import/csv.ts, whole file), zipUncompressedTotal (src/documents/zip.ts), looksBinary
// (src/documents/decode.ts), safeDownloadName (src/desktop/browser/format.ts), completionBlockedName
// (src/shared/code-completion.ts). Text is UTF-8 (`&str`); every delimiter the TS tests is ASCII, so byte offsets give
// the same cells as the TS UTF-16 offsets. White space (`\s`, `trim()`) is ASCII 9..13 and 32 (KD-1) and case folding is
// ASCII (KD-2); safeDownloadName never cuts a surrogate pair (KD-3). README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- zipUncompressedTotal
// `number | null | Infinity`: the total (at most 65534 * (2^32 - 2), fits i64), ZIP_DAMAGED for null, ZIP_UNKNOWN for
// Infinity.
pub const ZIP_DAMAGED: i64 = -1;
pub const ZIP_UNKNOWN: i64 = -2;

fn u16le(buf: &[u8], at: usize) -> i64 {
    buf[at] as i64 | (buf[at + 1] as i64) << 8
}

fn u32le(buf: &[u8], at: usize) -> i64 {
    buf[at] as i64 | (buf[at + 1] as i64) << 8 | (buf[at + 2] as i64) << 16 | (buf[at + 3] as i64) << 24
}

pub fn zip_uncompressed_total(buf: &[u8]) -> i64 {
    let n = buf.len() as i64;
    let mut min = n - 65535 - 22;
    if min < 0 {
        min = 0;
    }
    let mut eocd: i64 = -1;
    let mut i = n - 22;
    while i >= min {
        if u32le(buf, i as usize) == 0x06054b50 {
            eocd = i;
            break;
        }
        i -= 1;
    }
    if eocd < 0 {
        return ZIP_DAMAGED;
    }
    let count = u16le(buf, (eocd + 10) as usize);
    let mut at = u32le(buf, (eocd + 16) as usize);
    if count == 0xffff || at == 0xffffffff {
        return ZIP_UNKNOWN;
    }
    let mut total: i64 = 0;
    let mut k = 0;
    while k < count {
        if at + 46 > n || u32le(buf, at as usize) != 0x02014b50 {
            return ZIP_DAMAGED;
        }
        let size = u32le(buf, (at + 24) as usize);
        if size == 0xffffffff {
            return ZIP_UNKNOWN;
        }
        total += size;
        at += 46 + u16le(buf, (at + 28) as usize) + u16le(buf, (at + 30) as usize) + u16le(buf, (at + 32) as usize);
        k += 1;
    }
    total
}

// ---------------------------------------------------------------- looksBinary
pub fn looks_binary(buf: &[u8]) -> bool {
    let mut end = buf.len();
    if end > 8192 {
        end = 8192;
    }
    let mut k = 0;
    while k < end {
        if buf[k] == 0 {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- white space and case (KD-1, KD-2)
// `\s` / trim() white space, ASCII only (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// ASCII lower case (KD-2)
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

// ---------------------------------------------------------------- safeDownloadName bytes
// Bytes the first two replaces drop: `\`, `/`, U+0000..U+001F, U+007F.
fn dropped(b: u8) -> bool {
    b == 92 || b == 47 || b < 32 || b == 127
}

// `[.\s]` (ASCII `\s`, KD-1)
fn dot_space(b: u8) -> bool {
    b == 46 || is_space(b)
}

// ---------------------------------------------------------------- safeDownloadName
// One pass over the source: trim both ends past dropped and `[.\s]` bytes, cut after 200 UTF-16 units of kept text
// (before a 4-byte char that would cross 200: KD-3), trim the end again, then copy the kept runs once.
pub fn safe_download_name(name: &str) -> String {
    let b = name.as_bytes();
    let mut lo = 0;
    let mut hi = b.len();
    while lo < hi && (dropped(b[lo]) || dot_space(b[lo])) {
        lo += 1;
    }
    while hi > lo && (dropped(b[hi - 1]) || dot_space(b[hi - 1])) {
        hi -= 1;
    }
    let mut units = 0;
    let mut cut = lo;
    while cut < hi {
        let c = b[cut];
        let mut w = 0;
        if c >= 0xf0 {
            w = 2;
        } else if c < 0x80 || c >= 0xc0 {
            if !dropped(c) {
                w = 1;
            }
        }
        if units + w > 200 {
            break;
        }
        units += w;
        cut += 1;
    }
    while cut > lo && (dropped(b[cut - 1]) || dot_space(b[cut - 1])) {
        cut -= 1;
    }
    let mut out = String::new();
    if cut == lo {
        out.push_str("download");
        return out;
    }
    let mut run = lo;
    let mut k = lo;
    while k < cut {
        if dropped(b[k]) {
            out.push_str(&name[run..k]);
            run = k + 1;
        }
        k += 1;
    }
    out.push_str(&name[run..cut]);
    out
}

// ---------------------------------------------------------------- completionBlockedName
// `name.slice(at, at + lit.length).toLowerCase() === lit` for an ASCII lower-case lit (KD-2)
fn same_at(name: &str, at: usize, lit: &str) -> bool {
    let b = name.as_bytes();
    let w = lit.as_bytes();
    let mut k = 0;
    while k < w.len() {
        if lower(b[at + k]) != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn ends_with(name: &str, lit: &str) -> bool {
    name.len() >= lit.len() && same_at(name, name.len() - lit.len(), lit)
}

pub fn completion_blocked_name(path: &str) -> bool {
    let b = path.as_bytes();
    let mut from = b.len();
    while from > 0 && b[from - 1] != 47 && b[from - 1] != 92 {
        from -= 1;
    }
    let name = &path[from..];
    if name.is_empty() {
        return true;
    }
    if name.len() >= 4 && same_at(name, 0, ".env") {
        return true;
    }
    if (name.len() == 9 && same_at(name, 0, ".dev.vars")) || (name.len() == 11 && same_at(name, 0, "secrets.yml")) {
        return true;
    }
    ends_with(name, ".pem") || ends_with(name, ".key") || ends_with(name, ".cert") || ends_with(name, ".crt")
}

// ---------------------------------------------------------------- parseCsv
// `string[][]` as flat cells and the end (exclusive cell index) of each row (LMAPAI-G1: no nested Vec result).
pub struct Csv {
    pub cells: Vec<String>,
    pub ends: Vec<i64>,
}

// The TS `endRow` closure state: rows so far, the field being built and where the current row starts in `cells`.
pub struct Rows {
    pub cells: Vec<String>,
    pub ends: Vec<i64>,
    pub field: String,
    pub start: i64,
}

// endRow: push the field; a row that is just one empty field is dropped.
fn end_row(st: &mut Rows) {
    if st.cells.len() as i64 == st.start && st.field.is_empty() {
        return;
    }
    st.cells.push(std::mem::take(&mut st.field));
    st.ends.push(st.cells.len() as i64);
    st.start = st.cells.len() as i64;
}

// Field text is appended in runs `text[lo..i]` (each run ends at an ASCII byte, so a char boundary).
pub fn parse_csv(text: &str) -> Csv {
    let b = text.as_bytes();
    let n = b.len();
    let mut i: usize = 0;
    if n >= 3 && b[0] == 0xef && b[1] == 0xbb && b[2] == 0xbf {
        i = 3;
    }
    let mut st = Rows { cells: Vec::new(), ends: Vec::new(), field: String::new(), start: 0 };
    let mut quoted = false;
    let mut lo = i;
    while i < n {
        let c = b[i];
        if quoted {
            if c == b'"' {
                st.field.push_str(&text[lo..i]);
                if i + 1 < n && b[i + 1] == b'"' {
                    lo = i + 1;
                    i += 2;
                    continue;
                }
                quoted = false;
                lo = i + 1;
            }
        } else if c == b'"' && lo == i && st.field.is_empty() {
            quoted = true;
            lo = i + 1;
        } else if c == b',' {
            st.field.push_str(&text[lo..i]);
            st.cells.push(std::mem::take(&mut st.field));
            lo = i + 1;
        } else if c == b'\r' {
            st.field.push_str(&text[lo..i]);
            if i + 1 < n && b[i + 1] == b'\n' {
                i += 1;
            }
            end_row(&mut st);
            lo = i + 1;
        } else if c == b'\n' {
            st.field.push_str(&text[lo..i]);
            end_row(&mut st);
            lo = i + 1;
        }
        i += 1;
    }
    st.field.push_str(&text[lo..n]);
    if !st.field.is_empty() || st.cells.len() as i64 > st.start {
        end_row(&mut st);
    }
    Csv { cells: st.cells, ends: st.ends }
}

// ---------------------------------------------------------------- mapPasswordRows
// `{ items: ImportLogin[] } | null`: `found` false is null; one vector per ImportLogin field, `has_otp[k]` false when
// item k has no `otpauth` (then `otpauth[k]` is empty).
pub struct Logins {
    pub found: bool,
    pub url: Vec<String>,
    pub username: Vec<String>,
    pub password: Vec<String>,
    pub otpauth: Vec<String>,
    pub has_otp: Vec<bool>,
}

// `h.trim().toLowerCase() === name` for an ASCII lower-case name
fn same_name(h: &str, name: &str) -> bool {
    let b = h.as_bytes();
    let mut lo = 0;
    let mut hi = b.len();
    while lo < hi && is_space(b[lo]) {
        lo += 1;
    }
    while hi > lo && is_space(b[hi - 1]) {
        hi -= 1;
    }
    if hi - lo != name.len() {
        return false;
    }
    let w = name.as_bytes();
    let mut k = 0;
    while k < w.len() {
        if lower(b[lo + k]) != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

// `header.findIndex(h => names.includes(h))` over the first `width` cells
fn find<const N: usize>(cells: &[String], width: i64, names: [&str; N]) -> i64 {
    let mut k: i64 = 0;
    while k < width {
        let mut j = 0;
        while j < N {
            if same_name(&cells[k as usize], names[j]) {
                return k;
            }
            j += 1;
        }
        k += 1;
    }
    -1
}

// `s` (or `s.trim()`) as a new String
fn owned(s: &str, trim: bool) -> String {
    let b = s.as_bytes();
    let mut lo = 0;
    let mut hi = b.len();
    if trim {
        while lo < hi && is_space(b[lo]) {
            lo += 1;
        }
        while hi > lo && is_space(b[hi - 1]) {
            hi -= 1;
        }
    }
    let mut out = String::new();
    out.push_str(&s[lo..hi]);
    out
}

// `r[col] ?? ''` (trimmed or not) for the row `cells[start..end]`
fn cell(cells: &[String], start: i64, end: i64, col: i64, trim: bool) -> String {
    if start + col < end {
        return owned(&cells[(start + col) as usize], trim);
    }
    String::new()
}

pub fn map_password_rows(cells: &[String], ends: &[i64]) -> Logins {
    let url_names: [&str; 5] = ["url", "website", "login_uri", "hostname", "web site"];
    let user_names: [&str; 4] = ["username", "user name", "login", "login_username"];
    let password_names: [&str; 2] = ["password", "login_password"];
    let otp_names: [&str; 2] = ["otpauth", "otpauth url"];
    let mut out = Logins {
        found: false, url: Vec::new(), username: Vec::new(), password: Vec::new(), otpauth: Vec::new(), has_otp: Vec::new(),
    };
    if ends.is_empty() {
        return out;
    }
    let width = ends[0];
    let url = find(cells, width, url_names);
    let password = find(cells, width, password_names);
    if url < 0 || password < 0 {
        return out;
    }
    let user = find(cells, width, user_names);
    let otp = find(cells, width, otp_names);
    out.found = true;
    let mut i = 1;
    while i < ends.len() {
        let start = ends[i - 1];
        let end = ends[i];
        out.url.push(cell(cells, start, end, url, true));
        if user >= 0 {
            out.username.push(cell(cells, start, end, user, false));
        } else {
            out.username.push(String::new());
        }
        out.password.push(cell(cells, start, end, password, false));
        let mut code = String::new();
        if otp >= 0 {
            code = cell(cells, start, end, otp, true);
        }
        out.has_otp.push(!code.is_empty());
        out.otpauth.push(code);
        i += 1;
    }
    out
}
