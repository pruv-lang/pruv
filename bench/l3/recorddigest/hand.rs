struct Sha {
    h: [u32; 8],
    block: [u8; 64],
    count: i64,
}
fn init() -> Sha {
    Sha {
        h: [
            1779033703, 3144134277, 1013904242, 2773480762, 1359893119, 2600822924, 528734635,
            1541459225,
        ],
        block: [0; 64],
        count: 0,
    }
}
fn low(x: i64) -> u32 {
    x as u32
}
fn rot(x: u32, k: i64) -> i64 {
    x.rotate_right(k as u32) as i64
}
fn compress(state: &mut Sha) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        let j = i * 4;
        w[i] = u32::from_be_bytes([
            state.block[j],
            state.block[j + 1],
            state.block[j + 2],
            state.block[j + 3],
        ]);
    }
    let k: [u32; 64] = [
        1116352408, 1899447441, 3049323471, 3921009573, 961987163, 1508970993, 2453635748,
        2870763221, 3624381080, 310598401, 607225278, 1426881987, 1925078388, 2162078206,
        2614888103, 3248222580, 3835390401, 4022224774, 264347078, 604807628, 770255983,
        1249150122, 1555081692, 1996064986, 2554220882, 2821834349, 2952996808, 3210313671,
        3336571891, 3584528711, 113926993, 338241895, 666307205, 773529912, 1294757372, 1396182291,
        1695183700, 1986661051, 2177026350, 2456956037, 2730485921, 2820302411, 3259730800,
        3345764771, 3516065817, 3600352804, 4094571909, 275423344, 430227734, 506948616, 659060556,
        883997877, 958139571, 1322822218, 1537002063, 1747873779, 1955562222, 2024104815,
        2227730452, 2361852424, 2428436474, 2756734187, 3204031479, 3329325298,
    ];
    for i in 16..64 {
        let x = w[i - 15];
        let y = w[i - 2];
        let s0 = low(rot(x, 7) ^ rot(x, 18) ^ ((x >> 3) as i64));
        let s1 = low(rot(y, 17) ^ rot(y, 19) ^ ((y >> 10) as i64));
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let mut v = state.h;
    for i in 0..64 {
        let a = v[0];
        let e = v[4];
        let ch = (e & v[5]) ^ (!e & v[6]);
        let maj = (a & v[1]) ^ (a & v[2]) ^ (v[1] & v[2]);
        let sa = low(rot(a, 2) ^ rot(a, 13) ^ rot(a, 22));
        let se = low(rot(e, 6) ^ rot(e, 11) ^ rot(e, 25));
        let t = v[7]
            .wrapping_add(se)
            .wrapping_add(ch)
            .wrapping_add(k[i])
            .wrapping_add(w[i]);
        v[7] = v[6];
        v[6] = v[5];
        v[5] = e;
        v[4] = v[3].wrapping_add(t);
        v[3] = v[2];
        v[2] = v[1];
        v[1] = a;
        v[0] = t.wrapping_add(sa).wrapping_add(maj);
    }
    for i in 0..8 {
        state.h[i] = state.h[i].wrapping_add(v[i]);
    }
}
fn feed(state: &mut Sha, b: u8) {
    let pos = (state.count & 63) as usize;
    state.block[pos] = b;
    state.count = state.count.wrapping_add(1);
    if pos == 63 {
        compress(state)
    }
}
fn text(state: &mut Sha, s: &str) {
    for b in s.bytes() {
        feed(state, b)
    }
}
fn finish(state: &mut Sha) -> String {
    let bits = state.count.wrapping_mul(8) as u64;
    feed(state, 128);
    let pad = (120 - (state.count & 63)) & 63;
    for _ in 0..pad {
        feed(state, 0)
    }
    for b in bits.to_be_bytes() {
        feed(state, b)
    }
    let mut out = String::with_capacity(64);
    for i in 0..64 {
        let digit = state.h[i / 8] >> (28 - 4 * (i % 8)) & 15;
        out.push(b"0123456789abcdef"[digit as usize] as char);
    }
    out
}
use std::fmt::Write;
pub enum Cell {
    Null,
    Num(f64),
    Text(String),
    Blob(Vec<u8>),
}
pub struct Row {
    pub cells: Vec<Cell>,
}
pub struct Table {
    pub name: String,
    pub keys: Vec<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}
