use std::collections::HashMap;

pub fn folder_limit() -> i64 { 200 }
pub fn chat_limit() -> i64 { 100 }

pub fn default_of(bound: &[bool], lo: i64, hi: i64) -> i64 {
    let mut i = lo;
    while i < hi {
        if !bound[i as usize] { return i - lo; }
        i += 1;
    }
    return -1;
}

fn clear_row(r: i64, start: &[i64], mode: &mut [i64], count: &mut [i64], checked: &mut [bool]) {
    let lo = start[r as usize];
    let hi = start[(r + 1) as usize];
    let mut i = lo;
    while i < hi {
        checked[i as usize] = false;
        i += 1;
    }
    mode[r as usize] = 0;
    count[r as usize] = 0;
}

pub fn set_row_picked(r: i64, on: bool, n: i64, start: &[i64], mode: &mut [i64], order: &mut [i64], count: &mut [i64], checked: &mut [bool]) -> i64 {
    if on {
        if mode[r as usize] != 0 { return n; }
        mode[r as usize] = 1;
        order[n as usize] = r;
        return n + 1;
    }
    let mut i = 0;
    while i < n && order[i as usize] != r { i += 1; }
    if i == n { return n; }
    clear_row(r, start, mode, count, checked);
    while i < n - 1 {
        let next = order[(i + 1) as usize];
        order[i as usize] = next;
        i += 1;
    }
    return n - 1;
}

pub fn prune_picked(keep: &[bool], n: i64, start: &[i64], mode: &mut [i64], order: &mut [i64], count: &mut [i64], checked: &mut [bool]) -> (i64, bool) {
    let mut write = 0;
    let mut i = 0;
    while i < n {
        let r = order[i as usize];
        if keep[r as usize] {
            order[write as usize] = r;
            write += 1;
        } else {
            clear_row(r, start, mode, count, checked);
        }
        i += 1;
    }
    return (write, write != n);
}

pub fn clear_picked(start: &[i64], mode: &mut [i64], count: &mut [i64], checked: &mut [bool]) -> i64 {
    let mut r = 0;
    while r < mode.len() as i64 {
        clear_row(r, start, mode, count, checked);
        r += 1;
    }
    return 0;
}

pub fn picked_over(n: i64, order: &[i64], mode: &[i64], count: &[i64]) -> i64 {
    if n > folder_limit() { return 1; }
    let mut i = 0;
    while i < n {
        let r = order[i as usize];
        if mode[r as usize] == 2 && count[r as usize] > chat_limit() { return 2; }
        i += 1;
    }
    return 0;
}

pub fn picked_counts(n: i64, order: &[i64], mode: &[i64], count: &[i64]) -> (i64, i64) {
    let mut total = 0;
    let mut i = 0;
    while i < n {
        let r = order[i as usize];
        if mode[r as usize] == 1 { total += 1; }
        else { total += count[r as usize]; }
        i += 1;
    }
    return (n, total);
}

pub fn picked_rows(n: i64, order: &[i64], mode: &[i64], count: &[i64], start: &[i64], list: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let r = order[i as usize];
        out.push(r);
        if mode[r as usize] == 1 { out.push(-1); }
        else {
            let k = count[r as usize];
            let lo = start[r as usize];
            out.push(k);
            let mut j = 0;
            while j < k {
                out.push(list[(lo + j) as usize]);
                j += 1;
            }
        }
        i += 1;
    }
    return out;
}

pub fn is_checked(mode: i64, bound: &[bool], checked: &[bool], lo: i64, hi: i64, index: i64) -> bool {
    if index < 0 || index >= hi - lo || bound[(lo + index) as usize] { return false; }
    if mode == 1 { return index == default_of(bound, lo, hi); }
    return mode == 2 && checked[(lo + index) as usize];
}

pub fn thread_disabled(folder_ok: bool, bound: bool) -> bool { return !folder_ok || bound; }

