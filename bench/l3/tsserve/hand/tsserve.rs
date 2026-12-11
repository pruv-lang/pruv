// LMAP-FG hand Rust (written first, then put in the shape of ../root.pruv fn for fn): the decision half of Lair
// fc7754176 src/remote/tailscale-serve.ts (Tailscale serve on / off). Phase codes: 0 missing, 1 error, 2 needs-login,
// 3 needs-machine-auth, 4 stopped, 5 conflict, 6 on, 7 ready, 8 needs-approval, 9 denied. ASCII trim (KD-1), `reason`
// drops a lone high surrogate at the cut (KD-2), strict `Number` (KD-3), byte rule for `new URL` (KD-4): README.md.
#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

fn at(s: &str, k: i64) -> i64 {
    s.as_bytes()[k as usize] as i64
}

fn len(s: &str) -> i64 {
    s.len() as i64
}

// ---------------------------------------------------------------- serveargs copies (bench/l3/serveargs/hand, unchanged)
pub fn is_valid_serve_port(value: i64) -> bool {
    value >= 1 && value <= 65535
}

pub fn default_tailscale_serve_port() -> i64 {
    443
}

fn https_flag(serve_port: i64) -> String {
    let mut s = String::with_capacity(32);
    s.push_str("--https=");
    s.push_str(&serve_port.to_string());
    s
}

fn local_target(port: i64) -> String {
    let mut s = String::with_capacity(40);
    s.push_str("http://127.0.0.1:");
    s.push_str(&port.to_string());
    s
}

pub fn tailscale_serve_args(port: i64, serve_port: i64) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("serve"));
    v.push(String::from("--bg"));
    v.push(https_flag(serve_port));
    v.push(local_target(port));
    v
}

pub fn tailscale_serve_off_args(serve_port: i64) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("serve"));
    v.push(https_flag(serve_port));
    v.push(String::from("--set-path=/"));
    v.push(String::from("off"));
    v
}

fn push_word(mut s: String, w: &str) -> String {
    if len(&s) + 4 + len(w) > 1099511627776 {
        return s;
    }
    s.push(' ');
    s.push_str(w);
    s
}

fn command_of(args: Vec<String>) -> String {
    let words: Vec<String> = args;
    let mut s = String::with_capacity(96);
    s.push_str("tailscale");
    let mut i: i64 = 0;
    while i < words.len() as i64 {
        s = push_word(s, &words[i as usize]);
        i += 1;
    }
    s
}

pub fn tailscale_serve_command(port: i64, serve_port: i64) -> String {
    command_of(tailscale_serve_args(port, serve_port))
}

pub fn tailscale_serve_off_command(serve_port: i64) -> String {
    command_of(tailscale_serve_off_args(serve_port))
}

// ---------------------------------------------------------------- SUGGEST_PORTS (l21)
pub fn suggest_count() -> i64 {
    3
}

pub fn suggest_port(i: i64) -> i64 {
    if i == 0 {
        8443
    } else if i == 1 {
        4443
    } else if i == 2 {
        10000
    } else {
        0
    }
}

// ---------------------------------------------------------------- bytes
fn is_space(b: i64) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn lower(c: i64) -> i64 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

fn lit_at(s: &str, k: i64) -> i64 {
    at(s, k)
}

fn trim_lo(t: &str) -> i64 {
    let mut k: i64 = 0;
    while k < len(t) && is_space(at(t, k)) {
        k += 1;
    }
    k
}

fn trim_hi(t: &str, lo: i64) -> i64 {
    let mut k: i64 = len(t);
    while k > lo && is_space(at(t, k - 1)) {
        k -= 1;
    }
    k
}