pub struct Definition {
    pub kind: String,
    pub name: String,
    pub sql: Option<String>,
}
pub struct TableDigest {
    pub name: String,
    pub rows: usize,
    pub sha256: String,
}
pub struct RecordDigest {
    pub user_version: i64,
    pub schema: String,
    pub tables: Vec<TableDigest>,
}
pub struct Record {
    pub owner: String,
    pub id: String,
    pub record: String,
}
#[derive(Clone, Copy)]
pub struct Unit {
    pub offset: usize,
    pub code: i64,
}
pub struct JsText {
    pub text: String,
    pub units: Vec<Unit>,
}
pub struct SessionCopy {
    pub session_id: String,
    pub id: JsText,
    pub name: JsText,
    pub size: f64,
    pub sha256: JsText,
}
pub struct ProjectCopy {
    pub project_id: String,
    pub id: String,
    pub name: JsText,
    pub size: Option<f64>,
    pub sha256: Option<JsText>,
}
pub struct Copies {
    pub copies: Vec<SessionCopy>,
    pub project_copies: Vec<ProjectCopy>,
}
// JSON scanner and JS whitespace from lairlink. Retain atom text for coercion.
fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    s.get(lo..hi).unwrap_or("")
}
fn trim(s: &str) -> &str {
    let lo: usize = trim_start(s, 0, s.len());
    return part(s, lo, trim_end(s, lo, s.len()));
}
fn digit(b: u8) -> bool {
    return b >= 48 && b <= 57;
}
fn hex_digit(c: u8) -> i64 {
    if digit(c) {
        return c as i64 - 48;
    }
    if c >= 65 && c <= 70 {
        return c as i64 - 55;
    }
    if c >= 97 && c <= 102 {
        return c as i64 - 87;
    }
    return -1;
}
fn hex4(s: &str, start: usize) -> i64 {
    if start > s.len() || start + 4 > s.len() {
        return -1;
    }
    let mut n: i64 = 0;
    for i in start..start + 4 {
        let d: i64 = hex_digit(s.as_bytes()[i]);
        if d < 0 {
            return -1;
        }
        n = n * 16 + d;
    }
    return n;
}
struct Quoted {
    units: Vec<Unit>,
    text: String,
    end: usize,
}
fn quoted(s: &str, start: usize) -> Option<Quoted> {
    let mut out: String = String::new();
    let mut units: Vec<Unit> = Vec::new();
    let mut run: usize = start + 1;
    let mut i: usize = run;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b < 32 {
            return None;
        }
        if b != 34 && b != 92 {
            i += 1;
            continue;
        }
        out.push_str(part(s, run, i));
        i += 1;
        if b == 34 {
            return Some(Quoted {
                units: units,
                text: out,
                end: i,
            });
        }
        if i >= s.len() {
            return None;
        }
        let e: u8 = s.as_bytes()[i];
        i += 1;
        if e == 34 || e == 47 || e == 92 {
            out.push(e as char);
        } else if e == 98 {
            out.push('\u{8}');
        } else if e == 102 {
            out.push('\u{c}');
        } else if e == 110 {
            out.push('\n');
        } else if e == 114 {
            out.push('\r');
        } else if e == 116 {
            out.push('\t');
        } else if e == 117 {
            let mut c: i64 = hex4(s, i);
            if c < 0 {
                return None;
            }
            i += 4;
            if c >= 55296
                && c < 56320
                && i + 6 <= s.len()
                && s.as_bytes()[i] == 92
                && s.as_bytes()[i + 1] == 117
            {
                let low: i64 = hex4(s, i + 2);
                if low >= 56320 && low < 57344 {
                    c = 65536 + (c - 55296) * 1024 + (low - 56320);
                    i += 6;
                }
            }
            if c >= 55296 && c < 57344 {
                units.push(Unit {
                    offset: out.len(),
                    code: c,
                });
                c = 65533;
            }
            out.push(char::from_u32(c as u32).unwrap());
        } else {
            return None;
        }
        run = i;
    }
    return None;
}
fn atom_end(s: &str, start: usize) -> usize {
    let rest: &str = part(s, start, s.len());
    if rest.starts_with("true") || rest.starts_with("null") {
        return start + 4;
    }
    if rest.starts_with("false") {
        return start + 5;
    }
    let mut i: usize = start;
    if s.as_bytes()[i] == 45 {
        i += 1;
    }
    if i >= s.len() || !digit(s.as_bytes()[i]) {
        return start;
    }
    if s.as_bytes()[i] == 48 {
        i += 1;
    } else {
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    if i < s.len() && s.as_bytes()[i] == 46 {
        i += 1;
        if i >= s.len() || !digit(s.as_bytes()[i]) {
            return start;
        }
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    if i < s.len() && (s.as_bytes()[i] == 69 || s.as_bytes()[i] == 101) {
        i += 1;
        if i < s.len() && (s.as_bytes()[i] == 43 || s.as_bytes()[i] == 45) {
            i += 1;
        }
        if i >= s.len() || !digit(s.as_bytes()[i]) {
            return start;
        }
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    return i;
}
// Preorder tokens. No recursion on user-controlled nesting.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Object,
    Array,
    Key,
    Text,
    Atom,
}
struct Token {
    units: Vec<Unit>,
    kind: Kind,
    depth: usize,
    text: String,
}
#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Value,
    FirstItem,
    FirstKey,
    Key,
    Colon,
    After,
}
fn parse_json(s: &str) -> Option<Vec<Token>> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut objects: Vec<bool> = Vec::new();
    let mut state: Expect = Expect::Value;
    let mut i: usize = 0;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b == 32 || b == 9 || b == 10 || b == 13 {
            i += 1;
            continue;
        }
        let depth: usize = objects.len();
        if b == 125 || b == 93 {
            if depth == 0 || objects[depth - 1] != (b == 125) {
                return None;
            }
            if state != Expect::After && state != Expect::FirstKey && state != Expect::FirstItem {
                return None;
            }
            let popped: Option<bool> = objects.pop();
            state = Expect::After;
            i += 1;
            continue;
        }
        if state == Expect::After {
            if depth == 0 || b != 44 {
                return None;
            }
            if objects[depth - 1] {
                state = Expect::Key;
            } else {
                state = Expect::Value;
            }
            i += 1;
            continue;
        }
        if state == Expect::Colon {
            if b != 58 {
                return None;
            }
            state = Expect::Value;
            i += 1;
            continue;
        }
        let key: bool = state == Expect::FirstKey || state == Expect::Key;
        if b == 34 {
            if let Some(mut q) = quoted(s, i) {
                i = q.end;
                let kind: Kind = if key { Kind::Key } else { Kind::Text };
                tokens.push(Token {
                    units: std::mem::take(&mut q.units),
                    kind: kind,
                    depth: depth,
                    text: std::mem::take(&mut q.text),
                });
                if key {
                    state = Expect::Colon;
                } else {
                    state = Expect::After;
                }
            } else {
                return None;
            }
        } else if key {
            return None;
        } else if b == 123 || b == 91 {
            let object: bool = b == 123;
            let tag: Kind = if object { Kind::Object } else { Kind::Array };
            tokens.push(Token {
                units: Vec::new(),
                kind: tag,
                depth: depth,
                text: String::new(),
            });
            objects.push(object);
            if object {
                state = Expect::FirstKey;
            } else {
                state = Expect::FirstItem;
            }
            i += 1;
        } else {
            let end: usize = atom_end(s, i);
            if end <= i {
                return None;
            }
            tokens.push(Token {
                units: Vec::new(),
                kind: Kind::Atom,
                depth: depth,
                text: part(s, i, end).to_owned(),
            });
            i = end;
            state = Expect::After;
        }
    }
    if !objects.is_empty() || state != Expect::After {
        return None;
    }
    return Some(tokens);
}

