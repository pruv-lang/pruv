// LMAP-ML hand Rust: Lair b7af0679 src/backend/browser-upload.ts (see root.pruv). root.pruv has the same fns in the
// same order.
#![allow(dead_code)]

fn is_trim(b: u8) -> bool {
    b == 46 || b == 32
}

// [\\/\u0000-\u001f\u007f]
fn is_bad(b: u8) -> bool {
    b == 92 || b == 47 || b < 32 || b == 127
}

fn units_at(b: u8) -> usize {
    if b >= 128 && b < 192 {
        return 0;
    }
    if b >= 240 {
        return 2;
    }
    1
}

fn file_text() -> &'static str {
    "file"
}

// name.replace(/[\\/\u0000-\u001f\u007f]/g, '_').replace(/^[. ]+|[. ]+$/g, '').slice(0, 200) || 'file'
// (a cut inside a surrogate pair drops the pair: the JS result would hold a lone surrogate, README KD)
pub fn copy_name(name: &str) -> String {
    let bytes: &[u8] = name.as_bytes();
    let n: usize = name.len();
    let mut lo: usize = 0;
    while lo < n && is_trim(bytes[lo]) {
        lo += 1;
    }
    let mut hi: usize = n;
    while hi > lo && is_trim(bytes[hi - 1]) {
        hi -= 1;
    }
    let mut cut: usize = lo;
    let mut units: usize = 0;
    while cut < hi && units + units_at(bytes[cut]) <= 200 {
        units += units_at(bytes[cut]);
        cut += 1;
    }
    let mut o: String = String::with_capacity(cut - lo + 8);
    let mut i: usize = lo;
    while i < cut {
        if is_bad(bytes[i]) {
            o.push_str("_");
            i += 1;
        } else {
            let mut j: usize = i + 1;
            while j < cut && !is_bad(bytes[j]) {
                j += 1;
            }
            if name.is_char_boundary(i) && name.is_char_boundary(j) {
                o.push_str(&name[i..j]);
            }
            i = j;
        }
    }
    if o.len() == 0 {
        let f: &str = file_text();
        return f.to_string();
    }
    o
}

// path.parse(name).ext starts here (len(name) when there is none): the last '.', unless it is the first byte or the
// name is '..'
pub fn ext_start(name: &str) -> i64 {
    let bytes: &[u8] = name.as_bytes();
    let n: usize = name.len();
    let mut d: usize = n;
    let mut k: usize = n;
    while k > 0 && d == n {
        if bytes[k - 1] == 46 {
            d = k - 1;
        }
        k -= 1;
    }
    if d == n || d == 0 {
        return n as i64;
    }
    if n == 2 && d == 1 && bytes[0] == 46 {
        return n as i64;
    }
    d as i64
}

// is `cand` one of the '\n'-separated names of `taken`
fn in_taken(taken: &str, cand: &str) -> bool {
    let tb: &[u8] = taken.as_bytes();
    let cb: &[u8] = cand.as_bytes();
    let tn: usize = taken.len();
    let cn: usize = cand.len();
    let mut s: usize = 0;
    while s <= tn {
        let mut e: usize = s;
        while e < tn && tb[e] != 10 {
            e += 1;
        }
        if e - s == cn {
            let mut j: usize = 0;
            while j < cn && tb[s + j] == cb[j] {
                j += 1;
            }
            if j == cn {
                return true;
            }
        }
        s = e + 1;
    }
    false
}

// the candidate of round n: the name itself for n == 1, else `${stem} (${n})${ext}`
fn candidate(name: &str, d: i64, n: i64) -> String {
    let mut o: String = String::with_capacity(name.len() + 16);
    if n == 1 {
        o.push_str(name);
        return o;
    }
    if name.is_char_boundary(d as usize) {
        o.push_str(&name[0..(d as usize)]);
        o.push_str(" (");
        o.push_str(&n.to_string());
        o.push_str(")");
        o.push_str(&name[(d as usize)..]);
    } else {
        o.push_str(name);
    }
    o
}

// the round of the first free candidate: 1 when name is free, else the first n >= 2 whose candidate is free
pub fn unique_n(name: &str, taken: &str) -> i64 {
    let d: i64 = ext_start(name);
    let mut n: i64 = 1;
    while n <= (taken.len() as i64) + 2 {
        let cand: String = candidate(name, d, n);
        if !in_taken(taken, &cand) {
            return n;
        }
        n += 1;
    }
    n
}

pub fn unique_name(name: &str, taken: &str) -> String {
    let n: i64 = unique_n(name, taken);
    let d: i64 = ext_start(name);
    candidate(name, d, n)
}

// sameAsRecord: record.sha256 is (has, text); copy is `record.mode === 'copy'`; sizes are safe integers
pub fn same_record(copy: bool, rec_size: i64, rec_has_sha: bool, rec_sha: &str, meta_size: i64, meta_sha: &str) -> bool {
    if meta_size != rec_size {
        return false;
    }
    if copy {
        return rec_has_sha && meta_sha == rec_sha;
    }
    !rec_has_sha || rec_sha.len() == 0 || meta_sha == rec_sha
}
