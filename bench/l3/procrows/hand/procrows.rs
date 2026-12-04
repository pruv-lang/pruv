// LMAP-BB hand Rust: Lair 5a1b2e62 process table parsers, src/backend/system-resources/processes.ts `MONTHS` (l23),
// `normalizeStart` (l26), `parsePs` (l38, without its `start` field: the host keeps `parseLstart`), `TICKS_AT_EPOCH`
// (l56), `parseWindowsProcesses` (l59), `parseProcStat` (l78), `childIndex` (l160), `subtreeOf` (l171). A
// `ProcessRow[]` result is one column per field (README LMAPAH-G1); rows passed in are per-field slices (LMAPAM-P1).
// White space is the ASCII set `\t \n \v \f \r` and space (README KD-1). Numbers are decimal digit runs (README KD-3 /
// KD-4 / KD-5 for the `Number()` forms the TS also takes). Same fns in the same order as root.pruv.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// MONTHS (a fn: `pub const` is not exported by Pruv, LMAPAL-G2)
pub fn months() -> Vec<String> {
    let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut out: Vec<String> = Vec::with_capacity(12);
    for name in names {
        out.push(String::from(name));
    }
    out
}

// TICKS_AT_EPOCH: .NET ticks (100 ns since 0001-01-01) at 1970-01-01
pub fn ticks_at_epoch() -> i64 {
    621355968000000000
}

// a JS `\s` byte in the ASCII set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (9..=13).contains(&b)
}

fn is_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

// text.replace(/\s+/g, ' ').trim() on text[from..to]: the words, one space between them
fn push_normalized(out: &mut String, text: &str, from: usize, to: usize) {
    let b = text.as_bytes();
    let mut k = from;
    let mut words = 0;
    while k < to {
        while k < to && is_space(b[k]) {
            k += 1;
        }
        if k >= to {
            break;
        }
        let start = k;
        while k < to && !is_space(b[k]) {
            k += 1;
        }
        if words > 0 {
            out.push(' ');
        }
        out.push_str(&text[start..k]);
        words += 1;
    }
}

pub fn normalize_start(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_normalized(&mut out, text, 0, text.len());
    out
}

// the end of the white space run at `at`
fn space_end(b: &[u8], at: usize, to: usize) -> usize {
    let mut k = at;
    while k < to && is_space(b[k]) {
        k += 1;
    }
    k
}

// the end of the digit run at `at`
fn digits_end(b: &[u8], at: usize, to: usize) -> usize {
    let mut k = at;
    while k < to && is_digit(b[k]) {
        k += 1;
    }
    k
}

// Number(digits) for 1..=18 ASCII digits (the callers bound the run)
fn digits_value(b: &[u8], from: usize, to: usize) -> i64 {
    let mut v: i64 = 0;
    for &c in &b[from..to] {
        v = v * 10 + (c - b'0') as i64;
    }
    v
}

// Number(text) for `[\d.]+` text as m / scale: scale 0 is NaN (more than one dot, no digit, or more than 15 digits,
// README KD-3); else scale is 10^f for the f digits after the dot and m / scale is the correctly rounded value
struct CpuParts {
    m: i64,
    scale: i64,
}

fn cpu_parts(b: &[u8], from: usize, to: usize) -> CpuParts {
    let mut m: i64 = 0;
    let mut digits = 0;
    let mut dots = 0;
    let mut scale: i64 = 1;
    for &c in &b[from..to] {
        if c == b'.' {
            dots += 1;
        } else {
            if digits == 15 {
                return CpuParts { m: 0, scale: 0 };
            }
            m = m * 10 + (c - b'0') as i64;
            digits += 1;
            if dots > 0 {
                scale *= 10;
            }
        }
    }
    if dots > 1 || digits == 0 {
        return CpuParts { m: 0, scale: 0 };
    }
    CpuParts { m, scale }
}

