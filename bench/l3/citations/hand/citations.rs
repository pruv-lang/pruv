// LMAP-AE hand Rust: Lair 657ef63e src/shared/evidence.ts (whole file), written before the Pruv port. Text is the JS
// string as UTF-16 code units (`&[u16]`), so every offset is the TS offset as is. The three regexes (GROUP, ONE, the
// link regex and the fence regex) are byte loops over the units; `\s` and `trim()` use the JS white space set
// (`js_space`), so there is no ASCII-only difference. Every result is a plain record or a Vec of plain records.
#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CiteRef { pub s: i64, pub c: i64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CiteMatch { pub s: i64, pub c: i64, pub start: i64, pub end: i64 }
// One `[a, b)` range of excludedRanges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub a: i64, pub b: i64 }

// JS `\s` (no `u` flag) and `String.prototype.trim`: WhiteSpace and LineTerminator, all single BMP units.
pub fn js_space(u: i64) -> bool {
    (9..=13).contains(&u) || u == 32 || u == 160 || u == 5760 || (8192..=8202).contains(&u) || u == 8232 || u == 8233
        || u == 8239 || u == 8287 || u == 12288 || u == 65279
}

// `text.slice(from, to).trim() === ''`.
fn spaces_only(text: &[u16], from: i64, to: i64) -> bool {
    let mut k = from;
    while k < to {
        if !js_space(text[k as usize] as i64) {
            return false;
        }
        k += 1;
    }
    true
}

fn digit(u: i64) -> bool { (48..=57).contains(&u) }

// End of the run of ASCII digits from `from` (`\d` without `u`).
fn digit_end(text: &[u16], from: i64) -> i64 {
    let mut k = from;
    while k < text.len() as i64 && digit(text[k as usize] as i64) {
        k += 1;
    }
    k
}

// The value of the digits text[from..to] (at most 6 of them): a digit loop into i64, as Number() of a `\d{1,6}`.
fn number(text: &[u16], from: i64, to: i64) -> i64 {
    let mut v = 0;
    let mut k = from;
    while k < to {
        v = v * 10 + (text[k as usize] as i64 - 48);
        k += 1;
    }
    v
}

fn skip_space(text: &[u16], from: i64) -> i64 {
    let mut k = from;
    while k < text.len() as i64 && js_space(text[k as usize] as i64) {
        k += 1;
    }
    k
}

// `S\d{1,6}-\d{1,6}` at `at`: the end of the second number and both values, or end -1. A run of 7+ digits never
// matches (the regex cannot backtrack to a shorter run because the next unit is a digit again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair { pub end: i64, pub s: i64, pub c: i64 }

fn pair_at(text: &[u16], at: i64) -> Pair {
    let n = text.len() as i64;
    let none = Pair { end: -1, s: 0, c: 0 };
    if at >= n || text[at as usize] != 83 {
        return none;
    }
    let d = digit_end(text, at + 1);
    if d - (at + 1) < 1 || d - (at + 1) > 6 || d >= n || text[d as usize] != 45 {
        return none;
    }
    let e = digit_end(text, d + 1);
    if e - (d + 1) < 1 || e - (d + 1) > 6 {
        return none;
    }
    Pair { end: e, s: number(text, at + 1, d), c: number(text, d + 1, e) }
}

// ---------------------------------------------------------------- parseCiteKey
pub fn parse_cite_key(key: &[u16]) -> Option<CiteRef> {
    let mut lo: i64 = 0;
    let mut hi: i64 = key.len() as i64;
    while lo < hi && js_space(key[lo as usize] as i64) {
        lo += 1;
    }
    while hi > lo && js_space(key[(hi - 1) as usize] as i64) {
        hi -= 1;
    }
    parse_trimmed(&key[lo as usize..hi as usize])
}

fn parse_trimmed(t: &[u16]) -> Option<CiteRef> {
    let p = pair_at(t, 0);
    if p.end != t.len() as i64 {
        return None;
    }
    if p.s >= 1 && p.c >= 1 { Some(CiteRef { s: p.s, c: p.c }) } else { None }
}

// ---------------------------------------------------------------- citeKey
pub fn cite_key(r: CiteRef) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(16);
    out.push('S');
    let _ = write!(out, "{}", r.s);
    out.push('-');
    let _ = write!(out, "{}", r.c);
    out
}

