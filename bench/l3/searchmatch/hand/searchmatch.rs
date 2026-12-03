// LMAP-X hand Rust: the search match rules of Lair 657ef63e (src/logic/search-match.ts), same behaviour as the TS.
// Unit: scoring works on UTF-16 code units (`charCodeAt`, `indexOf`, `length`): text and tokens become `Vec<u16>`
// once per call, positions are i64 unit indices, a unit past the end (`charCodeAt` NaN) is -1. searchTokens only
// splits on and lower-cases ASCII bytes, so it walks the UTF-8 bytes and the pieces are the same strings.
// Known differences (README.md): NFC is a precondition (KD-1), lower-casing is ASCII (KD-2), `\s` is ASCII (KD-3).
#![allow(dead_code)]

const SYLLABLE_FIRST: i64 = 0xAC00;
const SYLLABLE_LAST: i64 = 0xD7A3;

// CHOSEONG.indexOf(c): the 19 initial jamo (l4), -1 when c is not one
fn cho_index(c: i64) -> i64 {
    let t: [i64; 19] = [0x3131, 0x3132, 0x3134, 0x3137, 0x3138, 0x3139, 0x3141, 0x3142, 0x3143, 0x3145, 0x3146, 0x3147,
        0x3148, 0x3149, 0x314A, 0x314B, 0x314C, 0x314D, 0x314E];
    let mut i = 0;
    while i < 19 {
        if t[i] == c {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// JONGSEONG[j] (l19): ' ' then the 27 final jamo
fn jong_at(j: i64) -> i64 {
    let t: [i64; 28] = [0x20, 0x3131, 0x3132, 0x3133, 0x3134, 0x3135, 0x3136, 0x3137, 0x3139, 0x313A, 0x313B, 0x313C,
        0x313D, 0x313E, 0x313F, 0x3140, 0x3141, 0x3142, 0x3144, 0x3145, 0x3146, 0x3147, 0x3148, 0x314A, 0x314B, 0x314C,
        0x314D, 0x314E];
    t[j as usize]
}

// JONGSEONG.indexOf(c), -1 when c is not one
fn jong_index(c: i64) -> i64 {
    let mut j = 0;
    while j < 28 {
        if jong_at(j) == c {
            return j;
        }
        j += 1;
    }
    -1
}

// COMPOUND (l20): the row of compound final c (its two pieces are front / back), -1 when c is not one
fn compound_row(c: i64) -> i64 {
    let key: [i64; 11] = [0x3133, 0x3135, 0x3136, 0x313A, 0x313B, 0x313C, 0x313D, 0x313E, 0x313F, 0x3140, 0x3144];
    let mut r = 0;
    while r < 11 {
        if key[r] == c {
            return r as i64;
        }
        r += 1;
    }
    -1
}

fn compound_front(r: i64) -> i64 {
    let t: [i64; 11] = [0x3131, 0x3134, 0x3134, 0x3139, 0x3139, 0x3139, 0x3139, 0x3139, 0x3139, 0x3139, 0x3142];
    t[r as usize]
}

fn compound_back(r: i64) -> i64 {
    let t: [i64; 11] = [0x3145, 0x3148, 0x314E, 0x3131, 0x3141, 0x3142, 0x3145, 0x314C, 0x314D, 0x314E, 0x3145];
    t[r as usize]
}

fn is_syllable(code: i64) -> bool {
    code >= SYLLABLE_FIRST && code <= SYLLABLE_LAST
}

fn cho_of(code: i64) -> i64 {
    if is_syllable(code) { (code - SYLLABLE_FIRST) / 588 } else { -1 }
}

// called only on syllables (same / same_last check first), so the division is on non-negative values
fn jong_of(code: i64) -> i64 {
    (code - SYLLABLE_FIRST) % 28
}

fn same_head(a: i64, b: i64) -> bool {
    (a - SYLLABLE_FIRST) / 28 == (b - SYLLABLE_FIRST) / 28
}

// l32: the possibly composing last syllable mine against text syllable code (next unit next, -1 past the end)
fn same_last(mine: i64, code: i64, next: i64) -> bool {
    if !is_syllable(code) || !same_head(mine, code) {
        return false;
    }
    let j = jong_of(mine);
    if j == 0 {
        return true;
    }
    let have = jong_of(code);
    let pair = compound_row(jong_at(have));
    if pair >= 0 && jong_index(compound_front(pair)) == j {
        return true;
    }
    let split = compound_row(jong_at(j));
    let rest = if split >= 0 { jong_index(compound_front(split)) } else { 0 };
    let moved = if split >= 0 { compound_back(split) } else { jong_at(j) };
    have == rest && cho_of(next) == cho_index(moved)
}

// l46
fn same(token: &[u16], k: i64, code: i64, next: i64) -> bool {
    let mine = token[k as usize] as i64;
    if mine == code {
        return true;
    }
    let cho = cho_index(mine);
    if cho >= 0 {
        return cho_of(code) == cho;
    }
    k == token.len() as i64 - 1 && is_syllable(mine) && same_last(mine, code, next)
}

// l55
fn plain(token: &[u16], k: i64) -> bool {
    cho_index(token[k as usize] as i64) < 0 && !(k == token.len() as i64 - 1 && is_syllable(token[k as usize] as i64))
}

// text[at] as i64, -1 past the end (`charCodeAt` NaN)
fn unit_at(text: &[u16], at: i64) -> i64 {
    if at < text.len() as i64 { text[at as usize] as i64 } else { -1 }
}

// l58
fn char_index(text: &[u16], token: &[u16], k: i64, from: i64) -> i64 {
    let n = text.len() as i64;
    if plain(token, k) {
        let c = token[k as usize];
        let mut at = from;
        while at < n {
            if text[at as usize] == c {
                return at;
            }
            at += 1;
        }
        return -1;
    }
    let mut at = from;
    while at < n {
        if same(token, k, text[at as usize] as i64, unit_at(text, at + 1)) {
            return at;
        }
        at += 1;
    }
    -1
}

// l65 on text[lo..] (pathMatchScore's file name is the tail of the path): the first start relative to lo, or -1
fn index_of_token(text: &[u16], lo: i64, token: &[u16]) -> i64 {
    let n = text.len() as i64;
    let m = token.len() as i64;
    let mut simple = true;
    let mut k = 0;
    while k < m && simple {
        simple = plain(token, k);
        k += 1;
    }
    if simple {
        let mut start = lo;
        while start + m <= n {
            if text[start as usize..(start + m) as usize] == *token {
                return start - lo;
            }
            start += 1;
        }
        return -1;
    }
    let mut start = lo;
    while start + m <= n {
        let mut j = 0;
        while j < m && same(token, j, text[(start + j) as usize] as i64, unit_at(text, start + j + 1)) {
            j += 1;
        }
        if j == m {
            return start - lo;
        }
        start += 1;
    }
    -1
}

// l78
fn token_score(text: &[u16], token: &[u16]) -> i64 {
    let at = index_of_token(text, 0, token);
    if at != -1 {
        return 1000 - at;
    }
    let (mut from, mut total, mut streak) = (0i64, 0i64, 0i64);
    let mut k = 0;
    while k < token.len() as i64 {
        let index = char_index(text, token, k, from);
        if index == -1 {
            return -1;
        }
        streak = if index == from { streak + 1 } else { 0 };
        total += 1 + streak;
        from = index + 1;
        k += 1;
    }
    total
}

// UTF-16 units of s, ASCII A-Z lowered when lower (normalized l14 under KD-1 / KD-2)
fn units(s: &str, lower: bool) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    for u in s.encode_utf16() {
        if out.len() == s.len() {
            break;
        }
        if lower && u >= 65 && u <= 90 { out.push(u + 32); } else { out.push(u); }
    }
    out
}

fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// l9: lower-cased pieces between ASCII whitespace runs
pub fn search_tokens(query: &str) -> Vec<String> {
    let q = query.as_bytes();
    let n = q.len();
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < n {
        if is_space(q[k]) {
            k += 1;
            continue;
        }
        let mut s = String::new();
        let mut lo = k;
        while k < n && !is_space(q[k]) {
            if q[k] >= 65 && q[k] <= 90 {
                s.push_str(&query[lo..k]);
                s.push((q[k] + 32) as char);
                lo = k + 1;
            }
            k += 1;
        }
        s.push_str(&query[lo..k]);
        out.push(s);
    }
    out
}

// l93
pub fn match_score(tokens: &Vec<String>, text: &str) -> i64 {
    if tokens.is_empty() {
        return 0;
    }
    let target = units(text, true);
    let mut total = 0;
    let mut t = 0;
    while t < tokens.len() {
        let token = units(&tokens[t], false);
        if token.len() > target.len() {
            return -1;
        }
        let value = token_score(&target, &token);
        if value < 0 {
            return -1;
        }
        total += value;
        t += 1;
    }
    total
}

// l106
pub fn path_match_score(tokens: &Vec<String>, path: &str) -> f64 {
    if tokens.is_empty() {
        return 0.0;
    }
    let lower = units(path, true);
    let n = lower.len() as i64;
    let mut slash = n - 1;
    while slash >= 0 && lower[slash as usize] != 47 {
        slash -= 1;
    }
    let name = slash + 1;
    let mut total = 0.0;
    let mut t = 0;
    while t < tokens.len() {
        let token = units(&tokens[t], false);
        if token.len() as i64 > n {
            return -1.0;
        }
        let idx = index_of_token(&lower, name, &token);
        if idx >= 0 {
            let bonus = if idx == 0 { 100 } else { 0 };
            total += (1000 - idx * 2) as f64 - n as f64 * 0.01 + bonus as f64;
            t += 1;
            continue;
        }
        let (mut score, mut at, mut run) = (0i64, 0i64, 0i64);
        let mut k = 0;
        while k < token.len() as i64 {
            let found = char_index(&lower, &token, k, at);
            if found < 0 {
                return -1.0;
            }
            run = if found == at { run + 1 } else { 0 };
            let gap = if found - at > 10 { 10 } else { found - at };
            score += 10 + run * 5 - gap;
            at = found + 1;
            k += 1;
        }
        total += score as f64 - n as f64 * 0.01;
        t += 1;
    }
    total
}