// U+2028 / U+2029 (E2 80 A8 / A9): a line terminator that `.` does not match
fn is_separator_at(b: &[u8], k: usize, to: usize) -> bool {
    k + 2 < to && b[k] == 0xE2 && b[k + 1] == 0x80 && (b[k + 2] == 0xA8 || b[k + 2] == 0xA9)
}

// start text of row r is output[text_from[r]..text_to[r]] normalized; cpu of row r is cpu_m[r] / cpu_scale[r] (0: NaN)
struct PsRows {
    pid: Vec<i64>,
    ppid: Vec<i64>,
    pgid: Vec<i64>,
    cpu_m: Vec<i64>,
    cpu_scale: Vec<i64>,
    memory: Vec<i64>,
    text_from: Vec<usize>,
    text_to: Vec<usize>,
}

// one matched line: the numbers and the capture output[w..hi]
struct PsLine {
    pid: i64,
    ppid: i64,
    pgid: i64,
    cpu_m: i64,
    cpu_scale: i64,
    rss: i64,
    w: usize,
    hi: usize,
}

// a `\d+` field of at most 15 digits at `at` (README KD-3), its end; 0 when there is none
fn ps_number_end(b: &[u8], at: usize, to: usize) -> usize {
    let e = digits_end(b, at, to);
    if e == at || e - at > 15 {
        return 0;
    }
    e
}

fn no_line() -> Option<PsLine> {
    None
}

// /^\s*(\d+)\s+(\d+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s+(.+?)\s*$/ on output[from..to]
fn ps_line(b: &[u8], from: usize, to: usize) -> Option<PsLine> {
    let mut at = space_end(b, from, to);
    let e1 = ps_number_end(b, at, to);
    if e1 == 0 {
        return no_line();
    }
    let s1 = space_end(b, e1, to);
    if s1 == e1 {
        return no_line();
    }
    let pid = digits_value(b, at, e1);
    let e2 = ps_number_end(b, s1, to);
    if e2 == 0 {
        return no_line();
    }
    let s2 = space_end(b, e2, to);
    if s2 == e2 {
        return no_line();
    }
    let ppid = digits_value(b, s1, e2);
    let e3 = ps_number_end(b, s2, to);
    if e3 == 0 {
        return no_line();
    }
    let s3 = space_end(b, e3, to);
    if s3 == e3 {
        return no_line();
    }
    let pgid = digits_value(b, s2, e3);
    at = s3;
    let mut c = at;
    while c < to && (is_digit(b[c]) || b[c] == b'.') {
        c += 1;
    }
    if c == at {
        return no_line();
    }
    let cpu_from = at;
    at = space_end(b, c, to);
    if at == c {
        return no_line();
    }
    let m = ps_number_end(b, at, to);
    if m == 0 {
        return no_line();
    }
    let rss = digits_value(b, at, m);
    let w = space_end(b, m, to);
    if w == m {
        return no_line();
    }
    // (.+?)\s*$: the rest without its trailing white space, which `.` must match all through
    let mut hi = to;
    while hi > w && is_space(b[hi - 1]) {
        hi -= 1;
    }
    if hi == w {
        // only white space after rss: \s+ gives back one byte that is not \r (the capture is white space)
        let mut j = w - 1;
        while j > m && b[j] == b'\r' {
            j -= 1;
        }
        if j == m {
            return no_line();
        }
    } else {
        for k in w..hi {
            if b[k] == b'\r' || is_separator_at(b, k, hi) {
                return no_line();
            }
        }
    }
    let cpu = cpu_parts(b, cpu_from, c);
    Some(PsLine { pid, ppid, pgid, cpu_m: cpu.m, cpu_scale: cpu.scale, rss, w, hi })
}

