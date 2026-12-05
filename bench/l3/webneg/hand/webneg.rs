fn space(b: u8) -> bool {
    return b == 32 || (9 <= b && b <= 13);
}

fn fold(b: u8) -> u8
{
    if 65 <= b && b <= 90 { return b + 32; }
    return b;
}

fn skip_space(s: &[u8], a: usize, b: usize) -> usize
{
    let mut i = a;
    while i < b && space(s[i])
    { i = i + 1; }
    return i;
}

fn trim_end(s: &[u8], a: usize, b: usize) -> usize
{
    let mut i = b;
    while i > a && space(s[i - 1])
    { i = i - 1; }
    return i;
}

fn find_delimiter(s: &[u8], a: usize, b: usize, mark: u8) -> usize
{
    let mut i = a;
    while i < b && s[i] != mark
    { i = i + 1; }
    return i;
}

pub fn cache_control(rel_key: &str, has_hash: bool) -> i64
{
    let s: &[u8] = rel_key.as_bytes();
    let n = s.len();
    let htm = n >= 4 && s[n - 4] == 46 && fold(s[n - 3]) == 104
        && fold(s[n - 2]) == 116 && fold(s[n - 1]) == 109;
    let html = n >= 5 && s[n - 5] == 46 && fold(s[n - 4]) == 104
        && fold(s[n - 3]) == 116 && fold(s[n - 2]) == 109 && fold(s[n - 1]) == 108;
    if !has_hash || htm || html { return 0; }
    return 1;
}

pub fn compressible_ext(ext: &str) -> bool
{
    return ext == ".js" || ext == ".css" || ext == ".html"
        || ext == ".svg" || ext == ".json" || ext == ".ttf"
        || ext == ".txt";
}

// Kinds 0, 1, 2 and 3 denote unset, zero, one and a positive decimal.
// Integer digits have no leading zeros. Fraction digits have no trailing zeros.
struct Weight { kind: usize, whole: usize, whole_end: usize, frac: usize, frac_end: usize }

fn literal_weight(kind: usize) -> Weight
{
    return Weight { kind: kind, whole: 0, whole_end: 0, frac: 0, frac_end: 0 };
}

fn parse_weight(s: &[u8], a: usize, b: usize) -> Weight
{
    let q = skip_space(s, a, b);
    if q == b || fold(s[q]) != 113 { return literal_weight(0); }
    let eq = skip_space(s, q + 1, b);
    if eq == b || s[eq] != 61 { return literal_weight(0); }
    let digits = skip_space(s, eq + 1, b);
    let mut i = digits;
    let mut dot = b;
    let mut many_dots = false;
    let mut whole = digits;
    let mut frac_end = digits;
    while i < b
    {
        let byte = s[i];
        if byte == 46 {
            if dot == b { dot = i; frac_end = i + 1; }
            else { many_dots = true; }
        } else if 48 <= byte && byte <= 57 {
            if dot == b && i == whole && byte == 48 { whole = i + 1; }
            if dot != b && byte != 48 { frac_end = i + 1; }
        } else { break; }
        i = i + 1;
    }
    if i == digits || skip_space(s, i, b) != b { return literal_weight(0); }
    if many_dots { return literal_weight(1); }
    let whole_end = if dot == b { i } else { dot };
    let frac = if dot == b { i } else { dot + 1 };
    if whole == whole_end && frac_end <= frac { return literal_weight(1); }
    if frac_end < frac { frac_end = frac; }
    return Weight { kind: 3, whole: whole, whole_end: whole_end, frac: frac, frac_end: frac_end };
}

fn coding(s: &[u8], a: usize, b: usize) -> usize
{
    if b - a == 2 && fold(s[a]) == 98 && fold(s[a + 1]) == 114 { return 1; }
    if b - a == 4 && fold(s[a]) == 103 && fold(s[a + 1]) == 122
        && fold(s[a + 2]) == 105 && fold(s[a + 3]) == 112 { return 2; }
    if b - a == 1 && s[a] == 42 { return 3; }
    return 0;
}

fn br_at_least(s: &[u8], br: Weight, gzip: Weight) -> bool
{
    let a = if br.kind == 2 { 1 } else { br.whole_end - br.whole };
    let b = if gzip.kind == 2 { 1 } else { gzip.whole_end - gzip.whole };
    if a != b { return a > b; }
    let mut i = 0;
    while i < a
    {
        let x = if br.kind == 2 { 49 } else { s[br.whole + i] };
        let y = if gzip.kind == 2 { 49 } else { s[gzip.whole + i] };
        if x != y { return x > y; }
        i = i + 1;
    }
    let x_len = br.frac_end - br.frac;
    let y_len = gzip.frac_end - gzip.frac;
    i = 0;
    while i < x_len && i < y_len
    {
        let x = s[br.frac + i];
        let y = s[gzip.frac + i];
        if x != y { return x > y; }
        i = i + 1;
    }
    // With trailing zeros removed, the longer equal-prefix fraction is larger.
    return x_len >= y_len;
}

pub fn pick_encoding(header: &str) -> i64
{
    let s: &[u8] = header.as_bytes();
    let n = s.len();
    let mut br = literal_weight(0);
    let mut gzip = literal_weight(0);
    let mut star = literal_weight(1);
    let mut part = 0;
    while part < n
    {
        let comma = find_delimiter(s, part, n, 44);
        let start = skip_space(s, part, comma);
        let end = trim_end(s, start, comma);
        let mut semi = find_delimiter(s, start, end, 59);
        if semi != start {
            let name_end = trim_end(s, start, semi);
            let code = coding(s, start, name_end);
            if code != 0 {
                let mut weight = literal_weight(2);
                while semi < end
                {
                    let next = find_delimiter(s, semi + 1, end, 59);
                    let parsed = parse_weight(s, semi + 1, next);
                    if parsed.kind != 0 { weight = parsed; }
                    semi = next;
                }
                if code == 1 { br = weight; }
                else if code == 2 { gzip = weight; }
                else { star = weight; }
            }
        }
        part = if comma == n { n } else { comma + 1 };
    }
    if br.kind == 0 {
        br = Weight { kind: star.kind, whole: star.whole, whole_end: star.whole_end, frac: star.frac, frac_end: star.frac_end };
    }
    if gzip.kind == 0 { gzip = star; }
    if br.kind == 1 && gzip.kind == 1 { return 0; }
    if br_at_least(s, br, gzip) { return 1; }
    return 2;
}

fn quoted_hash(s: &[u8], a: usize, b: usize, hash: &[u8]) -> bool
{
    if b - a < 2 { return false; }
    if b - a - 2 != hash.len() || s[a] != 34 || s[b - 1] != 34 { return false; }
    let mut i = 0;
    while i < hash.len()
    {
        if s[a + 1 + i] != hash[i] { return false; }
        i = i + 1;
    }
    return true;
}

pub fn etag_matches(header: &str, hash: &str) -> bool
{
    let s: &[u8] = header.as_bytes();
    let digest: &[u8] = hash.as_bytes();
    let n = s.len();
    let mut part = 0;
    while part < n
    {
        let comma = find_delimiter(s, part, n, 44);
        let mut start = skip_space(s, part, comma);
        let end = trim_end(s, start, comma);
        if end - start == 1 && s[start] == 42 { return true; }
        if end - start >= 2 && s[start] == 87 && s[start + 1] == 47 {
            start = start + 2;
        }
        if quoted_hash(s, start, end, digest) { return true; }
        part = if comma == n { n } else { comma + 1 };
    }
    return false;
}