fn member(tokens: &[Token], object: usize, end: usize, key: &str) -> usize {
    let mut found = end;
    let depth = tokens[object].depth + 1;
    for i in object + 1..end {
        let t = &tokens[i];
        if t.depth == depth && t.kind == Kind::Key && t.text == key {
            found = i + 1;
        }
    }
    found
}
fn after(tokens: &[Token], pos: usize) -> usize {
    let mut i = pos + 1;
    while i < tokens.len() && tokens[i].depth > tokens[pos].depth {
        i += 1;
    }
    i
}
fn text_index(tokens: &[Token], object: usize, end: usize, key: &str) -> Option<usize> {
    let i = member(tokens, object, end, key);
    if i < end && tokens[i].kind == Kind::Text {
        Some(i)
    } else {
        None
    }
}
struct Numbers {
    raw: String,
    rendered: String,
}
fn number(rendered: &mut String, raw: &mut String, x: f64) {
    rendered.clear();
    if x == 0.0 {
        rendered.push('0');
        return;
    }
    if x.is_nan() {
        rendered.push_str("NaN");
        return;
    }
    if x < 0.0 {
        rendered.push('-')
    }
    if x.is_infinite() {
        rendered.push_str("Infinity");
        return;
    }
    raw.clear();
    write!(raw, "{}", x.abs()).unwrap();
    tie_even(raw, x.abs());
    let s = raw.as_str();
    let n = s.len();
    if (1e-6..1e21).contains(&x.abs()) {
        rendered.push_str(s);
        return;
    }
    let mut start = 0;
    while start < n && matches!(s.as_bytes()[start], b'0' | b'.') {
        start += 1
    }
    let mut end = n;
    while end > start && s.as_bytes()[end - 1] == 48 {
        end -= 1
    }
    if start < n {
        rendered.push(s.as_bytes()[start] as char);
        if end > start + 1 {
            rendered.push('.');
            rendered.push_str(&s[start + 1..end])
        }
        rendered.push('e');
        if start == 0 {
            rendered.push('+')
        }
        let exp = if start == 0 {
            n as i64 - 1
        } else {
            1 - start as i64
        };
        write!(rendered, "{exp}").unwrap();
    }
}
fn json_text(h: &mut Sha, s: &str) {
    feed(h, 34);
    let hex = b"0123456789abcdef";
    for b in s.bytes() {
        match b {
            34 | 92 => {
                feed(h, 92);
                feed(h, b)
            }
            8 => text(h, "\\b"),
            9 => text(h, "\\t"),
            10 => text(h, "\\n"),
            12 => text(h, "\\f"),
            13 => text(h, "\\r"),
            0..=31 => {
                text(h, "\\u00");
                feed(h, hex[b as usize / 16]);
                feed(h, hex[b as usize % 16])
            }
            _ => feed(h, b),
        }
    }
    feed(h, 34)
}
pub fn digest_schema(defs: &[Definition]) -> String {
    let mut h = init();
    feed(&mut h, 91);
    for (i, d) in defs.iter().enumerate() {
        if i != 0 {
            feed(&mut h, 44)
        }
        text(&mut h, "{\"type\":");
        json_text(&mut h, &d.kind);
        text(&mut h, ",\"name\":");
        json_text(&mut h, &d.name);
        text(&mut h, ",\"sql\":");
        match &d.sql {
            Some(s) => json_text(&mut h, s),
            None => text(&mut h, "null"),
        }
        feed(&mut h, 125)
    }
    feed(&mut h, 93);
    finish(&mut h)
}
fn sqlite_prefix(name: &str) -> bool {
    if name.len() < 6 {
        return false;
    }
    for i in 0..6 {
        if name.as_bytes()[i] | 32 != b"sqlite"[i] {
            return false;
        }
    }
    true
}
pub fn record_table_names(defs: &[Definition]) -> Vec<String> {
    let mut names = Vec::new();
    for d in defs {
        if d.kind == "table" && !(d.name.len() > 6 && sqlite_prefix(&d.name)) {
            names.push(d.name.clone())
        }
    }
    names
}
fn quote(out: &mut String, name: &str) {
    out.push('"');
    for c in name.chars() {
        if c == '"' {
            out.push('"')
        }
        out.push(c)
    }
    out.push('"')
}
pub fn query(name: &str, keys: &[String]) -> String {
    let mut sql = String::from("SELECT * FROM ");
    quote(&mut sql, name);
    sql.push_str(" ORDER BY ");
    if keys.is_empty() {
        sql.push('1')
    }
    for (i, key) in keys.iter().enumerate() {
        if i != 0 {
            sql.push_str(", ")
        }
        quote(&mut sql, key)
    }
    sql
}
fn decimal(h: &mut Sha, mut x: usize) {
    let mut digits = [0u8; 20];
    let mut n = 0;
    while n < 20 {
        digits[n] = (x % 10 + 48) as u8;
        n += 1;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        feed(h, digits[n])
    }
}
fn blob(h: &mut Sha, bytes: &[u8]) {
    feed(h, 123);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 {
            feed(h, 44)
        }
        feed(h, 34);
        decimal(h, i);
        text(h, "\":");
        decimal(h, b as usize)
    }
    feed(h, 125)
}
struct Column {
    pos: usize,
    rank: i64,
}
fn rank(s: &str) -> i64 {
    if s.is_empty() || s.len() > 10 || (s.len() > 1 && s.starts_with('0')) {
        return 4294967295;
    }
    let mut n = 0;
    for b in s.bytes() {
        if !digit(b) {
            return 4294967295;
        }
        n = n * 10 + b as i64 - 48;
        if n >= 4294967295 {
            return 4294967295;
        }
    }
    n
}
fn order(columns: &[String]) -> Vec<Column> {
    let mut out = Vec::with_capacity(columns.len());
    for (pos, s) in columns.iter().enumerate() {
        out.push(Column { pos, rank: rank(s) })
    }
    out.sort_by_key(|c| c.rank);
    out
}
fn hash_row(h: &mut Sha, buf: &mut Numbers, columns: &[String], indices: &[Column], row: &Row) {
    feed(h, 123);
    for (j, col) in indices.iter().enumerate() {
        let i = col.pos;
        if i < columns.len() && i < row.cells.len() {
            if j > 0 {
                feed(h, 44)
            }
            json_text(h, &columns[i]);
            feed(h, 58);
            match &row.cells[i] {
                Cell::Null => text(h, "null"),
                Cell::Text(s) => json_text(h, s),
                Cell::Blob(b) => blob(h, b),
                Cell::Num(x) => {
                    if x.is_finite() {
                        number(&mut buf.rendered, &mut buf.raw, *x);
                        text(h, &buf.rendered)
                    } else {
                        text(h, "null")
                    }
                }
            }
        }
    }
    text(h, "}\n")
}
pub fn digest_tables(tables: &[Table]) -> Vec<TableDigest> {
    let mut out = Vec::with_capacity(tables.len());
    for table in tables {
        let mut h = init();
        let mut buf = Numbers {
            raw: String::new(),
            rendered: String::new(),
        };
        let indices = order(&table.columns);
        for row in &table.rows {
            hash_row(&mut h, &mut buf, &table.columns, &indices, row)
        }
        out.push(TableDigest {
            name: table.name.clone(),
            rows: table.rows.len(),
            sha256: finish(&mut h),
        });
    }
    out
}
pub fn digest_records(user_version: i64, defs: &[Definition], tables: &[Table]) -> RecordDigest {
    RecordDigest {
        user_version,
        schema: digest_schema(defs),
        tables: digest_tables(tables),
    }
}