fn parse_ps(output: &str) -> PsRows {
    let b = output.as_bytes();
    let mut rows = PsRows {
        pid: Vec::new(),
        ppid: Vec::new(),
        pgid: Vec::new(),
        cpu_m: Vec::new(),
        cpu_scale: Vec::new(),
        memory: Vec::new(),
        text_from: Vec::new(),
        text_to: Vec::new(),
    };
    for line in output.split('\n') {
        let from = line.as_ptr() as usize - b.as_ptr() as usize;
        if let Some(l) = ps_line(b, from, from + line.len()) {
            rows.pid.push(l.pid);
            rows.ppid.push(l.ppid);
            rows.pgid.push(l.pgid);
            rows.cpu_m.push(l.cpu_m);
            rows.cpu_scale.push(l.cpu_scale);
            rows.memory.push(l.rss * 1024);
            rows.text_from.push(l.w);
            rows.text_to.push(l.hi);
        }
    }
    rows
}

pub fn ps_pid(output: &str) -> Vec<i64> {
    parse_ps(output).pid
}

pub fn ps_ppid(output: &str) -> Vec<i64> {
    parse_ps(output).ppid
}

pub fn ps_pgid(output: &str) -> Vec<i64> {
    parse_ps(output).pgid
}

pub fn ps_memory(output: &str) -> Vec<i64> {
    parse_ps(output).memory
}

pub fn ps_start_text(output: &str) -> Vec<String> {
    let rows = parse_ps(output);
    let mut out: Vec<String> = Vec::with_capacity(rows.text_from.len());
    for (&a, &e) in rows.text_from.iter().zip(&rows.text_to) {
        let mut text = String::with_capacity(e - a);
        push_normalized(&mut text, output, a, e);
        out.push(text);
    }
    out
}

struct WinRows {
    pid: Vec<i64>,
    ppid: Vec<i64>,
    cpu_has: Vec<bool>,
    cpu: Vec<i64>,
    memory: Vec<i64>,
    start_has: Vec<bool>,
    start: Vec<i64>,
}

struct WinLine {
    pid: i64,
    ppid: i64,
    memory: i64,
    cpu_has: bool,
    cpu: i64,
    start_has: bool,
    start: i64,
}

// `\d+` then `,` with at most `most` digits (README KD-3); the index after the comma, 0 when there is none
fn win_field_end(b: &[u8], at: usize, to: usize, most: usize) -> usize {
    let e = digits_end(b, at, to);
    if e == at || e - at > most || e >= to || b[e] != b',' {
        return 0;
    }
    e + 1
}

fn no_win_line() -> Option<WinLine> {
    None
}

// /^\s*(\d+),(\d+),(\d+),(\d+)(?:,(\d*))?\s*$/ on output[from..to]
fn win_line(b: &[u8], from: usize, to: usize) -> Option<WinLine> {
    let a = space_end(b, from, to);
    let p = win_field_end(b, a, to, 15);
    if p == 0 {
        return no_win_line();
    }
    let q = win_field_end(b, p, to, 15);
    if q == 0 {
        return no_win_line();
    }
    let r = win_field_end(b, q, to, 15);
    if r == 0 {
        return no_win_line();
    }
    let t = digits_end(b, r, to);
    if t == r || t - r > 18 {
        return no_win_line();
    }
    let (mut u, mut v) = (t, t);
    if t < to && b[t] == b',' {
        u = t + 1;
        v = digits_end(b, u, to);
        if v - u > 15 {
            return no_win_line();
        }
    }
    if space_end(b, v, to) != to {
        return no_win_line();
    }
    let cpu = if v > u { digits_value(b, u, v) } else { 0 };
    // ticks > TICKS_AT_EPOCH ? Math.round((ticks - TICKS_AT_EPOCH) / 10_000) : null, in exact integers (README KD-4)
    let ticks = digits_value(b, r, t);
    let epoch = ticks_at_epoch();
    let start = if ticks > epoch { (ticks - epoch + 5000) / 10000 } else { 0 };
    Some(WinLine {
        pid: digits_value(b, a, p - 1),
        ppid: digits_value(b, p, q - 1),
        memory: digits_value(b, q, r - 1),
        cpu_has: v > u,
        cpu,
        start_has: ticks > epoch,
        start,
    })
}

