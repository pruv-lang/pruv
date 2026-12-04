// LMAP-BA hand Rust (written first): Lair 5a1b2e62 GPU tool output parsers.
// src/backend/system-resources/gpu-nvidia.ts: MIB (l5), mib (l10), splitName (l13), parseNvidiaGpus (l19), xmlText (l32),
// parseNvidiaApps (l39); gpu-mac.ts: clampPercent (l5), parseIoreg (l8); gpu-amd.ts: UNIT (l40, a fixed table), sizeOf
// (l43), parseFdinfo (l53). The readers around them (nvidia-smi, ioreg, /sys, /proc) are IO and not ported.
// Text is UTF-8 (`&str`); every cut is at an ASCII byte, so byte offsets replace the JS slices. `trim()` / `\s` are
// ASCII here (README KD-1). `Number(\d+)` saturates at 2^53 (README KD-3). `GpuSample[]` / `NvidiaApp[]` results are
// per-field entries (README LMAPAH-G1); `null` is a `has` column next to the value column (value 0).
#![allow(dead_code)]

// ---------------------------------------------------------------- constants (fns: `pub const` is not exported)
pub const MIB: i64 = 1048576;
// Number(\d+) saturates here (2^53: every JS number up to it is an exact integer).
pub const COUNT_CAP: i64 = 9007199254740992;
// mib(): a digit value above this would make value * MIB pass 2^53 (2^33 * 2^20 = 2^53).
pub const MIB_CAP: i64 = 8589934592;

pub fn mib_size() -> i64 {
    MIB
}

pub fn count_cap() -> i64 {
    COUNT_CAP
}

// ---------------------------------------------------------------- byte helpers
// the ASCII part of the JS `trim()` / `\s` set (KD-1: JS also has the Unicode spaces)
fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

fn is_digit(c: u8) -> bool {
    c >= 48 && c <= 57
}

fn trim_lo(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_space(t[k]) {
        k += 1;
    }
    k
}

fn trim_hi(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = hi;
    while k > lo && is_space(t[k - 1]) {
        k -= 1;
    }
    k
}

