// LMAP-RR: Lair c324aeda src/renderer/accounts-local.ts, the pure parts. Hand Rust shaped as the Pruv port (root.pruv).
// Bytes are u8, positions usize, never widened to i64. trim / toLowerCase are ASCII (KD rows). The host keeps URL parsing,
// i18n text, HTML, the scan IPC and the forms / rowScans maps. `product_of` and its private fns are copied unchanged from
// bench/l3/localmodelin (LMAP-MX).

const TEXT_LIMIT: usize = 1_073_741_824;

pub fn scan_max_urls() -> i64 { 16 }

fn seek_byte(s: &[u8], b: u8, from: usize, to: usize) -> usize {
    let mut i = from;
    while i < to && s[i] != b { i += 1; }
    i
}

fn eq_fold(s: &[u8], lit: &str) -> bool {
    let l = lit.as_bytes();
    if s.len() != l.len() { return false; }
    let mut i: usize = 0;
    while i < s.len() {
        let b = s[i];
        let f = if b >= 65 && b <= 90 { b + 32 } else { b };
        if f != l[i] { return false; }
        i += 1;
    }
    true
}

/// `port` is the decimal text of a table port: 1 to 5 digits, no leading zero. Returns the port or -1.
fn port_number(p: &[u8]) -> i64 {
    if p.is_empty() || p.len() > 5 { return -1; }
    if p.len() > 1 && p[0] == 48 { return -1; }
    let mut v: i64 = 0;
    let mut i: usize = 0;
    while i < p.len() {
        let c = p[i];
        if c < 48 || c > 57 { return -1; }
        v = v * 10 + (c - 48) as i64;
        i += 1;
    }
    v
}

/// scan.ts 41: loopback host (lowercased), path `/`, and the port in LOCAL_PORT_PRODUCTS.
/// 0 no product (also 8080, whose product is undefined), 1 ollama 11434, 2 lmstudio 1234, 3 llamacpp 9931, 4 vllm 8000, 5 jan 1337,
/// 6 sglang 30000, 7 koboldcpp 5001, 8 tgwebui 5000, 9 lemonade 13305.
pub fn product_of(host: &str, path: &str, port: &str) -> i64 {
    let h = host.as_bytes();
    let loopback = eq_fold(h, "localhost") || eq_fold(h, "127.0.0.1") || eq_fold(h, "[::1]") || eq_fold(h, "::1");
    if !loopback { return 0; }
    let p = path.as_bytes();
    if !(p.len() == 1 && p[0] == 47) { return 0; }
    let v = port_number(port.as_bytes());
    if v == 11434 { 1 } else if v == 1234 { 2 } else if v == 9931 { 3 } else if v == 8000 { 4 } else if v == 1337 { 5 }
    else if v == 30000 { 6 } else if v == 5001 { 7 } else if v == 5000 { 8 } else if v == 13305 { 9 } else { 0 }
}


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalProduct { Ollama, LmStudio, LlamaCpp, Vllm, Jan, Sglang, KoboldCpp, TgWebui, Lemonade }

