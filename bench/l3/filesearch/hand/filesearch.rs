fn max_matches() -> usize { 200 }
fn recent_files() -> usize { 100 }

fn space_width(b: &[u8], i: usize) -> usize {
    let c = b[i];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if c == 194 && i + 1 < b.len() && b[i + 1] == 160 { return 2; }
    if i + 2 >= b.len() { return 0; }
    let x = b[i + 1];
    let y = b[i + 2];
    if (c == 225 && x == 154 && y == 128)
        || (c == 226 && x == 128 && y >= 128 && (y <= 138 || y == 168 || y == 169 || y == 175))
        || (c == 226 && x == 129 && y == 159)
        || (c == 227 && x == 128 && y == 128)
        || (c == 239 && x == 187 && y == 191)
    { return 3; }
    0
}

// Consecutive offsets are the start and exclusive end of a term.
fn term_offsets(q: &[u8]) -> Vec<i64> {
    let mut terms = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < q.len() {
        let width = space_width(q, i);
        if width == 0 {
            i += 1;
        } else {
            if start < i {
                terms.push(start as i64);
                terms.push(i as i64);
            }
            i += width;
            start = i;
        }
    }
    if start < i {
        terms.push(start as i64);
        terms.push(i as i64);
    }
    terms
}

fn includes(b: &[u8], q: &[u8], start: usize, end: usize) -> bool {
    let width = end - start;
    if width > b.len() { return false; }
    let mut i = 0;
    while i <= b.len() - width {
        let mut j = 0;
        while j < width && b[i + j] == q[start + j] {
            j += 1;
        }
        if j == width { return true; }
        i += 1;
    }
    false
}

fn all_terms(text: &str, q: &[u8], terms: &Vec<i64>) -> bool {
    let b = text.as_bytes();
    let mut k = 0;
    while k + 1 < terms.len() {
        if !includes(b, q, terms[k] as usize, terms[k + 1] as usize) { return false; }
        k += 2;
    }
    true
}

fn indices(n: usize) -> Vec<i64> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        out.push(i as i64);
        i += 1;
    }
    out
}

// Mode 0 uses search order, 1 uses recent timestamps, and 2 uses search ranking.
fn left_first(mode: i64, key: &[i64], rank: &[i64], hit: &Vec<bool>, a: usize, b: usize) -> bool {
    if mode == 0 { return key[a] <= key[b]; }
    if mode == 1 && key[a] != key[b] { return key[a] > key[b]; }
    if mode == 2 {
        if hit[a] != hit[b] { return hit[a]; }
        if key[a] != key[b] { return key[a] < key[b]; }
    }
    rank[a] <= rank[b]
}

fn stable_order(mut src: Vec<i64>, mode: i64, key: &[i64], rank: &[i64], hit: &Vec<bool>) -> Vec<i64> {
    let n = src.len();
    let mut width = 1;
    while width < n {
        let mut dst = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if mid + width < n { mid + width } else { n };
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && left_first(mode, key, rank, hit, src[i] as usize, src[j] as usize)) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            lo = hi;
        }
        src = dst;
        width *= 2;
    }
    src
}

fn with_cut(mut rows: Vec<i64>, cap: usize, code: i64) -> Vec<i64> {
    let mut cut = 0;
    if rows.len() > cap {
        rows.truncate(cap);
        cut = code;
    }
    rows.push(cut);
    rows
}

fn pick_with_terms(names: &Vec<String>, paths: &Vec<String>, units: &[i64], rank: &[i64],
                   q: &[u8], terms: &Vec<i64>) -> Vec<i64> {
    let n = paths.len();
    if terms.is_empty() {
        return with_cut(indices(n), n, 0);
    }
    let mut rows = Vec::with_capacity(n);
    let mut hit = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let mut name_hit = false;
        if all_terms(&paths[i], q, terms) {
            rows.push(i as i64);
            name_hit = all_terms(&names[i], q, terms);
        }
        hit.push(name_hit);
        i += 1;
    }
    with_cut(stable_order(rows, 2, units, rank, &hit), max_matches(), 1)
}

pub fn pick_candidates(names: &Vec<String>, paths: &Vec<String>, units: &[i64], rank: &[i64], query: &str) -> Vec<i64> {
    let q = query.as_bytes();
    let terms = term_offsets(q);
    pick_with_terms(names, paths, units, rank, q, &terms)
}

pub fn finish_search(order: &[i64]) -> Vec<i64> {
    let hit = Vec::new();
    stable_order(indices(order.len()), 0, order, order, &hit)
}

pub fn finish_recent(modified: &[i64], rank: &[i64]) -> Vec<i64> {
    let hit = Vec::new();
    with_cut(stable_order(indices(modified.len()), 1, modified, rank, &hit), recent_files(), 2)
}

pub fn answer_from_index(names: &Vec<String>, paths: &Vec<String>, units: &[i64], modified: &[i64],
                         rank: &[i64], query: &str) -> Vec<i64> {
    let q = query.as_bytes();
    let terms = term_offsets(q);
    if terms.is_empty() {
        return finish_recent(modified, rank);
    }
    // The listing's order keys are the candidates' positions.
    pick_with_terms(names, paths, units, rank, q, &terms)
}
