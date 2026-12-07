#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PairState { On, Off, Other }
#[derive(Clone, Copy)]
pub struct PairFacts {
    pub state: PairState,
    pub blocked: bool,
    pub control_locked: bool,
    pub pairing: bool,
    pub ended: bool,
}

pub fn auto_pair_needed(f: PairFacts, usable: i64) -> bool {
    if f.state != PairState::On || f.blocked || f.control_locked || usable < 1 {
        return false;
    }
    !f.pairing || f.ended
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SshState { On, Off, Missing, Unknown }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Firewall { Passed, Blocked, Unknown }
#[derive(Clone, Copy)]
pub struct SshStatus {
    pub state: SshState,
    pub listening: bool,
    pub firewall: Option<Firewall>,
}

pub fn ssh_on(status: Option<SshStatus>) -> bool {
    match status {
        Some(s) => s.state == SshState::On || (s.state == SshState::Unknown && s.listening),
        None => false,
    }
}

pub fn ssh_firewall_passed(status: Option<SshStatus>) -> bool {
    match status {
        Some(s) => s.firewall != Some(Firewall::Blocked),
        None => true,
    }
}

pub fn ssh_ready(status: Option<SshStatus>) -> bool {
    ssh_on(status) && ssh_firewall_passed(status)
}

#[derive(Clone, Copy)]
pub enum NetKind { Private, Domain, Public }
#[derive(Clone, Copy)]
pub struct NetRow { pub kind: NetKind }

fn net_kind(profile: &str) -> NetKind {
    if profile == "private" { return NetKind::Private; }
    if profile == "domain" { return NetKind::Domain; }
    NetKind::Public
}

pub fn blocked_networks(profiles: &[String]) -> Vec<NetRow> {
    let mut rows = Vec::new();
    if profiles.is_empty() {
        rows.push(NetRow { kind: NetKind::Public });
        return rows;
    }
    let mut i = 0;
    while i < profiles.len() {
        rows.push(NetRow { kind: net_kind(&profiles[i]) });
        i += 1;
    }
    rows
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Path { Tailscale, Ssh, Cloudflare }

pub fn ssh_route_saved(enabled: bool, via: Path) -> bool {
    enabled && via == Path::Ssh
}

pub fn link_ready(pairing: bool, ended: bool) -> bool {
    pairing && !ended
}

#[derive(Clone, Copy)]
pub enum TsPhase { Missing, Stopped, NeedsLogin, Conflict, NeedsMachineAuth, NeedsApproval, Denied, Ready, On, Error }
#[derive(Clone, Copy)]
pub enum TsReason { Missing, Stopped, NeedsLogin, Conflict, NeedsMachineAuth, NeedsApproval, Denied, NotOpened, Error }

pub fn tailscale_reason(phase: Option<TsPhase>) -> TsReason {
    match phase {
        Some(TsPhase::Missing) => TsReason::Missing,
        Some(TsPhase::Stopped) => TsReason::Stopped,
        Some(TsPhase::NeedsLogin) => TsReason::NeedsLogin,
        Some(TsPhase::Conflict) => TsReason::Conflict,
        Some(TsPhase::NeedsMachineAuth) => TsReason::NeedsMachineAuth,
        Some(TsPhase::NeedsApproval) => TsReason::NeedsApproval,
        Some(TsPhase::Denied) => TsReason::Denied,
        Some(TsPhase::Ready) => TsReason::NotOpened,
        _ => TsReason::Error,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding { Raw, Strict, Form }

fn hex_digit(b: u8) -> Option<u8> {
    if b >= 48 && b <= 57 { return Some(b - 48); }
    if b >= 65 && b <= 70 { return Some(b - 65 + 10); }
    if b >= 97 && b <= 102 { return Some(b - 97 + 10); }
    None
}

struct Octet { byte: u8, end: usize }

fn octet(text: &str, at: usize, hi: usize, encoding: Encoding) -> Option<Octet> {
    let b = text.as_bytes();
    let byte = b[at];
    if encoding != Encoding::Raw && byte == 37 {
        if hi - at >= 3 {
            if let Some(high) = hex_digit(b[at + 1]) {
                if let Some(low) = hex_digit(b[at + 2]) {
                    return Some(Octet { byte: high * 16 + low, end: at + 3 });
                }
            }
        }
        if encoding == Encoding::Strict { return None; }
    }
    if encoding == Encoding::Form && byte == 43 {
        return Some(Octet { byte: 32, end: at + 1 });
    }
    Some(Octet { byte, end: at + 1 })
}

struct Scalar { value: u32, end: usize }

fn bad_scalar(encoding: Encoding, end: usize) -> Option<Scalar> {
    if encoding == Encoding::Strict { return None; }
    Some(Scalar { value: 65533, end })
}

// Form decoding replaces the longest prefix of a potentially valid scalar.
fn scalar(text: &str, at: usize, hi: usize, encoding: Encoding) -> Option<Scalar> {
    let first = octet(text, at, hi, encoding)?;
    let b = first.byte;
    let mut end = first.end;
    if b < 128 { return Some(Scalar { value: u32::from(b), end }); }
    let mut value;
    let remaining;
    if b >= 194 && b <= 223 {
        value = u32::from(b - 192);
        remaining = 1;
    } else if b >= 224 && b <= 239 {
        value = u32::from(b - 224);
        remaining = 2;
    } else if b >= 240 && b <= 244 {
        value = u32::from(b - 240);
        remaining = 3;
    } else {
        return bad_scalar(encoding, end);
    }
    let mut i = 0;
    while i < remaining {
        if end == hi { return bad_scalar(encoding, end); }
        let next = octet(text, end, hi, encoding)?;
        let c = next.byte;
        if c < 128 || c > 191 || (i == 0 &&
            ((b == 224 && c < 160) || (b == 237 && c > 159) ||
             (b == 240 && c < 144) || (b == 244 && c > 143))) {
            return bad_scalar(encoding, end);
        }
        value = value * 64 + u32::from(c - 128);
        end = next.end;
        i += 1;
    }
    Some(Scalar { value, end })
}

fn decoded_equals(text: &str, lo: usize, hi: usize, encoding: Encoding, known: &str) -> bool {
    let mut i = lo;
    let mut j = 0;
    while i < hi && j < known.len() {
        let Some(left) = scalar(text, i, hi, encoding) else { return false; };
        let Some(right) = scalar(known, j, known.len(), Encoding::Raw) else { return false; };
        if left.value != right.value { return false; }
        i = left.end;
        j = right.end;
    }
    i == hi && j == known.len()
}

// Returns the delimiter position, or the end of the scanned span.
fn scan_to(text: &str, lo: usize, hi: usize, byte: u8) -> usize {
    let mut i = lo;
    while i < hi && text.as_bytes()[i] != byte {
        i += 1;
    }
    i
}

fn is_address(text: &str, lo: usize, hi: usize) -> bool {
    hi - lo >= 2 && text.as_bytes()[lo] == 117 && text.as_bytes()[lo + 1] == 61
}

// SSH_LINK_KEYS from Lair src/remote/ssh-route.ts:36–37.
fn is_ssh_key(text: &str, lo: usize, hi: usize) -> bool {
    let end = scan_to(text, lo, hi, 61);
    let key = &text[lo..end];
    key == "s" || key == "k" || key == "sp" || key == "tp"
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tunnel { Tailscale, Cloudflare, Neither }
#[derive(Clone, Copy)]
pub struct TunnelRow { pub kind: Tunnel }

fn on_route(kind: Tunnel, route: Path) -> bool {
    (kind == Tunnel::Tailscale && route == Path::Tailscale) ||
        (kind == Tunnel::Cloudflare && route == Path::Cloudflare)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bucket { SameRoute, OtherRoute, Parameters }

#[derive(Clone, Copy)]
struct Span { lo: usize, hi: usize }

fn lead_of(link: &str, query: usize, known: &str) -> Option<Span> {
    let mut lo = query;
    while lo <= link.len() {
        let hi = scan_to(link, lo, link.len(), 38);
        if is_address(link, lo, hi) && decoded_equals(link, lo + 2, hi, Encoding::Strict, known) {
            return Some(Span { lo, hi });
        }
        lo = hi + 1;
    }
    None
}

fn repeats_lead(link: &str, lo: usize, hi: usize, lead: Option<Span>) -> bool {
    match lead {
        Some(span) => link[lo..hi] == link[span.lo..span.hi],
        None => false,
    }
}

fn append_bucket(
    mut out: String, link: &str, query: usize, route: Path, lead: Option<Span>,
    tunnels: &[TunnelRow], bucket: Bucket,
) -> String {
    let mut lo = query;
    let mut address = 0;
    let mut separate = out.len() > query;
    while lo <= link.len() {
        let hi = scan_to(link, lo, link.len(), 38);
        let mut keep = false;
        if is_address(link, lo, hi) {
            if bucket != Bucket::Parameters && !repeats_lead(link, lo, hi, lead) {
                let same = address < tunnels.len() && on_route(tunnels[address].kind, route);
                keep = same == (bucket == Bucket::SameRoute);
            }
            address += 1;
        } else if bucket == Bucket::Parameters && !is_ssh_key(link, lo, hi) {
            keep = true;
        }
        if keep {
            if separate { out.push('&'); }
            out.push_str(&link[lo..hi]);
            separate = true;
        }
        lo = hi + 1;
    }
    out
}

pub fn wizard_link(link: &str, route: Path, known: &Option<String>, tunnels: &[TunnelRow]) -> String {
    let at = scan_to(link, 0, link.len(), 63);
    if route == Path::Ssh || at == link.len() { return link.to_owned(); }
    let query = at + 1;
    let mut out = String::with_capacity(link.len());
    out.push_str(&link[..query]);
    let lead = match known {
        Some(known) => lead_of(link, query, known),
        None => None,
    };
    if let Some(span) = lead { out.push_str(&link[span.lo..span.hi]); }
    out = append_bucket(out, link, query, route, lead, tunnels, Bucket::SameRoute);
    out = append_bucket(out, link, query, route, lead, tunnels, Bucket::OtherRoute);
    append_bucket(out, link, query, route, lead, tunnels, Bucket::Parameters)
}

fn has_address(link: &str, query: usize, known: Option<&str>) -> bool {
    let mut lo = query;
    // URLSearchParams removes one leading '?' from its input.
    if lo < link.len() && link.as_bytes()[lo] == 63 { lo += 1; }
    while lo < link.len() {
        let hi = scan_to(link, lo, link.len(), 38);
        let eq = scan_to(link, lo, hi, 61);
        if decoded_equals(link, lo, eq, Encoding::Form, "u") {
            match known {
                None => return true,
                Some(known) => {
                    let value = if eq < hi { eq + 1 } else { hi };
                    if decoded_equals(link, value, hi, Encoding::Form, known) { return true; }
                }
            }
        }
        lo = hi + 1;
    }
    false
}

pub fn link_usable(pairing: bool, ended: bool, route: Path, known: &Option<String>, link: &str) -> bool {
    if !link_ready(pairing, ended) { return false; }
    if route == Path::Ssh { return true; }
    let at = scan_to(link, 0, link.len(), 63);
    if at == link.len() { return false; }
    has_address(link, at + 1, known.as_deref())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StepId { Server, Door, Link, TsOn, TsOpen, CfBin, CfLogin, CfCreate, CfToken, CfDoor, CfRun, CfCheck }
#[derive(Clone, Copy)]
pub enum StepState { Done, Now, Blocked, Todo }
#[derive(Clone, Copy)]
pub struct StepRow { pub id: StepId, pub done: bool }
#[derive(Clone, Copy)]
pub struct StepOut { pub id: StepId, pub state: StepState }

fn step_state(row: StepRow, blocked: Option<StepId>, now: bool) -> StepState {
    if row.done { return StepState::Done; }
    if now { return StepState::Now; }
    if blocked == Some(row.id) { return StepState::Blocked; }
    StepState::Todo
}

pub fn steps_of(rows: &[StepRow], blocked: Option<StepId>, running: bool) -> Vec<StepOut> {
    let mut out = Vec::new();
    let mut current = None;
    let mut i = 0;
    while i < rows.len() {
        let row = rows[i];
        let mut now = false;
        match current {
            Some(first) => { now = running && first == i; }
            None => {
                if !row.done {
                    current = Some(i);
                    now = running;
                }
            }
        }
        let state = step_state(row, blocked, now);
        out.push(StepOut { id: row.id, state });
        i += 1;
    }
    out
}

// channel_origin from bench/l3/origins, with usize offsets and Option for absence.
use std::fmt::Write;

// ---------------------------------------------------------------- byte classes
// ASCII trim set (KD-1: JS trim adds the Unicode spaces)
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
// [a-z0-9] after ASCII lowering
fn is_alnum(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn lower(b: u8) -> u8 { if is_upper(b) { b + 32 } else { b } }
// one byte of [^/?#@\s] (ASCII \s, KD-1)
fn is_auth(b: u8) -> bool { b != 47 && b != 63 && b != 35 && b != 64 && !is_space(b) }

// ---------------------------------------------------------------- shared helpers
// text.trim(): first kept byte
fn trim_lo(t: &[u8]) -> usize {
    let n = t.len() ;
    let mut lo: usize = 0;
    while lo < n && is_space(t[lo]) {
        lo += 1;
    }
    lo
}

// text.trim(): end of the kept bytes (>= lo)
fn trim_hi(t: &[u8], lo: usize) -> usize {
    let mut hi = t.len() ;
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    hi
}

// t[i..i + len(lit)] equals lit after ASCII lowering (`/i` on a lower-case literal)
fn eq_ci(t: &[u8], i: usize, lit: &[u8]) -> bool {
    let m = lit.len() ;
    if i + m > t.len()  {
        return false;
    }
    let mut k: usize = 0;
    while k < m {
        if lower(t[i + k]) != lit[k] {
            return false;
        }
        k += 1;
    }
    true
}

// `\d{1,5}` on t[a..b] read as a number, or -1
fn port_digits(t: &[u8], a: usize, b: usize) -> Option<usize> {
    if b - a < 1 || b - a > 5 {
        return None;
    }
    let mut v: usize = 0;
    let mut k = a;
    while k < b {
        if !is_digit(t[k]) {
            return None;
        }
        v = v * 10 + usize::from(t[k] - 48);
        k += 1;
    }
    Some(v)
}

// `${scheme}${host.toLowerCase()}` plus `:${port}` unless port == dflt (-1: no port)
fn origin_text(scheme: &str, t: &str, a: usize, b: usize, port: Option<usize>, dflt: usize) -> String {
    let mut s = String::with_capacity(scheme.len() + (b - a)  + 6);
    s.push_str(scheme);
    s = push_lower(s, t, a, b);
    if let Some(port) = port.filter(|&port| port != dflt) {
        s.push(':');
        write!(s, "{}", port).unwrap();
    }
    s
}

// s + t[lo..hi] with A-Z lowered (ASCII toLowerCase, KD-1)
fn push_lower(mut s: String, t: &str, lo: usize, hi: usize) -> String {
    let b = t.as_bytes();
    let mut j: usize = lo;
    while j < hi {
        if is_upper(b[j]) {
            s.push(lower(b[j]) as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(b[j]) {
                j += 1;
            }
            s.push_str(&t[r ..j]);
        }
    }
    s
}

// ---------------------------------------------------------------- channelOrigin
// one label of host.split('.'): /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/ after lowering
fn label_ok(t: &[u8], a: usize, b: usize) -> bool {
    if b - a < 1 || b - a > 63 || !is_alnum(t[a]) || !is_alnum(t[b - 1]) {
        return false;
    }
    let mut k = a + 1;
    while k < b - 1 {
        if !is_alnum(t[k]) && t[k] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

// host.length <= 253, host.includes('.'), every label ok, last label not /^\d+$/
fn host_ok(t: &[u8], a: usize, b: usize) -> bool {
    if b - a > 253 {
        return false;
    }
    let mut dots: usize = 0;
    let mut start = a;
    let mut k = a;
    while k < b {
        if t[k] == 46 {
            if !label_ok(t, start, k) {
                return false;
            }
            dots += 1;
            start = k + 1;
        }
        k += 1;
    }
    if dots == 0 || !label_ok(t, start, b) {
        return false;
    }
    let mut j = start;
    while j < b {
        if !is_digit(t[j]) {
            return true;
        }
        j += 1;
    }
    false
}

pub fn channel_origin(text: &str) -> Option<String> {
    let t = text.as_bytes();
    let lo = trim_lo(t);
    let hi = trim_hi(t, lo);
    // /^https:\/\/([^/?#@\s]+)\/?$/i
    if !eq_ci(t, lo, b"https://") {
        return None;
    }
    let p = lo + 8;
    let mut e = hi;
    if e > p && t[e - 1] == 47 {
        e -= 1;
    }
    if e == p {
        return None;
    }
    let mut c = None;
    let mut k = p;
    while k < e {
        if !is_auth(t[k]) {
            return None;
        }
        if c.is_none() && t[k] == 58 {
            c = Some(k);
        }
        k += 1;
    }
    // /^([^:]+)(?::(\d{1,5}))?$/
    let mut port = None;
    let mut h = e;
    if let Some(c) = c {
        port = port_digits(t, c + 1, e);
        if port.is_none() {
            return None;
        }
        h = c;
    }
    if h == p || !host_ok(t, p, h) {
        return None;
    }
    if let Some(port) = port {
        if port < 1 || port > 65535 { return None; }
    }
    Some(origin_text("https://", text, p, h, port, 443))
}