// ---------------------------------------------------------------- excludedRanges
// `ranges.some(([a, b]) => at >= a && at < b)` over the ranges pushed so far (TS `inFence`).
fn in_ranges(ranges: &[Span], at: i64) -> bool {
    let mut k = 0;
    while k < ranges.len() {
        if at >= ranges[k].a && at < ranges[k].b {
            return true;
        }
        k += 1;
    }
    false
}

fn find_close(text: &[u16], from: i64, run: i64) -> i64 {
    let n = text.len() as i64;
    let mut i = from;
    while i < n {
        if text[i as usize] != 96 {
            i += 1;
            continue;
        }
        let mut m = 1;
        while i + m < n && text[(i + m) as usize] == 96 {
            m += 1;
        }
        if m == run {
            return i;
        }
        i += m;
    }
    -1
}

// `!?\[[^\]\n]*\]\([^)\n]*\)` with its `[` at `q`: the match end, or -1.
fn link_end(text: &[u16], q: i64) -> i64 {
    let n = text.len() as i64;
    let mut j = q + 1;
    while j < n && text[j as usize] != 93 && text[j as usize] != 10 {
        j += 1;
    }
    if j + 1 >= n || text[j as usize] != 93 || text[(j + 1) as usize] != 40 {
        return -1;
    }
    let mut k = j + 2;
    while k < n && text[k as usize] != 41 && text[k as usize] != 10 {
        k += 1;
    }
    if k >= n || text[k as usize] != 41 {
        return -1;
    }
    k + 1
}

// The stable sort by start of three runs that are each already sorted ([0, c1) fences, [c1, c2) inline code,
// [c2, len) links): a three-way merge, ties to the earlier run as Array.prototype.sort keeps them.
fn merge_runs(ranges: &[Span], c1: i64, c2: i64) -> Vec<Span> {
    let n = ranges.len() as i64;
    let mut out = Vec::new(); // no reserve: rs/llvm has no vec_reserve yet
    let (mut x, mut y, mut z) = (0, c1, c2);
    while x < c1 || y < c2 || z < n {
        let mut pick = 0;
        let mut best = 0;
        if x < c1 {
            pick = 1;
            best = ranges[x as usize].a;
        }
        if y < c2 && (pick == 0 || ranges[y as usize].a < best) {
            pick = 2;
            best = ranges[y as usize].a;
        }
        if z < n && (pick == 0 || ranges[z as usize].a < best) {
            pick = 3;
        }
        if pick == 1 {
            out.push(ranges[x as usize]);
            x += 1;
        } else if pick == 2 {
            out.push(ranges[y as usize]);
            y += 1;
        } else {
            out.push(ranges[z as usize]);
            z += 1;
        }
    }
    out
}

pub fn excluded_ranges(text: &[u16]) -> Vec<Span> {
    let n = text.len() as i64;
    let mut ranges: Vec<Span> = Vec::new();
    // Fenced code: a line (after at most 3 spaces) opening with ``` or ~~~ up to a closing line of the same mark char,
    // at least as long, with only white space after it; or to the end.
    let mut fence = false;
    let mut mark: i64 = 0;
    let mut mark_len: i64 = 0;
    let mut fence_start: i64 = 0;
    let mut start: i64 = 0;
    while start <= n {
        let mut e = start;
        while e < n && text[e as usize] != 10 {
            e += 1;
        }
        let mut t = start;
        while t < e && t - start < 3 && text[t as usize] == 32 {
            t += 1;
        }
        let mut r = t;
        if t < e && (text[t as usize] == 96 || text[t as usize] == 126) {
            while r < e && text[r as usize] == text[t as usize] {
                r += 1;
            }
        }
        let open = r - t >= 3;
        if fence {
            if open && text[t as usize] as i64 == mark && r - t >= mark_len && spaces_only(text, r, e) {
                ranges.push(Span { a: fence_start, b: e });
                fence = false;
            }
        } else if open {
            fence = true;
            mark = text[t as usize] as i64;
            mark_len = r - t;
            fence_start = start;
        }
        start = e + 1;
    }
    if fence {
        ranges.push(Span { a: fence_start, b: n });
    }
    let c1 = ranges.len() as i64;
    // Inline code: a run of backticks up to the next run of the same length.
    let mut i: i64 = 0;
    while i < n {
        if text[i as usize] != 96 || in_ranges(&ranges, i) {
            i += 1;
            continue;
        }
        let mut run = 1;
        while i + run < n && text[(i + run) as usize] == 96 {
            run += 1;
        }
        let close = find_close(text, i + run, run);
        if close < 0 {
            i += run;
            continue;
        }
        ranges.push(Span { a: i, b: close + run });
        i = close + run;
    }
    let c2 = ranges.len() as i64;
    // Links [text](url) and images ![text](url), unless the match starts in a range pushed so far.
    let mut p: i64 = 0;
    while p < n {
        let mut q = p;
        if text[p as usize] == 33 && p + 1 < n && text[(p + 1) as usize] == 91 {
            q = p + 1;
        } else if text[p as usize] != 91 {
            p += 1;
            continue;
        }
        let end = link_end(text, q);
        if end < 0 {
            p += 1;
            continue;
        }
        if !in_ranges(&ranges, p) {
            ranges.push(Span { a: p, b: end });
        }
        p = end;
    }
    merge_runs(&ranges, c1, c2)
}