fn append_text(out: &mut String, units: &mut Vec<Unit>, t: &Token, start: usize) {
    let base = out.len();
    for u in &t.units {
        if u.offset >= start && u.offset < t.text.len() {
            units.push(Unit {
                offset: base + (u.offset - start),
                code: u.code,
            })
        }
    }
    out.push_str(part(&t.text, start, t.text.len()))
}
fn parse_decimal(s: &str) -> Option<f64> {
    s.parse().ok()
}
fn js_string(ts: &[Token], pos: usize, end: usize) -> JsText {
    let mut out = String::new();
    let mut units = Vec::new();
    if pos >= end {
        out.push_str("undefined")
    }
    let mut i = pos;
    while i < end {
        let t = &ts[i];
        if i > pos && ts[i - 1].depth >= t.depth {
            out.push(',')
        }
        if t.kind == Kind::Array {
            i += 1
        } else {
            if t.kind == Kind::Text {
                append_text(&mut out, &mut units, t, 0)
            } else if t.kind == Kind::Object {
                out.push_str("[object Object]")
            } else if matches!(t.text.as_str(), "true" | "false" | "null") {
                if i == pos || t.text != "null" {
                    out.push_str(&t.text)
                }
            } else if let Some(x) = parse_decimal(&t.text) {
                let mut rendered = String::new();
                let mut raw = String::new();
                number(&mut rendered, &mut raw, x);
                out.push_str(&rendered)
            }
            i = after(ts, i)
        }
        if i >= ts.len() || ts[i].depth <= ts[pos].depth {
            break;
        }
    }
    JsText { text: out, units }
}
fn numeric(s: &str) -> f64 {
    let v = trim(s);
    match v {
        "" => return 0.0,
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if v.len() > 2 && v.starts_with('0') {
        let radix = match v.as_bytes()[1] | 32 {
            120 => 16,
            98 => 2,
            111 => 8,
            _ => 0,
        };
        if radix > 0 {
            let width = match radix {
                16 => 4,
                8 => 3,
                _ => 1,
            };
            let mut n = 0i64;
            let mut scale = 1.0;
            for &b in &v.as_bytes()[2..] {
                let d = hex_digit(b);
                if d < 0 || d >= radix {
                    return f64::NAN;
                }
                for k in 0..width {
                    let bit = (d >> (width - 1 - k)) & 1;
                    if n < 1 << 54 {
                        n = n * 2 + bit
                    } else {
                        n |= bit;
                        scale *= 2.0
                    }
                }
            }
            return n as f64 * scale;
        }
    }
    for b in v.bytes() {
        if !digit(b) && !matches!(b, 43 | 45 | 46 | 69 | 101) {
            return f64::NAN;
        }
    }
    v.parse().unwrap_or(f64::NAN)
}
fn js_number(ts: &[Token], pos: usize, end: usize) -> f64 {
    if pos >= end {
        return f64::NAN;
    }
    let t = &ts[pos];
    match t.kind {
        Kind::Atom if t.text == "true" => 1.0,
        Kind::Atom if t.text == "false" || t.text == "null" => 0.0,
        Kind::Array => numeric(&js_string(ts, pos, end).text),
        Kind::Object => f64::NAN,
        _ => numeric(&t.text),
    }
}
fn copy_mode(ts: &[Token], pos: usize, end: usize) -> bool {
    text_index(ts, pos, end, "mode").is_some_and(|m| ts[m].text == "copy")
}
fn collect(out: &mut Vec<SessionCopy>, owner: &str, ts: &[Token], p: usize, end: usize, key: &str) {
    let a = member(ts, p, end, key);
    if a >= end {
        return;
    }
    let limit = after(ts, a);
    let mut i = if ts[a].kind == Kind::Array { a + 1 } else { a };
    while i < limit {
        let next = after(ts, i);
        if copy_mode(ts, i, next) {
            out.push(SessionCopy {
                session_id: owner.to_owned(),
                id: js_string(ts, member(ts, i, next, "id"), next),
                name: js_string(ts, member(ts, i, next, "name"), next),
                size: js_number(ts, member(ts, i, next, "size"), next),
                sha256: js_string(ts, member(ts, i, next, "sha256"), next),
            })
        }
        i = next
    }
}
fn turn_files(out: &mut Vec<SessionCopy>, owner: &str, ts: &[Token], p: usize, end: usize) {
    collect(out, owner, ts, p, end, "attachments");
    let a = member(ts, p, end, "steers");
    if a >= end {
        return;
    }
    let limit = after(ts, a);
    let mut i = a + 1;
    while i < limit {
        let next = after(ts, i);
        collect(out, owner, ts, i, next, "attachments");
        i = next
    }
}
fn session_files(out: &mut Vec<SessionCopy>, owner: &str, ts: &[Token]) {
    let n = ts.len();
    if n == 0 {
        return;
    }
    let a = member(ts, 0, n, "turns");
    if a < n {
        let limit = after(ts, a);
        let mut i = a + 1;
        while i < limit {
            let next = after(ts, i);
            turn_files(out, owner, ts, i, next);
            i = next
        }
    }
    collect(out, owner, ts, 0, n, "pendingAttachments");
    collect(out, owner, ts, 0, n, "excludedScenes")
}
fn basename(t: &Token) -> JsText {
    let mut start = 0;
    for (i, b) in t.text.bytes().enumerate() {
        if b == 47 || b == 92 {
            start = i + 1
        }
    }
    let mut out = String::new();
    let mut units = Vec::new();
    append_text(&mut out, &mut units, t, start);
    JsText { text: out, units }
}
fn project_file(out: &mut Vec<ProjectCopy>, r: &Record, ts: &[Token]) {
    let n = ts.len();
    if n == 0 || !copy_mode(ts, 0, n) {
        return;
    }
    if let Some(p) = text_index(ts, 0, n, "path") {
        let i = member(ts, 0, n, "size");
        let size = if i < n && ts[i].kind == Kind::Atom {
            parse_decimal(&ts[i].text)
        } else {
            None
        };
        let sha256 = text_index(ts, 0, n, "sourceVersion").map(|v| js_string(ts, v, n));
        out.push(ProjectCopy {
            project_id: r.owner.clone(),
            id: r.id.clone(),
            name: basename(&ts[p]),
            size,
            sha256,
        })
    }
}
fn has_table(defs: &[Definition], name: &str) -> bool {
    for d in defs {
        if d.kind == "table" && d.name == name {
            return true;
        }
    }
    false
}
pub fn find_copies(
    defs: &[Definition],
    sessions: &[Record],
    turns: &[Record],
    projects: &[Record],
) -> Copies {
    let mut out = Vec::new();
    for r in sessions {
        if r.record.contains("\"copy\"") {
            if let Some(ts) = parse_json(&r.record) {
                session_files(&mut out, &r.owner, &ts)
            }
        }
    }
    if has_table(defs, "turns") {
        for r in turns {
            if r.record.contains("\"copy\"") {
                if let Some(ts) = parse_json(&r.record) {
                    if !ts.is_empty() {
                        turn_files(&mut out, &r.owner, &ts, 0, ts.len())
                    }
                }
            }
        }
    }
    let mut sources = Vec::new();
    if has_table(defs, "project_sources") {
        for r in projects {
            if let Some(ts) = parse_json(&r.record) {
                project_file(&mut sources, r, &ts)
            }
        }
    }
    Copies {
        copies: out,
        project_copies: sources,
    }
}

fn tie_even(raw: &mut String, x: f64) {
    let n = raw.len();
    if n == 0 {
        return;
    }
    let b = raw.as_bytes()[n - 1];
    if !(49..=57).contains(&b) || b % 2 == 0 {
        return;
    }
    let mut y = x;
    let mut i = n;
    while i > 0 {
        i -= 1;
        if raw.as_bytes()[i] == 46 {
            if y.fract() == 0.5 && raw.is_char_boundary(n - 1) {
                raw.truncate(n - 1);
                raw.push((b - 1) as char)
            }
            return;
        }
        y *= 2.0
    }
}