pub fn pick_thread(r: i64, index: i64, on: bool, n: i64, start: &[i64], loaded: &[bool], bound: &[bool], mode: &mut [i64], order: &mut [i64], count: &mut [i64], checked: &mut [bool], list: &mut [i64]) -> i64 {
    if !loaded[r as usize] { return n; }
    let lo = start[r as usize];
    let hi = start[(r + 1) as usize];
    if index < 0 || index >= hi - lo { return n; }
    let slot = lo + index;
    if bound[slot as usize] { return n; }
    let mut rows = n;
    let mut k = count[r as usize];
    if mode[r as usize] == 0 {
        order[n as usize] = r;
        rows += 1;
    } else if mode[r as usize] == 1 {
        let first = default_of(bound, lo, hi);
        if first >= 0 {
            checked[(lo + first) as usize] = true;
            list[lo as usize] = first;
            k = 1;
        }
    }
    mode[r as usize] = 2;
    if on && !checked[slot as usize] {
        list[(lo + k) as usize] = index;
        checked[slot as usize] = true;
        k += 1;
    } else if !on && checked[slot as usize] {
        let mut i = 0;
        while i < k && list[(lo + i) as usize] != index { i += 1; }
        while i < k - 1 {
            let next = list[(lo + i + 1) as usize];
            list[(lo + i) as usize] = next;
            i += 1;
        }
        checked[slot as usize] = false;
        k -= 1;
    }
    count[r as usize] = k;
    return rows;
}

pub fn dedup(sources: &[String], threads: &[String]) -> Vec<i64> {
    let mut heads: HashMap<&str, i64> = HashMap::new();
    let mut prev = Vec::new();
    let mut kept = Vec::new();
    let mut i = 0;
    while i < threads.len() as i64 {
        let thread = threads[i as usize].as_str();
        let source = sources[i as usize].as_str();
        let head = heads.get(thread).copied().unwrap_or(-1);
        let mut p = head;
        while p >= 0 {
            let at = kept[p as usize];
            let prior = sources[at as usize].as_str();
            if prior == source { break; }
            p = prev[p as usize];
        }
        if p < 0 {
            heads.insert(thread, kept.len() as i64);
            prev.push(head);
            kept.push(i);
        }
        i += 1;
    }
    return kept;
}

fn space_at(s: &str, i: usize) -> usize {
    let b = s.as_bytes();
    let n = b.len();
    let c = b[i];
    if (9 <= c && c <= 13) || c == 32 { return 1; }
    if c == 194 && n - i >= 2 && b[i + 1] == 160 { return 2; }
    if n - i >= 3 {
        let d = b[i + 1];
        let e = b[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128 <= e && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191) { return 3; }
    }
    return 0;
}

fn space_before(s: &str, end: usize) -> usize {
    if end >= 1 && space_at(s, end - 1) == 1 { return 1; }
    if end >= 2 && space_at(s, end - 2) == 2 { return 2; }
    if end >= 3 && space_at(s, end - 3) == 3 { return 3; }
    return 0;
}

fn left(s: &str) -> usize {
    let mut lo = 0;
    while lo < s.len() {
        let width = space_at(s, lo);
        if width == 0 { break; }
        lo += width;
    }
    return lo;
}

fn right(s: &str, lo: usize, end: usize) -> usize {
    let mut hi = end;
    while hi > lo {
        let width = space_before(s, hi);
        if width == 0 || width > hi-lo { break; }
        hi -= width;
    }
    return hi;
}

fn fold(c: u8) -> u8 {
    if 65 <= c && c <= 90 { return c + 32; }
    return c;
}

fn folded_at(s: &str, start: usize, word: &str) -> bool {
    let mut i = 0;
    while i < word.len() {
        if fold(s.as_bytes()[start + i]) != fold(word.as_bytes()[i]) { return false; }
        i += 1;
    }
    return true;
}

pub fn shown_len(s: &str) -> usize {
    let end = right(s, 0, s.len());
    if end >= 13 && folded_at(s, end - 13, "(recommended)") {
        return right(s, 0, end - 13);
    }
    if end >= 8 && (folded_at(s, end - 8, "(추천)") || folded_at(s, end - 8, "(권장)") || folded_at(s, end - 8, "(권고)")) {
        return right(s, 0, end - 8);
    }
    return s.len();
}