// ---------------------------------------------------------------- findCitations
// GROUP `\[\s*S(\d{1,6})-(\d{1,6})(?:\s*,\s*S\d{1,6}-\d{1,6})*\s*\]` with its `[` at `p`: the match end, or -1. Any
// failure after the `[` is a failure of the whole match (no shorter repetition can be followed by `\s*\]`).
fn group_end(text: &[u16], p: i64) -> i64 {
    let n = text.len() as i64;
    let mut j = pair_at(text, skip_space(text, p + 1)).end;
    if j < 0 {
        return -1;
    }
    j = skip_space(text, j);
    while j < n && text[j as usize] == 44 {
        j = pair_at(text, skip_space(text, j + 1)).end;
        if j < 0 {
            return -1;
        }
        j = skip_space(text, j);
    }
    if j < n && text[j as usize] == 93 { j + 1 } else { -1 }
}

fn overlaps(skip: &[Span], start: i64, end: i64) -> bool {
    let mut k = 0;
    while k < skip.len() {
        if start < skip[k].b && end > skip[k].a {
            return true;
        }
        k += 1;
    }
    false
}

fn has_open(text: &[u16]) -> bool {
    let mut k = 0;
    while k < text.len() {
        if text[k] == 91 {
            return true;
        }
        k += 1;
    }
    false
}

pub fn find_citations(text: &[u16]) -> Vec<CiteMatch> {
    let mut hits: Vec<CiteMatch> = Vec::new();
    if text.is_empty() || !has_open(text) {
        return hits;
    }
    let skip = excluded_ranges(text);
    let n = text.len() as i64;
    let mut p: i64 = 0;
    while p < n {
        if text[p as usize] != 91 {
            p += 1;
            continue;
        }
        let end = group_end(text, p);
        if end < 0 {
            p += 1;
            continue;
        }
        if !overlaps(&skip, p, end) {
            // ONE over the group text: every `S` in a matched group starts one pair.
            let mut k = p;
            while k < end {
                // Every pair of a matched group ends before its `]`, so the group text is enough.
                let q = pair_at(&text[..end as usize], k);
                if q.end < 0 {
                    k += 1;
                    continue;
                }
                if q.s >= 1 && q.c >= 1 {
                    hits.push(CiteMatch { s: q.s, c: q.c, start: p, end });
                }
                k = q.end;
            }
        }
        p = end;
    }
    hits
}

// ---------------------------------------------------------------- uniqueCitations
// `Set<string>` of citeKey: the key is injective on (s, c), so a linear scan of the list kept so far.
fn listed(list: &[CiteRef], s: i64, c: i64) -> bool {
    let mut k = 0;
    while k < list.len() {
        if list[k].s == s && list[k].c == c {
            return true;
        }
        k += 1;
    }
    false
}

pub fn unique_citations(text: &[u16]) -> Vec<CiteRef> {
    let hits = find_citations(text);
    let mut list: Vec<CiteRef> = Vec::new();
    let mut k = 0;
    while k < hits.len() {
        if !listed(&list, hits[k].s, hits[k].c) {
            list.push(CiteRef { s: hits[k].s, c: hits[k].c });
        }
        k += 1;
    }
    list
}
