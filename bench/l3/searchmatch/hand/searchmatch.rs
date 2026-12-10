// LMAP-X hand Rust (Rust shape by LMAP-ADE): the search match rules of Lair dc75b4738 (src/logic/search-match.ts),
// same behaviour as the TS. Scoring works on UTF-16 code units (`charCodeAt`, `indexOf`, `length`): text and tokens
// become `Vec<u16>` once per call, positions are usize unit indices, a unit past the end (`charCodeAt` NaN) is `None`,
// and the TS -1 results are `None`. searchTokens only splits on and lower-cases ASCII bytes, so it walks the UTF-8
// bytes and the pieces are the same strings.
// Known differences (README.md): NFC is a precondition (KD-1), lower-casing is ASCII (KD-2), `\s` is ASCII (KD-3).
#![allow(dead_code)]

const SYLLABLE_FIRST: u16 = 0xAC00;
const SYLLABLE_LAST: u16 = 0xD7A3;

// CHOSEONG.indexOf(c): the 19 initial jamo (l4)
fn cho_index(c: u16) -> Option<usize> {
    let t: [u16; 19] = [0x3131, 0x3132, 0x3134, 0x3137, 0x3138, 0x3139, 0x3141, 0x3142, 0x3143, 0x3145, 0x3146, 0x3147,
        0x3148, 0x3149, 0x314A, 0x314B, 0x314C, 0x314D, 0x314E];
    let mut i = 0;
    while i < 19 {
        if t[i] == c {
            return Some(i);
        }
        i += 1;
    }
    None
}

// JONGSEONG[j] (l19): ' ' then the 27 final jamo
fn jong_at(j: usize) -> u16 {
    let t: [u16; 28] = [0x20, 0x3131, 0x3132, 0x3133, 0x3134, 0x3135, 0x3136, 0x3137, 0x3139, 0x313A, 0x313B, 0x313C,
        0x313D, 0x313E, 0x313F, 0x3140, 0x3141, 0x3142, 0x3144, 0x3145, 0x3146, 0x3147, 0x3148, 0x314A, 0x314B, 0x314C,
        0x314D, 0x314E];
    t[j]
}

// JONGSEONG.indexOf(c)
fn jong_index(c: u16) -> Option<usize> {
    let mut j = 0;
    while j < 28 {
        if jong_at(j) == c {
            return Some(j);
        }
        j += 1;
    }
    None
}

// COMPOUND (l20): the row of compound final c (its two pieces are front / back)
fn compound_row(c: u16) -> Option<usize> {
    let key: [u16; 11] = [0x3133, 0x3135, 0x3136, 0x313A, 0x313B, 0x313C, 0x313D, 0x313E, 0x313F, 0x3140, 0x3144];
    let mut r = 0;
    while r < 11 {
        if key[r] == c {
            return Some(r);
        }
        r += 1;
    }
    None
}

fn compound_front(r: usize) -> u16 {
    let t: [u16; 11] = [0x3131, 0x3134, 0x3134, 0x3139, 0x3139, 0x3139, 0x3139, 0x3139, 0x3139, 0x3139, 0x3142];
    t[r]
}

fn compound_back(r: usize) -> u16 {
    let t: [u16; 11] = [0x3145, 0x3148, 0x314E, 0x3131, 0x3141, 0x3142, 0x3145, 0x314C, 0x314D, 0x314E, 0x3145];
    t[r]
}

fn is_syllable(code: u16) -> bool {
    code >= SYLLABLE_FIRST && code <= SYLLABLE_LAST
}

// None for a non-syllable and for the unit past the end
fn cho_of(code: Option<u16>) -> Option<usize> {
    match code {
        Some(c) => {
            if is_syllable(c) {
                return Some(((c - SYLLABLE_FIRST) / 588) as usize);
            }
            None
        }
        None => None,
    }
}

// called only on syllables (same / same_last check first)
fn jong_of(code: u16) -> usize {
    ((code - SYLLABLE_FIRST) % 28) as usize
}

fn same_head(a: u16, b: u16) -> bool {
    (a - SYLLABLE_FIRST) / 28 == (b - SYLLABLE_FIRST) / 28
}

// l32: the possibly composing last syllable mine against text syllable code (next unit next)
fn same_last(mine: u16, code: u16, next: Option<u16>) -> bool {
    if !is_syllable(code) || !same_head(mine, code) {
        return false;
    }
    let j = jong_of(mine);
    if j == 0 {
        return true;
    }
    let have = jong_of(code);
    match compound_row(jong_at(have)) {
        Some(pair) => {
            if jong_index(compound_front(pair)) == Some(j) {
                return true;
            }
        }
        None => {}
    }
    let mut rest: Option<usize> = Some(0);
    let mut moved: u16 = jong_at(j);
    match compound_row(jong_at(j)) {
        Some(split) => {
            rest = jong_index(compound_front(split));
            moved = compound_back(split);
        }
        None => {}
    }
    rest == Some(have) && cho_of(next) == cho_index(moved)
}

// l46
fn same(token: &[u16], k: usize, code: u16, next: Option<u16>) -> bool {
    let mine = token[k];
    if mine == code {
        return true;
    }
    match cho_index(mine) {
        Some(cho) => {
            return cho_of(Some(code)) == Some(cho);
        }
        None => {}
    }
    k + 1 == token.len() && is_syllable(mine) && same_last(mine, code, next)
}

