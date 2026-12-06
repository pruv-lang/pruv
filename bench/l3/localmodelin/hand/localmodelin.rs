// Lair 417befa1, src/backend/requests/local-model-scan.ts + local-model-connect.ts and the data table src/shared/local-model-ports.ts
// (pure judgements only). Hand Rust shaped as the Pruv port. Bytes are u8, positions usize (kept ranges in a Vec are i64, LMAPLA-G1).
// The host keeps the probes, URL parsing and normalisation, the toLowerCase of account names and every IO.

pub fn scan_max_urls() -> i64 { 16 }
pub fn sample_models() -> i64 { 5 }
pub fn name_host_max() -> i64 { 28 }

fn seek_byte(s: &[u8], b: u8, from: usize, to: usize) -> usize {
    let mut i = from;
    while i < to && s[i] != b { i += 1; }
    i
}

fn range_eq(s: &[u8], a: usize, b: usize, n: usize) -> bool {
    let mut i: usize = 0;
    while i < n {
        if s[a + i] != s[b + i] { return false; }
        i += 1;
    }
    true
}

/// A kept url `[ks[j], ke[j])` equals `s[lo..hi)` (scan.ts line 53 `urls.includes`).
fn seen(s: &[u8], ks: &[i64], ke: &[i64], lo: usize, hi: usize) -> bool {
    let mut j: usize = 0;
    while j < ks.len() {
        let a = ks[j] as usize;
        let e = ke[j] as usize;
        if e - a == hi - lo && range_eq(s, a, lo, hi - lo) { return true; }
        j += 1;
    }
    false
}