// /^\d+$/ over t[lo..hi]
fn all_digits(t: &[u8], lo: usize, hi: usize) -> bool {
    if lo >= hi {
        return false;
    }
    let mut k = lo;
    while k < hi {
        if !is_digit(t[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// Number(t[lo..hi]) of a digit run, saturating at COUNT_CAP (KD-3)
fn count(t: &[u8], lo: usize, hi: usize) -> i64 {
    let mut v: i64 = 0;
    let mut k = lo;
    while k < hi {
        v = v * 10 + (t[k] - 48) as i64;
        if v > COUNT_CAP {
            v = COUNT_CAP;
        }
        k += 1;
    }
    v
}

// t[at..hi] starts with p
fn has_at(t: &[u8], at: usize, hi: usize, p: &[u8]) -> bool {
    if at + p.len() > hi {
        return false;
    }
    let mut k = 0;
    while k < p.len() {
        if t[at + k] != p[k] {
            return false;
        }
        k += 1;
    }
    true
}

// the first k in [from, hi) where t[k..hi] starts with p, or hi when there is none
fn find(t: &[u8], from: usize, hi: usize, p: &[u8]) -> usize {
    let mut k = from;
    while k < hi {
        if has_at(t, k, hi, p) {
            return k;
        }
        k += 1;
    }
    hi
}

// the first k in [from, hi) with t[k] == c, or hi
fn next_byte(t: &[u8], from: usize, hi: usize, c: u8) -> usize {
    let mut k = from;
    while k < hi && t[k] != c {
        k += 1;
    }
    k
}

// t[lo..hi] === p
fn same(t: &[u8], lo: usize, hi: usize, p: &[u8]) -> bool {
    hi - lo == p.len() && has_at(t, lo, hi, p)
}

// the end of the digit run that starts at lo
fn digits_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_digit(t[k]) {
        k += 1;
    }
    k
}

// t[lo..hi] as a String
fn copy_span(t: &str, lo: usize, hi: usize) -> String {
    t[lo..hi].to_string()
}

// `value !== null` / `!== undefined` on an optional count
fn present(o: Option<i64>) -> bool {
    o.is_some()
}

// a byte range of the input; `lo == hi` is the empty text
#[derive(Clone, Copy)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

// per-field columns of `GpuSample[]` (vendor and unified are fixed per parser and not carried)
pub struct GpuRows {
    pub names: Vec<String>,
    pub busy_has: Vec<bool>,
    pub busy: Vec<i64>,
    pub used_has: Vec<bool>,
    pub used: Vec<i64>,
    pub total_has: Vec<bool>,
    pub total: Vec<i64>,
}

fn gpu_rows() -> GpuRows {
    GpuRows { names: Vec::new(), busy_has: Vec::new(), busy: Vec::new(), used_has: Vec::new(), used: Vec::new(),
              total_has: Vec::new(), total: Vec::new() }
}

// ---------------------------------------------------------------- gpu-nvidia.ts
// mib(text): /^\d+$/.test(text.trim()) ? Number(text.trim()) * MIB : null
fn mib(t: &[u8], lo: usize, hi: usize) -> Option<i64> {
    let a = trim_lo(t, lo, hi);
    let b = trim_hi(t, a, hi);
    if !all_digits(t, a, b) {
        return None;
    }
    let mut v = count(t, a, b);
    if v > MIB_CAP {
        v = MIB_CAP;
    }
    Some(v * MIB)
}

pub fn mib_has(text: &str) -> bool {
    present(mib(text.as_bytes(), 0, text.len()))
}

pub fn mib_value(text: &str) -> i64 {
    match mib(text.as_bytes(), 0, text.len()) {
        Some(v) => v,
        None => 0,
    }
}

// splitName(line, 0, 3): the comma before the three tail cells (the name is every cell before it), or None when the
// line has fewer than 4 cells. The only call takes head 0, tail 3.
fn split_name(t: &[u8], lo: usize, hi: usize) -> Option<usize> {
    let mut seen = 0;
    let mut k = hi;
    while k > lo {
        k -= 1;
        if t[k] == 44 {
            seen += 1;
            if seen == 3 {
                return Some(k);
            }
        }
    }
    None
}

// cells.slice(0, length - 3).join(', ') of t[lo..cut], every cell trimmed
fn name_of(t: &str, lo: usize, cut: usize) -> String {
    let bytes = t.as_bytes();
    let mut out = String::new();
    let mut at = lo;
    while at <= cut {
        let end = next_byte(bytes, at, cut, 44);
        let a = trim_lo(bytes, at, end);
        let b = trim_hi(bytes, a, end);
        out.push_str(&t[a..b]);
        if end == cut {
            break;
        }
        out.push_str(", ");
        at = end + 1;
    }
    out
}

pub fn parse_nvidia_gpus(output: &str) -> GpuRows {
    let t = output.as_bytes();
    let n = t.len();
    let mut rows = gpu_rows();
    let mut lo = 0;
    while lo <= n {
        let hi = next_byte(t, lo, n, 10);
        let a = trim_lo(t, lo, hi);
        if a < hi {
            if let Some(cut) = split_name(t, lo, hi) {
                rows.names.push(name_of(output, lo, cut));
                // the three tail cells (a line has at least three commas after `cut`)
                let c2 = next_byte(t, cut + 1, hi, 44);
                let d2 = if c2 < hi { c2 + 1 } else { c2 };
                let c3 = next_byte(t, d2, hi, 44);
                let d3 = if c3 < hi { c3 + 1 } else { c3 };
                let b0 = trim_lo(t, cut + 1, c2);
                let b1 = trim_hi(t, b0, c2);
                if all_digits(t, b0, b1) {
                    let mut busy = count(t, b0, b1);
                    if busy > 100 {
                        busy = 100;
                    }
                    rows.busy_has.push(true);
                    rows.busy.push(busy);
                } else {
                    rows.busy_has.push(false);
                    rows.busy.push(0);
                }
                match mib(t, d2, c3) {
                    Some(v) => { rows.used_has.push(true); rows.used.push(v); }
                    None => { rows.used_has.push(false); rows.used.push(0); }
                }
                match mib(t, d3, hi) {
                    Some(v) => { rows.total_has.push(true); rows.total.push(v); }
                    None => { rows.total_has.push(false); rows.total.push(0); }
                }
            }
        }
        lo = hi + 1;
    }
    rows
}

pub fn nvidia_gpu_names(output: &str) -> Vec<String> {
    parse_nvidia_gpus(output).names
}

pub fn nvidia_gpu_busy_has(output: &str) -> Vec<bool> {
    parse_nvidia_gpus(output).busy_has
}

pub fn nvidia_gpu_busy(output: &str) -> Vec<i64> {
    parse_nvidia_gpus(output).busy
}

pub fn nvidia_gpu_used_has(output: &str) -> Vec<bool> {
    parse_nvidia_gpus(output).used_has
}

pub fn nvidia_gpu_used(output: &str) -> Vec<i64> {
    parse_nvidia_gpus(output).used
}

pub fn nvidia_gpu_total_has(output: &str) -> Vec<bool> {
    parse_nvidia_gpus(output).total_has
}

pub fn nvidia_gpu_total(output: &str) -> Vec<i64> {
    parse_nvidia_gpus(output).total
}

// xmlText: &lt; &gt; &quot; &apos; then &amp; last. No pass can make a match for a later pass except &amp; (last), so
// one left-to-right pass that decodes each entity once is the same text (`&amp;lt;` -> `&lt;`).
fn xml_span(t: &str, lo: usize, hi: usize) -> String {
    let b = t.as_bytes();
    let mut out = String::new();
    let mut run = lo;
    let mut k = lo;
    while k < hi {
        if b[k] == 38 {
            let mut c: u8 = 0;
            let mut w = 0;
            if has_at(b, k, hi, b"&lt;") {
                c = 60;
                w = 4;
            } else if has_at(b, k, hi, b"&gt;") {
                c = 62;
                w = 4;
            } else if has_at(b, k, hi, b"&quot;") {
                c = 34;
                w = 6;
            } else if has_at(b, k, hi, b"&apos;") {
                c = 39;
                w = 6;
            } else if has_at(b, k, hi, b"&amp;") {
                c = 38;
                w = 5;
            }
            if w > 0 {
                out.push_str(&t[run..k]);
                out.push(c as char);
                k += w;
                run = k;
                continue;
            }
        }
        k += 1;
    }
    out.push_str(&t[run..hi]);
    out
}

pub fn xml_text(text: &str) -> String {
    xml_span(text, 0, text.len())
}

// new RegExp(`<${name}>([^<]*)</${name}>`).exec(body)?.[1].trim() ?? '': the first `<name>` whose text up to the next
// `<` is followed by `</name>`, trimmed; empty when none
fn tag(t: &[u8], lo: usize, hi: usize, open: &[u8], close: &[u8]) -> Span {
    let mut at = find(t, lo, hi, open);
    while at < hi {
        let a = at + open.len();
        let e = next_byte(t, a, hi, 60);
        if has_at(t, e, hi, close) {
            let x = trim_lo(t, a, e);
            return Span { lo: x, hi: trim_hi(t, x, e) };
        }
        at = find(t, at + 1, hi, open);
    }
    Span { lo: lo, hi: lo }
}

// /^(\d+)\s*MiB$/i.exec(used) -> Number(used[1]) * MIB, or null
fn used_mib(t: &[u8], lo: usize, hi: usize) -> Option<i64> {
    let d = digits_end(t, lo, hi);
    if d == lo {
        return None;
    }
    let s = trim_lo(t, d, hi);
    if s + 3 != hi || (t[s] | 32) != 109 || (t[s + 1] | 32) != 105 || (t[s + 2] | 32) != 98 {
        return None;
    }
    let mut v = count(t, lo, d);
    if v > MIB_CAP {
        v = MIB_CAP;
    }
    Some(v * MIB)
}

// /[^\\/]*$/.exec(fullName)?.[0]: the start of the text after the last `/` or `\`
fn base_start(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = hi;
    while k > lo && t[k - 1] != 47 && t[k - 1] != 92 {
        k -= 1;
    }
    k
}

// one `NvidiaApp` but its name; `Map<number, NvidiaApp>` in insertion order is a Vec found by a linear walk
pub struct AppRec {
    pub pid: i64,
    pub memory_has: bool,
    pub memory: i64,
}

pub struct AppRows {
    pub recs: Vec<AppRec>,
    pub names: Vec<String>,
}

fn find_pid(recs: &[AppRec], pid: i64) -> Option<usize> {
    let mut k = 0;
    while k < recs.len() {
        if recs[k].pid == pid {
            return Some(k);
        }
        k += 1;
    }
    None
}

pub fn parse_nvidia_apps(output: &str) -> AppRows {
    let t = output.as_bytes();
    let n = t.len();
    let mut rows = AppRows { recs: Vec::new(), names: Vec::new() };
    // output.split('<process_info>').slice(1): every piece after an opening tag
    let mut at = find(t, 0, n, b"<process_info>");
    while at < n {
        let lo = at + 14;
        let next = find(t, lo, n, b"<process_info>");
        // block.split('</process_info>')[0]
        let hi = find(t, lo, next, b"</process_info>");
        at = next;
        let pid = tag(t, lo, hi, b"<pid>", b"</pid>");
        if !all_digits(t, pid.lo, pid.hi) {
            continue;
        }
        let used = tag(t, lo, hi, b"<used_memory>", b"</used_memory>");
        let memory = used_mib(t, used.lo, used.hi);
        let id = count(t, pid.lo, pid.hi);
        match find_pid(&rows.recs, id) {
            Some(k) => {
                if let Some(m) = memory {
                    let rec = &mut rows.recs[k];
                    if rec.memory > COUNT_CAP - m {
                        rec.memory = COUNT_CAP;
                    } else {
                        rec.memory += m;
                    }
                    rec.memory_has = true;
                }
            }
            None => {
                // the base name of xmlText(name) is xmlText of the raw text after the last `/` or `\`: no entity holds
                // either byte and every entity decodes to one char, so `|| fullName` holds when that raw text is empty
                let name = tag(t, lo, hi, b"<process_name>", b"</process_name>");
                let base = base_start(t, name.lo, name.hi);
                if base < name.hi {
                    rows.names.push(xml_span(output, base, name.hi));
                } else {
                    rows.names.push(xml_span(output, name.lo, name.hi));
                }
                match memory {
                    Some(m) => rows.recs.push(AppRec { pid: id, memory_has: true, memory: m }),
                    None => rows.recs.push(AppRec { pid: id, memory_has: false, memory: 0 }),
                }
            }
        }
    }
    rows
}

pub fn nvidia_app_pids(output: &str) -> Vec<i64> {
    let rows = parse_nvidia_apps(output);
    let mut out = Vec::with_capacity(rows.recs.len());
    let mut k = 0;
    while k < rows.recs.len() {
        out.push(rows.recs[k].pid);
        k += 1;
    }
    out
}

pub fn nvidia_app_names(output: &str) -> Vec<String> {
    parse_nvidia_apps(output).names
}

pub fn nvidia_app_memory_has(output: &str) -> Vec<bool> {
    let rows = parse_nvidia_apps(output);
    let mut out = Vec::with_capacity(rows.recs.len());
    let mut k = 0;
    while k < rows.recs.len() {
        out.push(rows.recs[k].memory_has);
        k += 1;
    }
    out
}

pub fn nvidia_app_memory(output: &str) -> Vec<i64> {
    let rows = parse_nvidia_apps(output);
    let mut out = Vec::with_capacity(rows.recs.len());
    let mut k = 0;
    while k < rows.recs.len() {
        out.push(rows.recs[k].memory);
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- gpu-mac.ts
// Math.min(100, Math.max(0, value))
pub fn clamp_percent(value: i64) -> i64 {
    if value < 0 {
        return 0;
    }
    if value > 100 {
        return 100;
    }
    value
}

// split(/\n(?=\s*\+-o )/): a `\n` at k starts a new block when spaces (new lines too) and then `+-o ` follow it
fn block_break(t: &[u8], k: usize, hi: usize) -> bool {
    let s = trim_lo(t, k + 1, hi);
    has_at(t, s, hi, b"+-o ")
}

// /"<key>"\s*=\s*(\d+)/.exec(block)?.[1]: the first `"<key>"` followed by spaces, `=`, spaces and a digit run
fn key_count(t: &[u8], lo: usize, hi: usize, key: &[u8]) -> Option<i64> {
    let mut at = find(t, lo, hi, key);
    while at < hi {
        let e = trim_lo(t, at + key.len(), hi);
        if e < hi && t[e] == 61 {
            let d = trim_lo(t, e + 1, hi);
            let f = digits_end(t, d, hi);
            if f > d {
                return Some(count(t, d, f));
            }
        }
        at = find(t, at + 1, hi, key);
    }
    None
}

// /"model"\s*=\s*"([^"]+)"/.exec(block)?.[1]: empty span when none
fn model(t: &[u8], lo: usize, hi: usize) -> Span {
    let mut at = find(t, lo, hi, b"\"model\"");
    while at < hi {
        let e = trim_lo(t, at + 7, hi);
        if e < hi && t[e] == 61 {
            let q = trim_lo(t, e + 1, hi);
            if q < hi && t[q] == 34 {
                let z = next_byte(t, q + 1, hi, 34);
                if z < hi && z > q + 1 {
                    return Span { lo: q + 1, hi: z };
                }
            }
        }
        at = find(t, at + 1, hi, b"\"model\"");
    }
    Span { lo: lo, hi: lo }
}

pub fn parse_ioreg(output: &str) -> GpuRows {
    let t = output.as_bytes();
    let n = t.len();
    let mut rows = gpu_rows();
    let mut lo = 0;
    while lo <= n {
        let mut hi = next_byte(t, lo, n, 10);
        while hi < n && !block_break(t, hi, n) {
            hi = next_byte(t, hi + 1, n, 10);
        }
        let busy = key_count(t, lo, hi, b"\"Device Utilization %\"");
        let used = key_count(t, lo, hi, b"\"In use system memory\"");
        if present(busy) || present(used) {
            let m = model(t, lo, hi);
            if m.lo < m.hi {
                rows.names.push(copy_span(output, m.lo, m.hi));
            } else {
                rows.names.push("Apple GPU".to_string());
            }
            match busy {
                Some(v) => { rows.busy_has.push(true); rows.busy.push(clamp_percent(v)); }
                None => { rows.busy_has.push(false); rows.busy.push(0); }
            }
            match used {
                Some(v) => { rows.used_has.push(true); rows.used.push(v); }
                None => { rows.used_has.push(false); rows.used.push(0); }
            }
            rows.total_has.push(false);
            rows.total.push(0);
        }
        lo = hi + 1;
    }
    rows
}

pub fn ioreg_names(output: &str) -> Vec<String> {
    parse_ioreg(output).names
}

pub fn ioreg_busy_has(output: &str) -> Vec<bool> {
    parse_ioreg(output).busy_has
}

pub fn ioreg_busy(output: &str) -> Vec<i64> {
    parse_ioreg(output).busy
}

pub fn ioreg_used_has(output: &str) -> Vec<bool> {
    parse_ioreg(output).used_has
}

pub fn ioreg_used(output: &str) -> Vec<i64> {
    parse_ioreg(output).used
}

// ---------------------------------------------------------------- gpu-amd.ts
// UNIT: { '': 1, B: 1, KiB: 1024, MiB: 1024 ** 2, GiB: 1024 ** 3 } as own keys only (KD-2); 0 for any other unit
fn unit_of(t: &[u8], lo: usize, hi: usize) -> i64 {
    let w = hi - lo;
    if w == 0 {
        return 1;
    }
    if w == 1 && t[lo] == 66 {
        return 1;
    }
    if w == 3 && t[lo + 1] == 105 && t[lo + 2] == 66 {
        if t[lo] == 75 {
            return 1024;
        }
        if t[lo] == 77 {
            return 1048576;
        }
        if t[lo] == 71 {
            return 1073741824;
        }
    }
    0
}

pub fn unit_bytes(unit: &str) -> i64 {
    unit_of(unit.as_bytes(), 0, unit.len())
}

// sizeOf(value): /^(\d+)\s*([A-Za-z]*)$/.exec(value.trim()) -> Number(digits) * UNIT[unit], null for a missing value
// or an unknown unit. The product saturates at COUNT_CAP (KD-3).
fn size_of(t: &[u8], has: bool, lo: usize, hi: usize) -> Option<i64> {
    if !has {
        return None;
    }
    let a = trim_lo(t, lo, hi);
    let b = trim_hi(t, a, hi);
    let d = digits_end(t, a, b);
    if d == a {
        return None;
    }
    let u = trim_lo(t, d, b);
    let mut k = u;
    while k < b && ((t[k] | 32) >= 97 && (t[k] | 32) <= 122) {
        k += 1;
    }
    if k < b {
        return None;
    }
    let unit = unit_of(t, u, b);
    if unit == 0 {
        return None;
    }
    let v = count(t, a, d);
    if v > COUNT_CAP / unit {
        return Some(COUNT_CAP);
    }
    Some(v * unit)
}

pub fn size_of_has(has: bool, value: &str) -> bool {
    present(size_of(value.as_bytes(), has, 0, value.len()))
}

pub fn size_of_value(has: bool, value: &str) -> i64 {
    match size_of(value.as_bytes(), has, 0, value.len()) {
        Some(v) => v,
        None => 0,
    }
}

// the fixed keys parseFdinfo reads; `Map.set` keeps the last value of a key. 0 driver, 1 resident vram, 2 memory vram,
// 3 pdev, 4 client id, -1 any other key
fn slot_of(t: &[u8], lo: usize, hi: usize) -> i64 {
    if same(t, lo, hi, b"drm-driver") {
        return 0;
    }
    if same(t, lo, hi, b"drm-resident-vram") {
        return 1;
    }
    if same(t, lo, hi, b"drm-memory-vram") {
        return 2;
    }
    if same(t, lo, hi, b"drm-pdev") {
        return 3;
    }
    if same(t, lo, hi, b"drm-client-id") {
        return 4;
    }
    -1
}

pub struct Fdinfo {
    pub has: bool,
    pub vram: i64,
    pub pdev: Span,
    pub client: Span,
}

// parseFdinfo(content): last value per fixed key; null unless drm-driver is `amdgpu` and a vram size reads
pub fn parse_fdinfo(content: &str) -> Fdinfo {
    let t = content.as_bytes();
    let n = t.len();
    let none = Span { lo: 0, hi: 0 };
    let mut driver = none;
    let mut resident = none;
    let mut memory = none;
    let mut pdev = none;
    let mut client = none;
    let mut has_resident = false;
    let mut has_memory = false;
    let mut lo = 0;
    while lo <= n {
        let hi = next_byte(t, lo, n, 10);
        let at = next_byte(t, lo, hi, 58);
        if at < hi && at > lo {
            let ka = trim_lo(t, lo, at);
            let slot = slot_of(t, ka, trim_hi(t, ka, at));
            let va = trim_lo(t, at + 1, hi);
            let value = Span { lo: va, hi: trim_hi(t, va, hi) };
            if slot == 0 {
                driver = value;
            } else if slot == 1 {
                resident = value;
                has_resident = true;
            } else if slot == 2 {
                memory = value;
                has_memory = true;
            } else if slot == 3 {
                pdev = value;
            } else if slot == 4 {
                client = value;
            }
        }
        lo = hi + 1;
    }
    let no = Fdinfo { has: false, vram: 0, pdev: none, client: none };
    if !same(t, driver.lo, driver.hi, b"amdgpu") {
        return no;
    }
    let mut vram = size_of(t, has_resident, resident.lo, resident.hi);
    if !present(vram) {
        vram = size_of(t, has_memory, memory.lo, memory.hi);
    }
    match vram {
        Some(v) => Fdinfo { has: true, vram: v, pdev: pdev, client: client },
        None => no,
    }
}

pub fn fdinfo_has(content: &str) -> bool {
    parse_fdinfo(content).has
}

// `${values.get('drm-pdev') ?? ''}|${values.get('drm-client-id') ?? ''}` ('' when null)
pub fn fdinfo_key(content: &str) -> String {
    let f = parse_fdinfo(content);
    if !f.has {
        return String::new();
    }
    let mut out = String::with_capacity(f.pdev.hi - f.pdev.lo + f.client.hi - f.client.lo + 1);
    out.push_str(&content[f.pdev.lo..f.pdev.hi]);
    out.push('|');
    out.push_str(&content[f.client.lo..f.client.hi]);
    out
}

pub fn fdinfo_vram(content: &str) -> i64 {
    parse_fdinfo(content).vram
}