// t[lo..hi] ends with `${sign}${digits of |v|}` read through norm_at: the start of that text, or -1
fn int_tail(t: &str, lo: i64, hi: i64, v: i64, at_: i64) -> i64 {
    let mut a: i64 = v;
    if a < 0 {
        a = -a;
    }
    let mut k: i64 = hi;
    let mut first = true;
    while k > lo && (first || a > 0) {
        if norm_at(t, k - 1, at_) != 48 + a % 10 {
            return -1;
        }
        a /= 10;
        first = false;
        k -= 1;
    }
    if first || a > 0 {
        return -1;
    }
    if v < 0 {
        if k <= lo || norm_at(t, k - 1, at_) != 45 {
            return -1;
        }
        k -= 1;
    }
    k
}

fn norm_at(t: &str, i: i64, at_: i64) -> i64 {
    if at_ >= 0 && at_ <= i && i < at_ + 11 {
        return lit_at("//127.0.0.1", i - at_);
    }
    lower(at(t, i))
}

// ---------------------------------------------------------------- isApprovalUrl (l26)
fn url_end(c: i64) -> bool {
    c == 47 || c == 63 || c == 35 || c == 92
}

pub fn is_approval_url(value: &str) -> bool {
    let mut lo: i64 = 0;
    let mut hi: i64 = len(value);
    while lo < hi && at(value, lo) <= 32 {
        lo += 1;
    }
    while hi > lo && at(value, hi - 1) <= 32 {
        hi -= 1;
    }
    let pre = "https://login.tailscale.com";
    if hi - lo < len(pre) {
        return false;
    }
    let mut j: i64 = 0;
    while j < len(pre) {
        if lower(at(value, lo + j)) != at(pre, j) {
            return false;
        }
        j += 1;
    }
    let mut k: i64 = lo + len(pre);
    if k == hi || url_end(at(value, k)) {
        return true;
    }
    if at(value, k) != 58 {
        return false;
    }
    k += 1;
    let mut v: i64 = 0;
    while k < hi && at(value, k) >= 48 && at(value, k) <= 57 {
        if v <= 65535 {
            v = v * 10 + at(value, k) - 48;
        }
        k += 1;
    }
    v <= 65535 && (k == hi || url_end(at(value, k)))
}

// ---------------------------------------------------------------- target (l87), addressOf (l89)
pub fn target(port: i64) -> String {
    local_target(port)
}

fn dns_hi(raw: &str, lo: i64) -> i64 {
    let mut hi: i64 = trim_hi(raw, lo);
    while hi > lo && at(raw, hi - 1) == 46 {
        hi -= 1;
    }
    hi
}

pub fn has_dns(raw: &str) -> bool {
    let lo = trim_lo(raw);
    dns_hi(raw, lo) > lo
}

pub fn address_of(raw: &str, serve_port: i64) -> String {
    let lo = trim_lo(raw);
    let hi = dns_hi(raw, lo);
    let mut s = String::with_capacity((hi - lo + 32) as usize);
    s.push_str("https://");
    s.push_str(&raw[lo as usize..hi as usize]);
    if serve_port != default_tailscale_serve_port() {
        s.push(':');
        s.push_str(&serve_port.to_string());
    }
    s
}

pub fn serve_key(raw: &str, serve_port: i64) -> String {
    let lo = trim_lo(raw);
    let hi = dns_hi(raw, lo);
    let mut s = String::with_capacity((hi - lo + 24) as usize);
    s.push_str(&raw[lo as usize..hi as usize]);
    s.push(':');
    s.push_str(&serve_port.to_string());
    s
}

// ---------------------------------------------------------------- sameTarget (l103)
fn find_localhost(t: &str, lo: i64, hi: i64) -> i64 {
    let w = "//localhost";
    let mut i: i64 = lo;
    while i + 11 <= hi {
        let mut j: i64 = 0;
        while j < 11 && lower(at(t, i + j)) == at(w, j) {
            j += 1;
        }
        if j == 11 {
            return i;
        }
        i += 1;
    }
    -1
}