/// scan.ts 51-56: `lines` holds one candidate per line, `<flag><url>`, flag `1` = normalised ok, anything else = `'error' in parsed`.
/// Returns the kept urls joined by `\n`: skip errors and already kept ones, stop once `max` are kept.
pub fn dedupe_urls(lines: &str, max: i64) -> String {
    let s = lines.as_bytes();
    let n = s.len();
    assert!(max >= 1 && max <= 1_000_000 && n <= 100_000_000);
    let mut out = String::with_capacity(n);
    let mut ks: Vec<i64> = Vec::new();
    let mut ke: Vec<i64> = Vec::new();
    let mut start: usize = 0;
    while start <= n {
        let k = seek_byte(s, 10, start, n);
        if k > start && s[start] == 49 {
            let lo = start + 1;
            if !seen(s, &ks, &ke, lo, k) {
                if !ks.is_empty() { out.push_str("\n"); }
                if lines.is_char_boundary(lo) && lines.is_char_boundary(k) { out.push_str(&lines[lo..k]); }
                ks.push(lo as i64);
                ke.push(k as i64);
                if ks.len() as i64 >= max { break; }
            }
        }
        if k == n { break; }
        start = k + 1;
    }
    out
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

/// scan.ts 25 and 58: one probe item. 1 listed (`item.models` is set, even an empty list), 2 failed (reached, no list), 0 down.
pub fn failed_flags(has_models: bool, down: bool) -> i64 {
    if has_models { 1 } else if down { 0 } else { 2 }
}

/// connect.ts 117: byte offset after the first `max` code points (lead bytes counted).
fn cut_cp(s: &[u8], max: i64) -> usize {
    let mut i: usize = 0;
    let mut cps: i64 = 0;
    while i < s.len() {
        let b = s[i];
        if b < 128 || b >= 192 {
            if cps >= max { return i; }
            cps += 1;
        }
        i += 1;
    }
    s.len()
}

fn num_len(n: i64) -> usize {
    let mut d: usize = 0;
    let mut m = n;
    while m > 0 { d += 1; m /= 10; }
    d
}

/// `t[lo..hi)` is the lowercased candidate name: `Local · ` + host prefix (+ ` n` for n >= 2); only the candidate is folded.
fn name_is(t: &[u8], lo: usize, hi: usize, host: &[u8], cut: usize, n: i64) -> bool {
    let tail = if n >= 2 { 1 + num_len(n) } else { 0 };
    if hi - lo != 9 + cut + tail { return false; }
    let lit = "local · ".as_bytes();
    let mut i: usize = 0;
    while i < 9 {
        if t[lo + i] != lit[i] { return false; }
        i += 1;
    }
    i = 0;
    while i < cut {
        let b = host[i];
        let f = if b >= 65 && b <= 90 { b + 32 } else { b };
        if t[lo + 9 + i] != f { return false; }
        i += 1;
    }
    if n >= 2 {
        let mut p = hi;
        let mut m = n;
        while m > 0 {
            p -= 1;
            if t[p] != 48 + (m % 10) as u8 { return false; }
            m /= 10;
        }
        p -= 1;
        if t[p] != 32 { return false; }
    }
    true
}

fn taken_has(t: &[u8], host: &[u8], cut: usize, n: i64) -> bool {
    let mut start: usize = 0;
    while start <= t.len() {
        let k = seek_byte(t, 10, start, t.len());
        if name_is(t, start, k, host, cut, n) { return true; }
        if k == t.len() { break; }
        start = k + 1;
    }
    false
}

fn build_name(host: &str, cut: usize, n: i64) -> String {
    let mut out = String::with_capacity(cut + 40);
    out.push_str("Local · ");
    if host.is_char_boundary(cut) { out.push_str(&host[..cut]); }
    if n >= 2 {
        out.push_str(" ");
        out.push_str(&n.to_string());
    }
    out
}

/// connect.ts 114-123. `taken` holds the lowercased account names (host `toLowerCase`) joined by `\n`.
pub fn default_name(host: &str, taken: &str) -> String {
    let t = taken.as_bytes();
    assert!(host.len() <= 100_000 && t.len() <= 100_000_000);
    let h = host.as_bytes();
    let cut = cut_cp(h, 28);
    let mut lines: i64 = 1;
    let mut i: usize = 0;
    while i < t.len() {
        if t[i] == 10 { lines += 1; }
        i += 1;
    }
    let mut n: i64 = 1;
    while n <= lines + 1 {
        if !taken_has(t, h, cut, n) { return build_name(host, cut, n); }
        n += 1;
    }
    build_name(host, cut, lines + 2)
}

/// Pushes the first `max` `sep`-separated pieces of `text[lo..hi)` joined by `, ` (connect.ts 95 / 109 `slice(0, 5).join(', ')`).
fn push_models(mut out: String, text: &str, lo: usize, hi: usize, sep: u8, max: i64) -> String {
    let s = text.as_bytes();
    let mut taken: i64 = 0;
    let mut i = lo;
    while i < hi && taken < max {
        let k = seek_byte(s, sep, i, hi);
        if taken > 0 { out.push_str(", "); }
        if text.is_char_boundary(i) && text.is_char_boundary(k) { out.push_str(&text[i..k]); }
        taken += 1;
        if k == hi { break; }
        i = k + 1;
    }
    out
}

/// connect.ts 95: `listed.slice(0, SAMPLE_MODELS).join(', ')` over models joined by `\n`.
pub fn sample_text(models: &str, max: i64) -> String {
    let n = models.len();
    assert!(max >= 0 && max <= 1_000_000 && n <= 100_000_000);
    push_models(String::with_capacity(n + 16), models, 0, n, 10, max)
}

/// connect.ts 109: servers joined by `\n`, each `<host>\t<model>\t<model>...`; `host: first max models` joined by ` / `.
pub fn scan_sample(servers: &str, max: i64) -> String {
    let s = servers.as_bytes();
    let n = s.len();
    assert!(max >= 0 && max <= 1_000_000 && n <= 100_000_000);
    let mut out = String::with_capacity(n + 16);
    if n == 0 { return out; }
    let mut start: usize = 0;
    while start <= n {
        let k = seek_byte(s, 10, start, n);
        let t = seek_byte(s, 9, start, k);
        if start > 0 { out.push_str(" / "); }
        if servers.is_char_boundary(start) && servers.is_char_boundary(t) { out.push_str(&servers[start..t]); }
        out.push_str(": ");
        if t < k { out = push_models(out, servers, t + 1, k, 9, max); }
        if k == n { break; }
        start = k + 1;
    }
    out
}