/// productOf 34: the host passes `url.hostname` and `url.port`; the copied i64 code becomes the enum here.
pub fn product_kind(host: &str, port: &str) -> Option<LocalProduct> {
    match product_of(host, "/", port) {
        1 => Some(LocalProduct::Ollama),
        2 => Some(LocalProduct::LmStudio),
        3 => Some(LocalProduct::LlamaCpp),
        4 => Some(LocalProduct::Vllm),
        5 => Some(LocalProduct::Jan),
        6 => Some(LocalProduct::Sglang),
        7 => Some(LocalProduct::KoboldCpp),
        8 => Some(LocalProduct::TgWebui),
        9 => Some(LocalProduct::Lemonade),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProductKey { Unknown, Ollama, LmStudio, LlamaCpp, Vllm, Jan, Sglang, KoboldCpp, TgWebui, Lemonade }
pub struct Server { pub product: ProductKey }
pub struct NameSuffix { pub numbered: bool, pub n: u32 }

/// serverNames 40: a count pass and a numbering pass per server (O(n^2), n is small).
pub fn name_suffixes(servers: &Vec<Server>) -> Vec<NameSuffix> {
    assert!(servers.len() <= 4096);
    let mut out: Vec<NameSuffix> = Vec::new();
    let mut i: usize = 0;
    while i < servers.len() {
        let me = servers[i].product;
        let mut total: u32 = 0;
        let mut before: u32 = 0;
        let mut j: usize = 0;
        while j < servers.len() {
            if servers[j].product == me {
                total += 1;
                if j < i { before += 1; }
            }
            j += 1;
        }
        out.push(NameSuffix { numbered: total >= 2, n: if total >= 2 { before + 1 } else { 0 } });
        i += 1;
    }
    out
}

fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }

fn trim_from(s: &[u8], lo: usize, hi: usize) -> usize {
    let mut i = lo;
    while i < hi && is_space(s[i]) { i += 1; }
    i
}

fn trim_to(s: &[u8], lo: usize, hi: usize) -> usize {
    let mut i = hi;
    while i > lo && is_space(s[i - 1]) { i -= 1; }
    i
}

fn listed(names: &Vec<String>, name: &[u8]) -> bool {
    let mut i: usize = 0;
    while i < names.len() {
        if names[i].as_bytes() == name { return true; }
        i += 1;
    }
    false
}

fn parse_list(text: &str) -> Vec<String> {
    assert!(text.len() < TEXT_LIMIT);
    let s = text.as_bytes();
    let n = s.len();
    let mut out: Vec<String> = Vec::new();
    let mut start: usize = 0;
    while start <= n {
        let k = seek_byte(s, 10, start, n);
        let lo = trim_from(s, start, k);
        let hi = trim_to(s, lo, k);
        if hi > lo && text.is_char_boundary(lo) && text.is_char_boundary(hi) && !listed(&out, &s[lo..hi]) {
            out.push(text[lo..hi].to_string());
        }
        start = k + 1;
    }
    out
}

/// parseNames 51: split on \r?\n (the \r is trimmed), trim, drop empty, dedup in order.
pub fn parse_names(text: &str) -> Vec<String> { parse_list(text) }

// room guard: a result that would reach TEXT_LIMIT is cut (never reached below 1 GiB; mirrors root.pruv)
fn push_name(mut out: String, name: &str) -> String {
    if name.len() < TEXT_LIMIT && out.len() + name.len() < TEXT_LIMIT { out.push_str(name); }
    out
}

/// toggleModelText 58.
pub fn toggle_model_text(text: &str, name: &str, on: bool) -> String {
    assert!(text.len() < TEXT_LIMIT && name.len() < TEXT_LIMIT);
    let names = parse_list(text);
    let mut out = String::with_capacity(text.len() + name.len() + 1);
    let mut kept: usize = 0;
    let mut i: usize = 0;
    while i < names.len() {
        if names[i].as_bytes() != name.as_bytes() {
            if kept > 0 { out = push_name(out, "\n"); }
            out = push_name(out, &names[i]);
            kept += 1;
        }
        i += 1;
    }
    if on {
        if kept > 0 { out = push_name(out, "\n"); }
        out = push_name(out, name);
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChoiceError { PickServer, LoadFirst, PickModel }
pub struct FormFacts { pub ready: bool, pub has_server: bool, pub manual: bool, pub typed_same: bool }

fn any_picked(models: &Vec<String>, picked: &Vec<String>) -> bool {
    let mut i: usize = 0;
    while i < models.len() {
        if listed(picked, models[i].as_bytes()) { return true; }
        i += 1;
    }
    false
}

/// localChoice 163: None = valid (the host then reads `picked_models`).
pub fn local_choice(f: FormFacts, models: &Vec<String>, picked: &Vec<String>) -> Option<ChoiceError> {
    if !f.ready { return Some(ChoiceError::PickServer); }
    if !f.has_server {
        if f.manual { return Some(ChoiceError::LoadFirst); }
        return Some(ChoiceError::PickServer);
    }
    if f.manual && !f.typed_same { return Some(ChoiceError::LoadFirst); }
    if !any_picked(models, picked) { return Some(ChoiceError::PickModel); }
    None
}

pub fn picked_models(models: &Vec<String>, picked: &Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while i < models.len() {
        if listed(picked, models[i].as_bytes()) { out.push(models[i].clone()); }
        i += 1;
    }
    out
}

fn num_len(n: u32) -> usize {
    let mut d: usize = 0;
    let mut m = n;
    while m > 0 { d += 1; m /= 10; }
    d
}

/// `t` is a taken name (lowercased by the host); the candidate is `base` (n = 1) or `base n`, base lowercased ASCII-only.
fn cand_is(t: &[u8], base: &[u8], n: u32) -> bool {
    let tail = if n >= 2 { 1 + num_len(n) } else { 0 };
    if t.len() != base.len() + tail { return false; }
    let mut i: usize = 0;
    while i < base.len() {
        let b = base[i];
        let f = if b >= 65 && b <= 90 { b + 32 } else { b };
        if t[i] != f { return false; }
        i += 1;
    }
    if n >= 2 {
        let dl = tail - 1;
        let mut c: usize = 0;
        let mut m = n;
        while c < dl {
            if t[t.len() - 1 - c] != 48 + (m % 10) as u8 { return false; }
            m /= 10;
            c += 1;
        }
        if t[t.len() - 1 - dl] != 32 { return false; }
    }
    true
}

fn taken_has(taken: &Vec<String>, base: &[u8], n: u32) -> bool {
    let mut i: usize = 0;
    while i < taken.len() {
        if cand_is(taken[i].as_bytes(), base, n) { return true; }
        i += 1;
    }
    false
}

/// localDefaultName 175: first n >= 1 whose name is free; bounded by taken.len() + 1 (pigeonhole), TS loops without end.
pub fn default_name_index(base: &str, taken: &Vec<String>) -> u32 {
    assert!(taken.len() <= 100_000);
    let b = base.as_bytes();
    let mut n: u32 = 1;
    while (n as usize) <= taken.len() {
        if !taken_has(taken, b, n) { return n; }
        n += 1;
    }
    (taken.len() + 1) as u32
}

pub struct AccountUrl { pub local: bool, pub base_url: String }

/// localAccountUrls 232.
pub fn account_urls(rows: &Vec<AccountUrl>) -> Vec<String> {
    assert!(rows.len() <= 100_000);
    let mut out: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while i < rows.len() {
        let r = &rows[i];
        if r.local && !r.base_url.is_empty() && !listed(&out, r.base_url.as_bytes()) { out.push(r.base_url.clone()); }
        i += 1;
    }
    out
}

/// startRows 238: `urls.filter(url => !asked.has(url)).slice(0, max)`.
pub fn scan_batch(urls: &Vec<String>, asked: &Vec<String>, max: u32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while i < urls.len() && out.len() < max as usize {
        if !listed(asked, urls[i].as_bytes()) { out.push(urls[i].clone()); }
        i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowStatus { Checking, On, Off, Unknown }
pub struct RowFacts { pub has_state: bool, pub pending: bool, pub asked: bool, pub failed: bool, pub err: bool, pub on: bool }

/// rowStatus 285.
pub fn row_status(f: RowFacts) -> RowStatus {
    if !f.has_state || f.pending || !f.asked { return RowStatus::Checking; }
    if f.failed || f.err { return RowStatus::Unknown; }
    if f.on { return RowStatus::On; }
    RowStatus::Off
}