pub fn same_target(value: &str, port: i64) -> bool {
    let lo = trim_lo(value);
    let mut hi = trim_hi(value, lo);
    while hi > lo && at(value, hi - 1) == 47 {
        hi -= 1;
    }
    let at_ = find_localhost(value, lo, hi);
    let k = int_tail(value, lo, hi, port, at_);
    let pre = "http://127.0.0.1:";
    if k < 0 || k - lo != len(pre) {
        return false;
    }
    let mut i: i64 = 0;
    while i < len(pre) {
        if norm_at(value, lo + i, at_) != at(pre, i) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- reason (l115)
fn unit_size(c: i64) -> i64 {
    if c >= 240 {
        2
    } else if c >= 128 && c < 192 {
        0
    } else {
        1
    }
}

fn reason_end(t: &str, lo: i64, hi: i64) -> i64 {
    let mut units: i64 = 0;
    let mut k: i64 = lo;
    while k < hi {
        let size = unit_size(at(t, k));
        if size != 0 {
            if units + size > 200 {
                return k;
            }
            units += size;
        }
        k += 1;
    }
    hi
}

pub fn reason(text: &str) -> String {
    let lo = trim_lo(text);
    let hi = trim_hi(text, lo);
    String::from(&text[lo as usize..reason_end(text, lo, hi) as usize])
}

pub fn fail_reason(err: &str, out: &str, timed_out: bool, has_code: bool, code: i64) -> String {
    let r = if len(err) > 0 { reason(err) } else { reason(out) };
    if len(&r) > 0 {
        return r;
    }
    if timed_out {
        return String::from("timeout");
    }
    let mut s = String::with_capacity(32);
    s.push_str("exit ");
    if has_code {
        s.push_str(&code.to_string());
    } else {
        s.push_str("null");
    }
    s
}

// ---------------------------------------------------------------- /Access denied|serve config denied/i (l291, l323)
fn has_ci(t: &str, w: &str) -> bool {
    let m = len(w);
    let mut i: i64 = 0;
    while i + m <= len(t) {
        let mut j: i64 = 0;
        while j < m && lower(at(t, i + j)) == at(w, j) {
            j += 1;
        }
        if j == m {
            return true;
        }
        i += 1;
    }
    false
}

pub fn is_denied(err: &str, out: &str) -> bool {
    has_ci(err, "access denied") || has_ci(err, "serve config denied") || has_ci(out, "access denied")
        || has_ci(out, "serve config denied")
}

pub fn serve_text_empty(out: &str) -> bool {
    let lo = trim_lo(out);
    let hi = trim_hi(out, lo);
    hi == lo || (hi - lo == 4 && &out[lo as usize..hi as usize] == "null")
}

// ---------------------------------------------------------------- usesPort (l163)
fn ends_with_port(key: &str, serve_port: i64) -> bool {
    let k = int_tail(key, 0, len(key), serve_port, -1);
    k > 0 && at(key, k - 1) == 58
}

pub fn uses_port(tcp_hit: bool, web_keys: &Vec<String>, serve_port: i64) -> bool {
    if tcp_hit {
        return true;
    }
    let mut i: i64 = 0;
    while i < web_keys.len() as i64 {
        if ends_with_port(&web_keys[i as usize], serve_port) {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- usedPorts (l169), firstFreePort (l183)
fn port_number(t: &str, lo: i64, hi: i64) -> i64 {
    let mut a = lo;
    while a < hi && is_space(at(t, a)) {
        a += 1;
    }
    let mut b = hi;
    while b > a && is_space(at(t, b - 1)) {
        b -= 1;
    }
    if a == b {
        return 0;
    }
    if at(t, a) == 43 {
        a += 1;
    }
    if a == b {
        return -1;
    }
    let mut v: i64 = 0;
    while a < b {
        let c = at(t, a);
        if c < 48 || c > 57 {
            return -1;
        }
        if v <= 65535 {
            v = v * 10 + c - 48;
        }
        a += 1;
    }
    if v > 65535 {
        return -1;
    }
    v
}

fn key_port(key: &str, web: bool) -> i64 {
    if web {
        return port_number(key, after_colon(key), len(key));
    }
    port_number(key, 0, len(key))
}

fn after_colon(key: &str) -> i64 {
    let mut k = len(key);
    while k > 0 {
        if at(key, k - 1) == 58 {
            return k;
        }
        k -= 1;
    }
    0
}

pub fn used_ports(tcp_keys: &Vec<String>, web_keys: &Vec<String>, funnel_keys: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < tcp_keys.len() as i64 {
        let v = key_port(&tcp_keys[i as usize], false);
        if v >= 0 {
            out.push(v);
        }
        i += 1;
    }
    let mut j: i64 = 0;
    while j < web_keys.len() as i64 {
        let v = key_port(&web_keys[j as usize], true);
        if v >= 0 {
            out.push(v);
        }
        j += 1;
    }
    let mut f: i64 = 0;
    while f < funnel_keys.len() as i64 {
        let v = key_port(&funnel_keys[f as usize], true);
        if v >= 0 {
            out.push(v);
        }
        f += 1;
    }
    out
}

fn has_port(used: &[i64], p: i64) -> bool {
    let mut i: i64 = 0;
    while i < used.len() as i64 {
        if used[i as usize] == p {
            return true;
        }
        i += 1;
    }
    false
}

pub fn free_port(used: &[i64], current: i64) -> i64 {
    let mut i: i64 = 0;
    while i < suggest_count() {
        let p = suggest_port(i);
        if p != current && !has_port(used, p) {
            return p;
        }
        i += 1;
    }
    0
}

// ---------------------------------------------------------------- inspect (l191-258)
pub fn owned_here(has_mark: bool, mark_node: &str, node: &str) -> bool {
    has_mark && len(node) > 0 && mark_node == node
}

pub fn pick_serve_port(has_view: bool, view: i64, owned: bool, mark_port: i64, has_settings: bool, settings: i64) -> i64 {
    if has_view {
        view
    } else if owned {
        mark_port
    } else if has_settings {
        settings
    } else {
        default_tailscale_serve_port()
    }
}

pub fn inspect_phase(file_ok: bool, status_ok: bool, backend: i64, dns_ok: bool, serve_ok: bool, config_ok: bool,
                     fg_uses: bool, funnel_on: bool, tcp_present: bool, tcp_https: bool, tcp_fwd: bool, tcp_fwd_text: bool,
                     handler: bool, proxy_set: bool, proxy_same: bool, path_set: bool, text_set: bool,
                     owned: bool, mark_port: i64, serve_port: i64, mark_same: bool) -> i64 {
    if !file_ok {
        return 0;
    }
    if !status_ok {
        return 1 + 16;
    }
    if backend == 0 {
        return 2;
    }
    if backend == 1 {
        return 3;
    }
    if backend == 2 {
        return 4;
    }
    if backend != 3 {
        return 1 + 32;
    }
    if !dns_ok {
        return 1 + 48;
    }
    if !serve_ok {
        return 1 + 64;
    }
    if !config_ok {
        return 1 + 80;
    }
    if fg_uses {
        return 5 + 16;
    }
    if funnel_on {
        return 5 + 32;
    }
    if tcp_present && (!tcp_https || tcp_fwd) {
        if tcp_fwd_text {
            return 5 + 48;
        }
        return 5 + 64;
    }
    if handler {
        if proxy_set && proxy_same {
            if owned && mark_port == serve_port && mark_same {
                return 6 + 256;
            }
            return 6;
        }
        if proxy_set {
            return 5 + 80;
        } else if path_set {
            return 5 + 96;
        } else if text_set {
            return 5 + 112;
        }
        return 5 + 128;
    }
    if owned && mark_port == serve_port {
        return 7 + 256;
    }
    7
}

pub fn phase_of(code: i64) -> i64 {
    code % 16
}

pub fn sub_of(code: i64) -> i64 {
    code / 16 % 16
}

pub fn flag_of(code: i64) -> bool {
    code / 256 % 2 == 1
}

pub fn has_address(code: i64) -> bool {
    let p = phase_of(code);
    p == 5 || p == 6 || p == 7 || (p == 1 && sub_of(code) >= 4)
}

// ---------------------------------------------------------------- serveOn (l281), serveOff (l308)
pub fn serve_on_gate(before: i64, file_ok: bool) -> i64 {
    if before != 7 {
        return before;
    }
    if !file_ok {
        return 0;
    }
    -1
}

pub fn serve_on_check(has_approval: bool, denied: bool) -> i64 {
    if has_approval {
        return 8;
    }
    if denied {
        return 9;
    }
    -1
}

pub fn serve_on_after(after: i64, has_node: bool) -> i64 {
    if after == 6 {
        if has_node {
            return 6 + 256;
        }
        return 6;
    }
    1
}

pub fn serve_off_gate(before: i64, owned: bool, force: bool, file_ok: bool) -> i64 {
    if before != 6 {
        return before;
    }
    if !owned && !force {
        return 6 + 256;
    }
    if !file_ok {
        return 0;
    }
    -1
}

pub fn serve_off_after(after: i64, denied: bool, mark_match: bool) -> i64 {
    if after == 7 {
        if mark_match {
            return 7 + 256;
        }
        return 7;
    }
    if denied {
        return 9;
    }
    1
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CanvasPhase { On, Ready, Conflict, Other }
pub enum CanvasClose { Run, Skip, Fail }
pub enum OffStep { Canvas(i64), Work(i64), Done }

pub struct OffPlan {
    pub first: OffStep,
    pub second: OffStep,
    pub mark_matches: bool,
}

pub fn canvas_mark_port(raw: Option<i64>) -> Option<i64> {
    if let Some(port) = raw {
        if is_valid_serve_port(port) { return Some(port); }
    }
    return None;
}

pub fn canvas_backfill(phase: CanvasPhase, owned: bool, has_node: bool) -> bool {
    return phase == CanvasPhase::On && owned && has_node;
}

pub fn canvas_open_port(work_port: i64, file_ok: bool, mark_port: Option<i64>,
    mark_node: &str, node: &str) -> Option<i64> {
    if work_port == 8448 || !file_ok { return None; }
    if mark_port == Some(work_port) && mark_node == node { return Some(8448); }
    return None;
}

pub fn canvas_vacant(phase: CanvasPhase, tcp: bool, handler_keys: &Vec<String>) -> bool {
    return phase == CanvasPhase::Ready && !tcp && handler_keys.len() == 0;
}

pub fn canvas_open_after(phase: CanvasPhase, port: i64) -> Option<i64> {
    if phase == CanvasPhase::On { return Some(port); }
    return None;
}

pub fn off_plan(work_port: i64, mark_port: Option<i64>, canvas_port: Option<i64>) -> OffPlan {
    let mark_matches = mark_port == Some(work_port);
    if mark_matches {
        if let Some(port) = canvas_port {
            return OffPlan { first: OffStep::Canvas(port), second: OffStep::Work(work_port), mark_matches };
        }
    }
    return OffPlan { first: OffStep::Work(work_port), second: OffStep::Done, mark_matches };
}

pub fn canvas_close_before(phase: CanvasPhase, node: &str, mark_node: &str) -> CanvasClose {
    if phase != CanvasPhase::On {
        if phase == CanvasPhase::Ready || phase == CanvasPhase::Conflict { return CanvasClose::Skip; }
        return CanvasClose::Fail;
    }
    if node != mark_node { return CanvasClose::Skip; }
    return CanvasClose::Run;
}

pub fn canvas_close_after(phase: CanvasPhase) -> bool {
    return phase == CanvasPhase::Ready;
}