pub fn same(a: &str, b: &str) -> bool {
    let al = left(a);
    let ah = right(a, al, a.len());
    let bl = left(b);
    let bh = right(b, bl, b.len());
    return ah - al == bh - bl && folded_at(a, al, &b[bl..bh]);
}

pub fn answer_of(labels: &[String], picked: &[bool], lo: i64, hi: i64, multi: bool, other: &str, other_on: bool) -> String {
    let a = left(other);
    let b = right(other, a, other.len());
    let more = other_on && a < b;
    if !multi && more { return other[a..b].to_owned(); }
    let mut out = String::new();
    let mut count = 0;
    let mut i = lo;
    while i < hi {
        if picked[i as usize] {
            let label = labels[i as usize].as_str();
            if !multi { return label.to_owned(); }
            if out.len() + label.len() > 1099511627774 { return out; }
            if count > 0 { out.push_str(", "); }
            out.push_str(label);
            count += 1;
        }
        i += 1;
    }
    if more && out.len() + (b - a) <= 1099511627774 {
        if count > 0 { out.push_str(", "); }
        out.push_str(&other[a..b]);
    }
    return out;
}

fn answer_nonempty(labels: &[String], picked: &[bool], lo: i64, hi: i64, multi: bool, other: &str, other_on: bool) -> bool {
    if other_on && left(other) < other.len() { return true; }
    let mut seen = false;
    let mut i = lo;
    while i < hi {
        if picked[i as usize] {
            let label = labels[i as usize].as_str();
            if !label.is_empty() || (multi && seen) { return true; }
            if !multi { return false; }
            seen = true;
        }
        i += 1;
    }
    return false;
}

pub fn answers_ok(labels: &[String], qstart: &[i64], picked: &[bool], multi: &[bool], other: &[String], other_on: &[bool]) -> i64 {
    let mut q = 0;
    while q < multi.len() as i64 {
        let lo = qstart[q as usize];
        let hi = qstart[(q + 1) as usize];
        let text = other[q as usize].as_str();
        if !answer_nonempty(labels, picked, lo, hi, multi[q as usize], text, other_on[q as usize]) { return 0; }
        q += 1;
    }
    if q == 0 { return 0; }
    return 1;
}

pub fn find_option(labels: &[String], qstart: &[i64], headers: &[String], label: &str, has_header: bool, header: &str) -> (i64, i64) {
    let mut question = -1;
    let mut option = -1;
    let mut q = 0;
    while q < headers.len() as i64 {
        let title = headers[q as usize].as_str();
        if !has_header || same(title, header) {
            let lo = qstart[q as usize];
            let hi = qstart[(q + 1) as usize];
            let mut i = lo;
            while i < hi {
                let item = labels[i as usize].as_str();
                if same(item, label) {
                    if question >= 0 { return (-1, -1); }
                    question = q;
                    option = i - lo;
                    break;
                }
                i += 1;
            }
        }
        q += 1;
    }
    return (question, option);
}

pub fn choose(labels: &[String], qstart: &[i64], multi: &[bool], picked: &mut [bool], other_on: &mut [bool], mockup: &mut [bool], question: i64, option: i64, from_mockup: bool, toggle: bool) {
    if question < 0 || question >= multi.len() as i64 { return; }
    let lo = qstart[question as usize];
    let hi = qstart[(question + 1) as usize];
    if option < 0 || option >= hi - lo { return; }
    let at = lo + option;
    let label = labels[at as usize].as_str();
    let is_multi = multi[question as usize];
    let on = !is_multi || !picked[at as usize] || !toggle;
    let mut i = lo;
    while i < hi {
        let item = labels[i as usize].as_str();
        if item == label { picked[i as usize] = on; }
        else if !is_multi { picked[i as usize] = false; }
        i += 1;
    }
    if !is_multi { other_on[question as usize] = false; }
    mockup[question as usize] = from_mockup;
}