fn parse_windows_processes(output: &str) -> WinRows {
    let b = output.as_bytes();
    let mut rows = WinRows {
        pid: Vec::new(),
        ppid: Vec::new(),
        cpu_has: Vec::new(),
        cpu: Vec::new(),
        memory: Vec::new(),
        start_has: Vec::new(),
        start: Vec::new(),
    };
    for line in output.split('\n') {
        let from = line.as_ptr() as usize - b.as_ptr() as usize;
        if let Some(l) = win_line(b, from, from + line.len()) {
            rows.pid.push(l.pid);
            rows.ppid.push(l.ppid);
            rows.cpu_has.push(l.cpu_has);
            rows.cpu.push(l.cpu);
            rows.memory.push(l.memory);
            rows.start_has.push(l.start_has);
            rows.start.push(l.start);
        }
    }
    rows
}

pub fn win_pid(output: &str) -> Vec<i64> {
    parse_windows_processes(output).pid
}

pub fn win_ppid(output: &str) -> Vec<i64> {
    parse_windows_processes(output).ppid
}

pub fn win_cpu_has(output: &str) -> Vec<bool> {
    parse_windows_processes(output).cpu_has
}

pub fn win_cpu(output: &str) -> Vec<i64> {
    parse_windows_processes(output).cpu
}

pub fn win_memory(output: &str) -> Vec<i64> {
    parse_windows_processes(output).memory
}

pub fn win_start_has(output: &str) -> Vec<bool> {
    parse_windows_processes(output).start_has
}

pub fn win_start(output: &str) -> Vec<i64> {
    parse_windows_processes(output).start
}

struct ProcStat {
    start: i64,
    ticks: i64,
}

// Number(token) for a 1..=15 digit token (README KD-5); -1 for any other token or a missing one
fn stat_number(b: &[u8], from: usize, to: usize) -> i64 {
    if to == from || to - from > 15 {
        return -1;
    }
    if !b[from..to].iter().all(|&c| is_digit(c)) {
        return -1;
    }
    digits_value(b, from, to)
}

fn parse_proc_stat(text: &str) -> Option<ProcStat> {
    let b = text.as_bytes();
    let n = b.len();
    let close = b.iter().rposition(|&c| c == b')')? + 1;
    // text.slice(close + 2): one UTF-16 unit after ')' is skipped; a 4-byte char leaves its low half (not space)
    let mut from = close;
    if from < n {
        let lead = b[from];
        from += if lead < 128 || lead >= 240 { 1 } else if lead >= 224 { 3 } else { 2 };
        from = from.min(n);
    }
    // .trim().split(/\s+/): tokens 11, 12 and 19
    let mut tok = 0;
    let (mut a11, mut e11, mut a12, mut e12, mut a19, mut e19) = (0, 0, 0, 0, 0, 0);
    let mut k = space_end(b, from, n);
    while k < n && tok <= 19 {
        let mut e = k;
        while e < n && !is_space(b[e]) {
            e += 1;
        }
        if tok == 11 {
            (a11, e11) = (k, e);
        } else if tok == 12 {
            (a12, e12) = (k, e);
        } else if tok == 19 {
            (a19, e19) = (k, e);
        }
        tok += 1;
        k = space_end(b, e, n);
    }
    if tok <= 19 {
        return None;
    }
    let utime = stat_number(b, a11, e11);
    let stime = stat_number(b, a12, e12);
    let start = stat_number(b, a19, e19);
    if utime < 0 || stime < 0 || start < 0 {
        return None;
    }
    Some(ProcStat { start, ticks: utime + stime })
}

pub fn proc_stat_has(text: &str) -> bool {
    parse_proc_stat(text).is_some()
}

pub fn proc_stat_start(text: &str) -> i64 {
    parse_proc_stat(text).map_or(0, |s| s.start)
}

pub fn proc_stat_ticks(text: &str) -> i64 {
    parse_proc_stat(text).map_or(0, |s| s.ticks)
}

