// LMAP-DK hand Rust: Lair 125f84be src/backend/clip-notice.ts `stamp` (l5) and the grouping / order / frame line half
// of `clipNotice` (l20). root.pruv has the same fns in the same order. The engineText texts (headers, sheet cells,
// video / more lines, kinds) and the '\n' joins stay on the host.
use std::fmt::Write;

// stamp(ms): `${Math.floor(t / 600)}:${((t % 600) / 10).toFixed(1).padStart(4, '0')}` with
// t = Math.max(0, Math.round(ms / 100)), over integer tenths (README "Unit choice").
pub fn stamp(ms: i64) -> String {
    let mut tenths: i64 = 0;
    if ms > 0 {
        tenths = (ms + 50) / 100;
    }
    let rest = tenths % 600;
    let mut out = String::new();
    write!(out, "{}", tenths / 600).unwrap();
    out.push(':');
    write!(out, "{:02}", rest / 10).unwrap();
    out.push('.');
    out.push((48 + rest % 10) as u8 as char);
    out
}

// 2^p mod 1000.
fn pow2_mod(p: i64) -> i64 {
    let mut v: i64 = 1;
    let mut k: i64 = 0;
    while k < p {
        v = v * 2 % 1000;
        k += 1;
    }
    v
}

// Whether the binary double nearest to d / 1000 (d >= 1) lies below d / 1000: with 2^52 <= d / 1000 * 2^s < 2^53 the
// double's mantissa is d * 2^s / 1000 rounded, so it is below iff (d * 2^s) mod 1000 is in 1..499 (it is never 500:
// s >= 21) and exact iff it is 0.
fn below(d: i64) -> i64 {
    let mut e: i64 = 0;
    if d >= 1000 {
        let mut t: i64 = 1000;
        while t <= d / 2 {
            t *= 2;
            e += 1;
        }
    } else {
        let mut t: i64 = d;
        while t < 1000 {
            t *= 2;
            e -= 1;
        }
    }
    let rem = d % 1000 * pow2_mod(52 - e) % 1000;
    if rem == 0 {
        return 0;
    }
    if rem < 500 {
        return 1;
    }
    2
}

// `(ms / 1000).toFixed(1)`: tenths of |ms| rounded as toFixed rounds the double (a half goes to the larger n), a `-`
// for a negative ms.
pub fn seconds_tenths(ms: i64) -> String {
    let mut d = ms;
    if ms < 0 {
        d = -ms;
    }
    let mut n = d / 100;
    let r = d % 100;
    if r > 50 || (r == 50 && below(d) != 1) {
        n += 1;
    }
    let mut out = String::new();
    if ms < 0 {
        out.push('-');
    }
    write!(out, "{}", n / 10).unwrap();
    out.push('.');
    out.push((48 + n % 10) as u8 as char);
    out
}

// The group of attachment `i`: the index in `heads` of the head with the same clip id, or `heads.len()`.
fn find_group(clip_id: &[String], heads: &[i64], i: usize) -> usize {
    let mut g = 0;
    while g < heads.len() {
        if clip_id[heads[g] as usize] == clip_id[i] {
            return g;
        }
        g += 1;
    }
    heads.len()
}

// a sorts after b: by group, then by key (Array.prototype.sort comparator `a.k - b.k`).
fn sorts_after(group: &[i64], sort_key: &[i64], a: i64, b: i64) -> bool {
    let (x, y) = (group[a as usize], group[b as usize]);
    if x != y {
        return x > y;
    }
    sort_key[a as usize] > sort_key[b as usize]
}

// Array.prototype.sort is stable: a bottom-up merge sort of attachment indices, the left run first on ties.
fn stable_order(order: Vec<i64>, group: &[i64], sort_key: &[i64]) -> Vec<i64> {
    let n = order.len();
    let mut src = order;
    let mut width = 1;
    while width < n {
        let mut dst: Vec<i64> = Vec::new();
        dst.reserve(n);
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if mid + width < n { mid + width } else { n };
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && !sorts_after(group, sort_key, src[i], src[j])) {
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

// clipNotice's order: attachment i has clip id `clip_id[i]` ("" = none, skipped), is a scene frame when
// `is_scene[i] == 1` (else a sheet) and sorts by `sort_key[i]` (scene.ms / cells[0].number). Groups come in
// first-seen clip order; a group with any sheet lists its sheets, else its frames, each stably sorted by key. Per
// group: the kind flag (1 sheets, 0 frames) then the indices; -1 between groups.
pub fn clip_order(clip_id: &[String], is_scene: &[i64], sort_key: &[i64]) -> Vec<i64> {
    let n = clip_id.len();
    let mut heads: Vec<i64> = Vec::new();
    let mut sheets: Vec<bool> = vec![false; n];
    let mut group: Vec<i64> = vec![-1; n];
    let mut i = 0;
    while i < n {
        if !clip_id[i].is_empty() {
            let g = find_group(clip_id, &heads, i);
            if g == heads.len() {
                heads.push(i as i64);
            }
            if is_scene[i] != 1 {
                sheets[g] = true;
            }
            group[i] = g as i64;
        }
        i += 1;
    }
    let mut order: Vec<i64> = Vec::new();
    order.reserve(n);
    let mut k = 0;
    while k < n {
        let g = group[k];
        if g >= 0 && (is_scene[k] != 1) == sheets[g as usize] {
            order.push(k as i64);
        }
        k += 1;
    }
    let sorted = stable_order(order, &group, sort_key);
    let mut out: Vec<i64> = Vec::new();
    out.reserve(sorted.len() + 2 * heads.len());
    let mut last: i64 = -1;
    let mut q = 0;
    while q < sorted.len() {
        let x = sorted[q];
        let g = group[x as usize];
        if g != last {
            if last >= 0 {
                out.push(-1);
            }
            out.push(if sheets[g as usize] { 1 } else { 0 });
            last = g;
        }
        out.push(x);
        q += 1;
    }
    out
}

// `${stamp(frame.scene.ms)} ${frame.name} ${text.kinds[frame.scene.kind]}`
pub fn frame_line(ms: i64, name: &str, kind_text: &str) -> String {
    let mut out = stamp(ms);
    out.push(' ');
    out.push_str(name);
    out.push(' ');
    out.push_str(kind_text);
    out
}
