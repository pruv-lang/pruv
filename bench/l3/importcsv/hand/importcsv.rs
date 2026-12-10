// LMAP-AI / LMAP-XS hand Rust (written first): Lair dc75b4738 import checks. parseCsv and mapPasswordRows
// (src/desktop/browser/import/csv.ts), zipUncompressedTotal (src/documents/zip.ts), looksBinary
// (src/documents/decode.ts), safeDownloadName (src/desktop/browser/format.ts), completionBlockedName
// (src/shared/code-completion.ts). Text is UTF-8 (`&str`); every delimiter the TS tests is ASCII, so byte offsets give
// the same cells as the TS UTF-16 offsets. White space (`\s`, `trim()`) is ASCII 9..13 and 32 (KD-1) and case folding is
// ASCII (KD-2); safeDownloadName never cuts a surrogate pair (KD-3). README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- zipUncompressedTotal
// `number | null | Infinity`: the total (at most 65534 * (2^32 - 2)), `Damaged` for null, `Unknown` for Infinity.
pub enum ZipTotal {
    Damaged,
    Unknown,
    Bytes(u64),
}

fn u16le(buf: &[u8], at: usize) -> u32 {
    u16::from_le_bytes(buf[at..at + 2].try_into().unwrap()) as u32
}

fn u32le(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}

pub fn zip_uncompressed_total(buf: &[u8]) -> ZipTotal {
    let n = buf.len();
    if n < 22 {
        return ZipTotal::Damaged;
    }
    let mut min: usize = 0;
    if n > 65557 {
        min = n - 65557;
    }
    let mut eocd: Option<usize> = None;
    let mut i = n - 21;
    while i > min {
        i -= 1;
        if u32le(buf, i) == 0x06054b50 {
            eocd = Some(i);
            break;
        }
    }
    let Some(end) = eocd else {
        return ZipTotal::Damaged;
    };
    let count = u16le(buf, end + 10) as usize;
    let mut at = u32le(buf, end + 16) as usize;
    if count == 0xffff || at == 0xffffffff {
        return ZipTotal::Unknown;
    }
    let mut total: u64 = 0;
    let mut k: usize = 0;
    while k < count {
        if at + 46 > n || u32le(buf, at) != 0x02014b50 {
            return ZipTotal::Damaged;
        }
        let size = u32le(buf, at + 24);
        if size == 0xffffffff {
            return ZipTotal::Unknown;
        }
        total += size as u64;
        at += 46 + u16le(buf, at + 28) as usize + u16le(buf, at + 30) as usize + u16le(buf, at + 32) as usize;
        k += 1;
    }
    ZipTotal::Bytes(total)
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
// One row of `string[][]` (hand Rust would write `Vec<Vec<String>>`; Pruv refuses a nested Vec, LMAPAI-G1).
pub struct Row {
    pub cells: Vec<String>,
}

// The TS `endRow` closure state: rows so far, the current row and the field being built.
pub struct Rows {
    pub rows: Vec<Row>,
    pub row: Vec<String>,
    pub field: String,
}

// endRow: push the field; a row that is just one empty field is dropped.
fn end_row(st: &mut Rows) {
    if st.row.is_empty() && st.field.is_empty() {
        return;
    }
    st.row.push(std::mem::take(&mut st.field));
    st.rows.push(Row { cells: std::mem::take(&mut st.row) });
}

// Field text is appended in runs `text[lo..i]` (each run ends at an ASCII byte, so a char boundary).
pub fn parse_csv(text: &str) -> Vec<Row> {
    let b = text.as_bytes();
    let n = b.len();
    let mut i: usize = 0;
    if n >= 3 && b[0] == 0xef && b[1] == 0xbb && b[2] == 0xbf {
        i = 3;
    }
    let mut st = Rows { rows: Vec::new(), row: Vec::new(), field: String::new() };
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
            st.row.push(std::mem::take(&mut st.field));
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
    if !st.field.is_empty() || !st.row.is_empty() {
        end_row(&mut st);
    }
    st.rows
}

// ---------------------------------------------------------------- mapPasswordRows
// `ImportLogin`; `otpauth` is None where the TS leaves the key absent.
pub struct Login {
    pub url: String,
    pub username: String,
    pub password: String,
    pub otpauth: Option<String>,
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

// `header.findIndex(h => names.includes(h))`
fn find<const N: usize>(header: &Row, names: [&str; N]) -> Option<usize> {
    let mut k: usize = 0;
    while k < header.cells.len() {
        let mut j: usize = 0;
        while j < N {
            if same_name(&header.cells[k], names[j]) {
                return Some(k);
            }
            j += 1;
        }
        k += 1;
    }
    None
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

// `r[col] ?? ''` (trimmed or not)
fn cell(row: &Row, col: usize, trim: bool) -> String {
    if col < row.cells.len() {
        return owned(&row.cells[col], trim);
    }
    String::new()
}

pub fn map_password_rows(rows: &Vec<Row>) -> Option<Vec<Login>> {
    let url_names: [&str; 5] = ["url", "website", "login_uri", "hostname", "web site"];
    let user_names: [&str; 4] = ["username", "user name", "login", "login_username"];
    let password_names: [&str; 2] = ["password", "login_password"];
    let otp_names: [&str; 2] = ["otpauth", "otpauth url"];
    if rows.is_empty() {
        return None;
    }
    let header = &rows[0];
    let Some(url) = find(header, url_names) else {
        return None;
    };
    let Some(password) = find(header, password_names) else {
        return None;
    };
    let user = find(header, user_names);
    let otp = find(header, otp_names);
    let mut items: Vec<Login> = Vec::new();
    let mut i: usize = 1;
    while i < rows.len() {
        let row = &rows[i];
        let mut name = String::new();
        if let Some(col) = user {
            name = cell(row, col, false);
        }
        let mut otpauth: Option<String> = None;
        if let Some(col) = otp {
            let code = cell(row, col, true);
            if !code.is_empty() {
                otpauth = Some(code);
            }
        }
        items.push(Login {
            url: cell(row, url, true),
            username: name,
            password: cell(row, password, false),
            otpauth,
        });
        i += 1;
    }
    Some(items)
}
