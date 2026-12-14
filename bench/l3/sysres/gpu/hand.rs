// Scanner primitives and fdinfo field selection adapted from bench/l3/gpuparse.
use std::collections::HashMap;
// ---------------------------------------------------------------- constants (fns: `pub const` is not exported)
pub const MIB: i64 = 1048576;
// Number(\d+) saturates here (2^53: every JS number up to it is an exact integer).
pub const COUNT_CAP: i64 = 9007199254740992;
// mib(): a digit value above this would make value * MIB pass 2^53 (2^33 * 2^20 = 2^53).
pub const MIB_CAP: i64 = 8589934592;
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
// /[^\\/]*$/.exec(fullName)?.[0]: the start of the text after the last `/` or `\`
fn base_start(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = hi;
    while k > lo && t[k - 1] != 47 && t[k - 1] != 92 {
        k -= 1;
    }
    k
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
fn fd_fields(content: &str) -> Fdinfo {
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
            let value = Span {
                lo: va,
                hi: trim_hi(t, va, hi),
            };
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
    let no = Fdinfo {
        has: false,
        vram: 0,
        pdev: none,
        client: none,
    };
    if !same(t, driver.lo, driver.hi, b"amdgpu") {
        return no;
    }
    let mut vram = size_of(t, has_resident, resident.lo, resident.hi);
    if !present(vram) {
        vram = size_of(t, has_memory, memory.lo, memory.hi);
    }
    match vram {
        Some(v) => Fdinfo {
            has: true,
            vram: v,
            pdev: pdev,
            client: client,
        },
        None => no,
    }
}
// `${values.get('drm-pdev') ?? ''}|${values.get('drm-client-id') ?? ''}` ('' when null)
pub struct Client {
    pub key: String,
    pub vram: i64,
}
pub fn parse_fdinfo(content: &str) -> Option<Client> {
    let f = fd_fields(content);
    if !f.has {
        return None;
    }
    let mut out = String::with_capacity(f.pdev.hi - f.pdev.lo + f.client.hi - f.client.lo + 1);
    out.push_str(&content[f.pdev.lo..f.pdev.hi]);
    out.push('|');
    out.push_str(&content[f.client.lo..f.client.hi]);
    Some(Client {
        key: out,
        vram: f.vram,
    })
}

pub struct GpuSample {
    pub name: String,
    pub vendor: String,
    pub busy: Option<i64>,
    pub used: Option<i64>,
    pub total: Option<i64>,
    pub unified: bool,
}
pub struct NvidiaApp {
    pub pid: i64,
    pub name: String,
    pub memory: Option<i64>,
}

fn field(t: &[u8], lo: usize, hi: usize) -> Span {
    let a = trim_lo(t, lo, hi);
    Span {
        lo: a,
        hi: trim_hi(t, a, hi),
    }
}
fn number(t: &[u8], lo: usize, hi: usize) -> Option<i64> {
    if all_digits(t, lo, hi) {
        Some(count(t, lo, hi))
    } else {
        None
    }
}
fn percent(v: Option<i64>) -> Option<i64> {
    v.map(clamp_percent)
}
fn add_bytes(base: Option<i64>, more: Option<i64>) -> Option<i64> {
    match (base, more) {
        (Some(a), Some(b)) => Some(a.saturating_add(b)),
        (_, Some(b)) => Some(b),
        _ => base,
    }
}
// Borrow UUIDs from the inventory. Parse the name and capacity only for a live sample.
pub fn nvidia_gpus(usage: &str, inventory: &str) -> Vec<GpuSample> {
    let mut devices = HashMap::new();
    let t = inventory.as_bytes();
    let mut lo = 0;
    while lo < t.len() {
        let hi = next_byte(t, lo, t.len(), 10);
        let first = next_byte(t, lo, hi, 44);
        let key = field(t, lo, first);
        if first < hi && key.lo < key.hi && next_byte(t, first + 1, hi, 44) < hi {
            devices.insert(&inventory[key.lo..key.hi], first + 1);
        }
        lo = hi + 1;
    }
    let mut rows = Vec::new();
    let u = usage.as_bytes();
    lo = 0;
    while lo < u.len() {
        let hi = next_byte(u, lo, u.len(), 10);
        let first = next_byte(u, lo, hi, 44);
        let key = field(u, lo, first);
        if first < hi && key.lo < key.hi {
            let second = next_byte(u, first + 1, hi, 44);
            if second < hi {
                let pct = field(u, first + 1, second);
                let busy = percent(number(u, pct.lo, pct.hi));
                let used = mib(u, second + 1, next_byte(u, second + 1, hi, 44));
                let mut name = String::new();
                let mut total = None;
                if let Some(&start) = devices.get(&usage[key.lo..key.hi]) {
                    let end = next_byte(t, start, t.len(), 10);
                    let mut cut = end;
                    while cut > start && t[cut - 1] != 44 {
                        cut -= 1;
                    }
                    if cut > start {
                        name = name_of(inventory, start, cut - 1);
                        total = mib(t, cut, end);
                    }
                } else {
                    name = String::from("NVIDIA GPU");
                }
                rows.push(GpuSample {
                    name,
                    vendor: "nvidia".into(),
                    busy,
                    used,
                    total,
                    unified: false,
                });
            }
        }
        lo = hi + 1;
    }
    rows
}
fn attribute(t: &[u8], lo: usize, hi: usize, key: &[u8], delimiter: u8) -> Option<usize> {
    let at = trim_lo(t, lo, hi);
    if has_at(t, at, hi, key) {
        let sep = trim_lo(t, at + key.len(), hi);
        if sep < hi && t[sep] == delimiter {
            return Some(trim_lo(t, sep + 1, hi));
        }
    }
    None
}
pub fn nvidia_apps(output: &str) -> Vec<NvidiaApp> {
    let t = output.as_bytes();
    let n = t.len();
    let mut rows: Vec<NvidiaApp> = Vec::new();
    let mut by_pid = HashMap::<i64, usize>::new();
    let mut lo = 0;
    while lo < n {
        let hi = next_byte(t, lo, n, 10);
        if let Some(id) = attribute(t, lo, hi, b"Process ID", 58) {
            let end = trim_hi(t, id, hi);
            if hi < n && all_digits(t, id, end) {
                let pid = count(t, id, end);
                let mut name = None;
                let mut memory = None;
                lo = hi + 1;
                while lo < n {
                    let h = next_byte(t, lo, n, 10);
                    if attribute(t, lo, h, b"Process ID", 58).is_some() {
                        break;
                    }
                    if name.is_none() {
                        if let Some(a) = attribute(t, lo, h, b"Name", 58) {
                            let b = trim_hi(t, a, h);
                            let base = base_start(t, a, b);
                            name = Some(Span {
                                lo: if base == b { a } else { base },
                                hi: b,
                            });
                        }
                    }
                    if memory.is_none() {
                        if let Some(a) = attribute(t, lo, h, b"Used GPU Memory", 58) {
                            let b = digits_end(t, a, h);
                            let unit = field(t, b, h);
                            if same(t, unit.lo, unit.hi, b"MiB") {
                                memory = mib(t, a, b);
                            }
                        }
                    }
                    lo = h + 1;
                }
                if let Some(&slot) = by_pid.get(&pid) {
                    if let Some(row) = rows.get_mut(slot) {
                        row.memory = add_bytes(row.memory, memory);
                    }
                } else {
                    by_pid.insert(pid, rows.len());
                    let title = match name {
                        Some(s) => copy_span(output, s.lo, s.hi),
                        None => String::new(),
                    };
                    rows.push(NvidiaApp {
                        pid,
                        name: title,
                        memory,
                    });
                }
                continue;
            }
        }
        lo = hi + 1;
    }
    rows
}

fn apple_id(t: &[u8], lo: usize, hi: usize) -> Span {
    let mut k = trim_lo(t, lo, hi);
    let end = next_byte(t, k, hi, 10);
    if has_at(t, k, end, b"+-o ") {
        k += 4;
        while k + 5 < end {
            if !t[k - 1].is_ascii_alphanumeric()
                && t[k - 1] != b'_'
                && t[k..k + 5].eq_ignore_ascii_case(b"id 0x")
            {
                let mut stop = k + 5;
                while stop < end && t[stop].is_ascii_hexdigit() {
                    stop += 1;
                }
                if stop > k + 5 {
                    return Span {
                        lo: k + 3,
                        hi: stop,
                    };
                }
            }
            k += 1;
        }
    }
    Span { lo, hi: lo }
}
fn stats_line(t: &[u8], lo: usize, hi: usize) -> Span {
    let mut k = lo;
    while k < hi {
        let end = next_byte(t, k, hi, 10);
        if let Some(start) = attribute(t, k, end, b"\"PerformanceStatistics\"", 61) {
            return Span { lo: start, hi: end };
        }
        k = end + 1;
    }
    Span { lo, hi: lo }
}
pub fn apple_gpus(output: &str, arm: bool) -> Vec<GpuSample> {
    let t = output.as_bytes();
    let mut rows = Vec::new();
    if !arm {
        return rows;
    }
    let mut slots = HashMap::new();
    let n = t.len();
    let mut lo = 0;
    while lo < n {
        let mut hi = next_byte(t, lo, n, 10);
        while hi < n && !block_break(t, hi, n) {
            hi = next_byte(t, hi + 1, n, 10);
        }
        let id = apple_id(t, lo, hi);
        let stats = stats_line(t, lo, hi);
        if id.lo < id.hi && stats.lo < stats.hi {
            let busy = percent(key_count(
                t,
                stats.lo,
                stats.hi,
                b"\"Device Utilization %\"",
            ));
            let used = key_count(t, stats.lo, stats.hi, b"\"In use system memory\"");
            if busy.is_some() || used.is_some() {
                let m = model(t, lo, hi);
                let name = if m.lo < m.hi {
                    copy_span(output, m.lo, m.hi)
                } else {
                    "Apple GPU".into()
                };
                let sample = GpuSample {
                    name,
                    vendor: "apple".into(),
                    busy,
                    used,
                    total: None,
                    unified: true,
                };
                let uuid = &output[id.lo..id.hi];
                if let Some(&slot) = slots.get(uuid) {
                    if let Some(row) = rows.get_mut(slot) {
                        *row = sample;
                    }
                } else {
                    slots.insert(uuid, rows.len());
                    rows.push(sample);
                }
            }
        }
        lo = hi + 1;
    }
    rows
}

pub struct Card {
    pub card: String,
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub device: Option<String>,
    pub busy: Option<String>,
    pub vram: Option<String>,
    pub gtt: Option<String>,
    pub used: Option<String>,
    pub gtt_used: Option<String>,
}
pub struct AmdRead {
    pub gpus: Vec<GpuSample>,
    pub incomplete: bool,
}
fn file_count(text: &Option<String>) -> Option<i64> {
    let t = text.as_ref()?.as_bytes();
    let digits = field(t, 0, t.len());
    number(t, digits.lo, digits.hi)
}
fn amd_vendor(text: &Option<String>) -> bool {
    if let Some(raw) = text {
        let t = raw.as_bytes();
        let a = field(t, 0, t.len());
        return same(t, a.lo, a.hi, b"0x1002") || same(t, a.lo, a.hi, b"0X1002");
    }
    false
}
fn amd_name(c: &Card) -> String {
    if let Some(p) = &c.product {
        let b = field(p.as_bytes(), 0, p.len());
        return copy_span(p, b.lo, b.hi);
    }
    let mut name = String::from("AMD GPU ");
    if let Some(id) = &c.device {
        let b = field(id.as_bytes(), 0, id.len());
        name.push_str(&id[b.lo..b.hi]);
    } else {
        name.push_str(&c.card);
    }
    name
}
fn by_card(a: &Card, b: &Card) -> std::cmp::Ordering {
    a.card.cmp(&b.card)
}
pub fn amd_gpus(mut cards: Vec<Card>) -> AmdRead {
    let mut gpus = Vec::new();
    let mut incomplete = false;
    cards.sort_by(by_card);
    for c in &cards {
        let t = c.card.as_bytes();
        if !has_at(t, 0, t.len(), b"card") || !all_digits(t, 4, t.len()) {
            continue;
        }
        if c.vendor.is_none() {
            incomplete = true;
        }
        if !amd_vendor(&c.vendor) {
            continue;
        }
        let vram = file_count(&c.vram);
        let mut gtt = None;
        if let Some(v) = vram {
            if v <= 1073741824 {
                gtt = file_count(&c.gtt);
            }
        } else {
            incomplete = true;
        }
        let total = add_bytes(vram, gtt);
        let mut used = file_count(&c.used);
        if gtt.is_some() && used.is_some() {
            used = add_bytes(used, file_count(&c.gtt_used));
        }
        gpus.push(GpuSample {
            name: amd_name(c),
            vendor: "amd".into(),
            busy: percent(file_count(&c.busy)),
            used,
            total,
            unified: false,
        });
    }
    AmdRead { gpus, incomplete }
}
fn read_head(s: &str) -> Option<Client> {
    if s.len() <= 8192 {
        return parse_fdinfo(s);
    }
    if s.is_char_boundary(8192) {
        return parse_fdinfo(&s[..8192]);
    }
    let mut text = s[..s.floor_char_boundary(8192)].to_owned();
    text.push('\u{fffd}');
    parse_fdinfo(&text)
}
pub fn amd_clients(files: &[Option<String>]) -> HashMap<String, i64> {
    let mut clients = HashMap::new();
    for file in files.iter().take(256) {
        if let Some(text) = file {
            if let Some(item) = read_head(text) {
                if !clients.contains_key(&item.key) {
                    clients.insert(item.key, item.vram);
                }
            }
        }
    }
    clients
}