// l55
fn plain(token: &[u16], k: usize) -> bool {
    cho_index(token[k]) == None && !(k + 1 == token.len() && is_syllable(token[k]))
}

// text[at], None past the end (`charCodeAt` NaN)
fn unit_at(text: &[u16], at: usize) -> Option<u16> {
    if at < text.len() {
        return Some(text[at]);
    }
    None
}

// l58
fn char_index(text: &[u16], token: &[u16], k: usize, from: usize) -> Option<usize> {
    let n = text.len();
    if plain(token, k) {
        let c = token[k];
        let mut at = from;
        while at < n {
            if text[at] == c {
                return Some(at);
            }
            at += 1;
        }
        return None;
    }
    let mut at = from;
    while at < n {
        if same(token, k, text[at], unit_at(text, at + 1)) {
            return Some(at);
        }
        at += 1;
    }
    None
}

// l65 on text[lo..] (pathMatchScore's file name is the tail of the path): the first start relative to lo
fn index_of_token(text: &[u16], lo: usize, token: &[u16]) -> Option<usize> {
    let n = text.len();
    let m = token.len();
    let mut simple = true;
    let mut k = 0;
    while k < m && simple {
        simple = plain(token, k);
        k += 1;
    }
    if simple {
        let mut start = lo;
        while start + m <= n {
            if text[start..start + m] == *token {
                return Some(start - lo);
            }
            start += 1;
        }
        return None;
    }
    let mut start = lo;
    while start + m <= n {
        let mut j = 0;
        while j < m && same(token, j, text[start + j], unit_at(text, start + j + 1)) {
            j += 1;
        }
        if j == m {
            return Some(start - lo);
        }
        start += 1;
    }
    None
}

// l78: 1000 - at on a substring hit (negative past 1000, which matchScore then reads as a miss), else the scattered score
fn token_score(text: &[u16], token: &[u16]) -> Option<i64> {
    match index_of_token(text, 0, token) {
        Some(at) => {
            return Some(1000 - at as i64);
        }
        None => {}
    }
    let mut from: usize = 0;
    let mut total: i64 = 0;
    let mut streak: i64 = 0;
    let mut k = 0;
    while k < token.len() {
        match char_index(text, token, k, from) {
            Some(index) => {
                if index == from {
                    streak += 1;
                } else {
                    streak = 0;
                }
                total += 1 + streak;
                from = index + 1;
            }
            None => return None,
        }
        k += 1;
    }
    Some(total)
}

// UTF-16 units of s, ASCII A-Z lowered when lower (normalized l14 under KD-1 / KD-2)
fn units(s: &str, lower: bool) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    for u in s.encode_utf16() {
        if out.len() == s.len() {
            break;
        }
        if lower && u >= 65 && u <= 90 {
            out.push(u + 32);
        } else {
            out.push(u);
        }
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
            let c = q[k];
            if c >= 65 && c <= 90 {
                s.push_str(&query[lo..k]);
                s.push((c + 32) as char);
                lo = k + 1;
            }
            k += 1;
        }
        s.push_str(&query[lo..k]);
        out.push(s);
    }
    out
}

// l93: Some(0) for no tokens, None when a token misses, else the token scores summed
pub fn match_score(tokens: &Vec<String>, text: &str) -> Option<i64> {
    if tokens.is_empty() {
        return Some(0);
    }
    let target = units(text, true);
    let mut total: i64 = 0;
    let mut t = 0;
    while t < tokens.len() {
        let token = units(&tokens[t], false);
        if token.len() > target.len() {
            return None;
        }
        match token_score(&target, &token) {
            Some(value) => {
                if value < 0 {
                    return None;
                }
                total += value;
            }
            None => return None,
        }
        t += 1;
    }
    Some(total)
}

// l106: f64 like the TS number, same operation order
pub fn path_match_score(tokens: &Vec<String>, path: &str) -> Option<f64> {
    if tokens.is_empty() {
        return Some(0.0);
    }
    let lower = units(path, true);
    let n = lower.len();
    // the file name starts after the last '/', at 0 when there is none
    let mut name = n;
    while name > 0 && lower[name - 1] != 47 {
        name -= 1;
    }
    let mut total: f64 = 0.0;
    let mut t = 0;
    while t < tokens.len() {
        let token = units(&tokens[t], false);
        if token.len() > n {
            return None;
        }
        match index_of_token(&lower, name, &token) {
            Some(idx) => {
                let mut bonus: i64 = 0;
                if idx == 0 {
                    bonus = 100;
                }
                total += (1000 - idx as i64 * 2) as f64 - n as f64 * 0.01 + bonus as f64;
                t += 1;
                continue;
            }
            None => {}
        }
        let mut score: i64 = 0;
        let mut at: usize = 0;
        let mut run: i64 = 0;
        let mut k = 0;
        while k < token.len() {
            match char_index(&lower, &token, k, at) {
                Some(found) => {
                    if found == at {
                        run += 1;
                    } else {
                        run = 0;
                    }
                    let mut gap = found - at;
                    if gap > 10 {
                        gap = 10;
                    }
                    score += 10 + run * 5 - gap as i64;
                    at = found + 1;
                }
                None => return None,
            }
            k += 1;
        }
        total += score as f64 - n as f64 * 0.01;
        t += 1;
    }
    Some(total)
}