// Map<number, ProcessRow[]> in insertion order: keys[s] is the s-th ppid seen, its rows are rows[ends[s-1]..ends[s]]
struct ChildIndex {
    keys: Vec<i64>,
    ends: Vec<i64>,
    rows: Vec<i64>,
}

fn child_index(pids: &[i64], ppids: &[i64]) -> ChildIndex {
    let n = pids.len();
    let mut slot: HashMap<i64, usize> = HashMap::new();
    let mut keys: Vec<i64> = Vec::with_capacity(n);
    let mut counts: Vec<usize> = vec![0; n];
    let mut of_row: Vec<usize> = vec![usize::MAX; n];
    for r in 0..n {
        if pids[r] != ppids[r] {
            let s = *slot.entry(ppids[r]).or_insert_with(|| {
                keys.push(ppids[r]);
                keys.len() - 1
            });
            counts[s] += 1;
            of_row[r] = s;
        }
    }
    let nk = keys.len();
    let mut ends: Vec<i64> = vec![0; nk];
    let mut next: Vec<usize> = vec![0; nk];
    let mut total = 0;
    for s in 0..nk {
        next[s] = total;
        total += counts[s];
        ends[s] = total as i64;
    }
    let mut rows: Vec<i64> = vec![0; total];
    for r in 0..n {
        let t = of_row[r];
        if t != usize::MAX {
            rows[next[t]] = r as i64;
            next[t] += 1;
        }
    }
    ChildIndex { keys, ends, rows }
}

pub fn child_index_keys(pids: &[i64], ppids: &[i64]) -> Vec<i64> {
    child_index(pids, ppids).keys
}

pub fn child_index_ends(pids: &[i64], ppids: &[i64]) -> Vec<i64> {
    child_index(pids, ppids).ends
}

pub fn child_index_rows(pids: &[i64], ppids: &[i64]) -> Vec<i64> {
    child_index(pids, ppids).rows
}

// subtreeOf(rootPid, byPid, childIndex(rows)) with byPid = new Map(rows.map(row => [row.pid, row])) (detail.ts:115,
// the last row of a pid wins): the row indices of root and its descendants in visit order
pub fn subtree_of(root_pid: i64, pids: &[i64], ppids: &[i64], starts: &[i64], has_start: &[bool]) -> Vec<i64> {
    let n = pids.len();
    let mut by_pid: HashMap<i64, usize> = HashMap::with_capacity(n);
    for r in 0..n {
        by_pid.insert(pids[r], r);
    }
    let Some(&root) = by_pid.get(&root_pid) else {
        return Vec::new();
    };
    let index = child_index(pids, ppids);
    let mut slot: HashMap<i64, usize> = HashMap::with_capacity(index.keys.len());
    for (s, &key) in index.keys.iter().enumerate() {
        slot.insert(key, s);
    }
    let mut seen: HashSet<i64> = HashSet::new();
    seen.insert(root_pid);
    let mut found: Vec<i64> = Vec::with_capacity(n);
    found.push(root as i64);
    let mut at = 0;
    while at < found.len() {
        let parent = found[at] as usize;
        if let Some(&t) = slot.get(&pids[parent]) {
            let lo = if t > 0 { index.ends[t - 1] as usize } else { 0 };
            for &child in &index.rows[lo..index.ends[t] as usize] {
                let child = child as usize;
                if !seen.contains(&pids[child])
                    && !(has_start[child] && has_start[parent] && starts[child] < starts[parent])
                {
                    seen.insert(pids[child]);
                    found.push(child as i64);
                }
            }
        }
        at += 1;
    }
    found
}

// parsePs cpu
pub fn ps_cpu(output: &str) -> Vec<f64> {
    let rows = parse_ps(output);
    let mut out: Vec<f64> = Vec::with_capacity(rows.cpu_m.len());
    for (&m, &scale) in rows.cpu_m.iter().zip(&rows.cpu_scale) {
        out.push(if scale == 0 { f64::NAN } else { m as f64 / scale as f64 });
    }
    out
}
