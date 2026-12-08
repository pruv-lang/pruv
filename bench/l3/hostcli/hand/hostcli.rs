// LMAP-UF hand Rust (written first): the pure parts of Lair 18e452470 src/server/cli.ts (parseArgs, requireFlag,
// parseAddressFlag, checkVia, effectiveVia, hasCloudflareTunnelOrigin, planAddresses, newlyOpened, newlyOpenedStop,
// dropBindingsTransform, readConfiguredAddresses tail, offlineCleanupView reason, isHostNotRunning, describeEngineSteps,
// judgeBackupAfterLoss). root.pruv has the same structure. Bytes are walked as u8 with usize positions (LMAPHE-S1),
// except the bench/l3/origins copy below, which is kept unchanged.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

// ================================================================ bench/l3/origins hand/origins.rs lines 9-193 (unchanged)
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
fn trim_lo(t: &[u8]) -> i64 {
    let n = t.len() as i64;
    let mut lo: i64 = 0;
    while lo < n && is_space(t[lo as usize]) {
        lo += 1;
    }
    lo
}

// text.trim(): end of the kept bytes (>= lo)
fn trim_hi(t: &[u8], lo: i64) -> i64 {
    let mut hi = t.len() as i64;
    while hi > lo && is_space(t[(hi - 1) as usize]) {
        hi -= 1;
    }
    hi
}

// t[i..i + len(lit)] equals lit after ASCII lowering (`/i` on a lower-case literal)
fn eq_ci(t: &[u8], i: i64, lit: &[u8]) -> bool {
    let m = lit.len() as i64;
    if i + m > t.len() as i64 {
        return false;
    }
    let mut k: i64 = 0;
    while k < m {
        if lower(t[(i + k) as usize]) != lit[k as usize] {
            return false;
        }
        k += 1;
    }
    true
}

// `\d{1,5}` on t[a..b] read as a number, or -1
fn port_digits(t: &[u8], a: i64, b: i64) -> i64 {
    if b - a < 1 || b - a > 5 {
        return -1;
    }
    let mut v: i64 = 0;
    let mut k = a;
    while k < b {
        if !is_digit(t[k as usize]) {
            return -1;
        }
        v = v * 10 + (t[k as usize] - 48) as i64;
        k += 1;
    }
    v
}

// `${scheme}${host.toLowerCase()}` plus `:${port}` unless port == dflt (-1: no port)
fn origin_text(scheme: &str, t: &str, a: i64, b: i64, port: i64, dflt: i64) -> String {
    let mut s = String::with_capacity(scheme.len() + (b - a) as usize + 6);
    s.push_str(scheme);
    s = push_lower(s, t, a, b);
    if port != -1 && port != dflt {
        s.push(':');
        write!(s, "{}", port).unwrap();
    }
    s
}

// s + t[lo..hi] with A-Z lowered (ASCII toLowerCase, KD-1)
fn push_lower(mut s: String, t: &str, lo: i64, hi: i64) -> String {
    let b = t.as_bytes();
    let mut j: i64 = lo;
    while j < hi {
        if is_upper(b[j as usize]) {
            s.push(lower(b[j as usize]) as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(b[j as usize]) {
                j += 1;
            }
            s.push_str(&t[r as usize..j as usize]);
        }
    }
    s
}

// ---------------------------------------------------------------- channelOrigin
// one label of host.split('.'): /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/ after lowering
fn label_ok(t: &[u8], a: i64, b: i64) -> bool {
    if b - a < 1 || b - a > 63 || !is_alnum(t[a as usize]) || !is_alnum(t[(b - 1) as usize]) {
        return false;
    }
    let mut k = a + 1;
    while k < b - 1 {
        if !is_alnum(t[k as usize]) && t[k as usize] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

// host.length <= 253, host.includes('.'), every label ok, last label not /^\d+$/
fn host_ok(t: &[u8], a: i64, b: i64) -> bool {
    if b - a > 253 {
        return false;
    }
    let mut dots: i64 = 0;
    let mut start = a;
    let mut k = a;
    while k < b {
        if t[k as usize] == 46 {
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
        if !is_digit(t[j as usize]) {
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
    if e > p && t[(e - 1) as usize] == 47 {
        e -= 1;
    }
    if e == p {
        return None;
    }
    let mut c: i64 = -1;
    let mut k = p;
    while k < e {
        if !is_auth(t[k as usize]) {
            return None;
        }
        if c == -1 && t[k as usize] == 58 {
            c = k;
        }
        k += 1;
    }
    // /^([^:]+)(?::(\d{1,5}))?$/
    let mut port: i64 = -1;
    let mut h = e;
    if c != -1 {
        port = port_digits(t, c + 1, e);
        if port == -1 {
            return None;
        }
        h = c;
    }
    if h == p || !host_ok(t, p, h) {
        return None;
    }
    if port != -1 && (port < 1 || port > 65535) {
        return None;
    }
    Some(origin_text("https://", text, p, h, port, 443))
}
// ================================================================ end of the origins copy

// ---------------------------------------------------------------- types
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FlagVal { On, Text(String) }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlagRow { pub key: String, pub value: FlagVal }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Args { pub positional: Vec<String>, pub flags: Vec<FlagRow> }
// bench/l3/wizardsteps's tunnel kind (host answer of tunnelOfAddress, which is not ported)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tunnel { Tailscale, Cloudflare, Neither }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TunnelRow { pub kind: Tunnel }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BindingRow { pub origin: String, pub tunnel: Tunnel }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AddrErr { Fine, Usage, BadItem, TooMany }
// LG-11 workaround (GAPFIX-11 not on the base): err + list instead of Result<Vec<String>, ..>
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AddrOut { pub err: AddrErr, pub item: Option<String>, pub origins: Vec<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CfVia { Cloudflare, Proxy }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViaErr { Fine, Missing, Bad, NotExternal }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ViaOut { pub err: ViaErr, pub via: Option<CfVia> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op { Add, Remove, Via }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Current { pub addresses: Vec<String>, pub via: Option<CfVia>, pub enabled: bool, pub binding_origins: Vec<String>, pub cf_origin: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanErr { Fine, ViaUsage, ViaBlocked, TooMany, ViaMismatch }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    pub err: PlanErr, pub addresses: Vec<String>, pub removed_addresses: Vec<String>, pub removed_bindings: Vec<String>,
    pub kept_bindings: Vec<String>, pub via: Option<CfVia>, pub enabled: bool, pub changed: bool, pub notice: Option<String>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenReason { LastBinding, Recomputed }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Opened { pub origin: String, pub reason: OpenReason }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropAction { Untouched, Kept, Removed }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Dropped { pub action: DropAction, pub kept: Vec<String> }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Configured { pub via: Option<CfVia>, pub origins: Vec<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { NoRecord, NotValid, IdChanged }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EngineIn { pub engine: String, pub state: String, pub available: bool, pub version: Option<String>, pub detail: String }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StepOut { pub engine: String, pub ready: bool, pub state: String, pub line: String }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatFact { Dir, NotDir, Absent, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileFact { Present, Absent, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContentFact { Good, Bad, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BackupKind { Done, Failed, Unknown }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BackupOut { pub kind: BackupKind, pub error: Option<String>, pub detail: Option<String> }

// ---------------------------------------------------------------- JS white space (phonetext's byte helpers)
// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

// JS `trim()`
fn js_trimmed(text: &str) -> &str {
    let t = text.as_bytes();
    let mut lo = 0;
    while lo < t.len() {
        let w = space_at(t, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = t.len();
    while hi > lo {
        let w = space_before(t, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &text[lo..hi]
}

// ---------------------------------------------------------------- parseArgs / requireFlag
// arg.startsWith('--')
fn is_flag(a: &[u8]) -> bool { a.len() >= 2 && a[0] == 45 && a[1] == 45 }

// arg.indexOf('=') or the length
fn key_end(a: &[u8]) -> usize {
    let mut k = 2;
    while k < a.len() && a[k] != 61 {
        k += 1;
    }
    k
}

pub fn parse_args(argv: &[String]) -> Args {
    // Map.set: the key keeps its first place and takes its last value; first pass finds the last value per key.
    let mut last: HashMap<&str, usize> = HashMap::new();
    let mut i = 0;
    while i < argv.len() {
        let a = argv[i].as_bytes();
        if is_flag(a) {
            last.insert(&argv[i][2..key_end(a)], i);
        }
        i += 1;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut positional: Vec<String> = Vec::new();
    let mut flags: Vec<FlagRow> = Vec::new();
    let mut j = 0;
    while j < argv.len() {
        let a = argv[j].as_bytes();
        if is_flag(a) {
            let key = &argv[j][2..key_end(a)];
            if seen.insert(key) {
                let at = last[key];
                let w = argv[at].as_bytes();
                let e = key_end(w);
                let value = if e < w.len() { FlagVal::Text(argv[at][e + 1..].to_string()) } else { FlagVal::On };
                flags.push(FlagRow { key: key.to_string(), value });
            }
        } else {
            positional.push(argv[j].clone());
        }
        j += 1;
    }
    Args { positional, flags }
}

// flags.get(name): its place
fn flag_index(flags: &[FlagRow], name: &str) -> Option<usize> {
    let mut i = 0;
    while i < flags.len() {
        if flags[i].key == name {
            return Some(i);
        }
        i += 1;
    }
    None
}

// typeof value === 'string' && value.trim() -> value.trim(); else None (host throws `--${name}=값 이 필요해.`)
pub fn require_flag(flags: &[FlagRow], name: &str) -> Option<String> {
    if let Some(i) = flag_index(flags, name) {
        if let FlagVal::Text(v) = &flags[i].value {
            let t = js_trimmed(v);
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------- parseAddressFlag
fn addr_fail(err: AddrErr, item: Option<String>) -> AddrOut { AddrOut { err, item, origins: Vec::new() } }

// raw.split(/[\s,]+/).filter(Boolean) -> channelOrigin each; first bad item; first-seen; cap 8.
// resolveWebBindings stays host (it runs on the Fine list).
pub fn address_list(flags: &[FlagRow]) -> AddrOut {
    let Some(i) = flag_index(flags, "address") else { return addr_fail(AddrErr::Fine, None) };
    let FlagVal::Text(raw) = &flags[i].value else { return addr_fail(AddrErr::Usage, None) };
    if js_trimmed(raw).is_empty() {
        return addr_fail(AddrErr::Usage, None);
    }
    let t = raw.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < t.len() {
        if t[k] == 44 {
            k += 1;
            continue;
        }
        let w = space_at(t, k);
        if w > 0 {
            k += w;
            continue;
        }
        let start = k;
        while k < t.len() && t[k] != 44 && space_at(t, k) == 0 {
            k += 1;
        }
        let item = &raw[start..k];
        match channel_origin(item) {
            None => return addr_fail(AddrErr::BadItem, Some(item.to_string())),
            Some(origin) => {
                if !out.contains(&origin) {
                    out.push(origin);
                }
            }
        }
    }
    if out.len() > 8 {
        return addr_fail(AddrErr::TooMany, None);
    }
    AddrOut { err: AddrErr::Fine, item: None, origins: out }
}

// ---------------------------------------------------------------- checkVia / effectiveVia / hasCloudflareTunnelOrigin
fn any_cloudflare(tunnels: &[TunnelRow]) -> bool {
    let mut i = 0;
    while i < tunnels.len() {
        if tunnels[i].kind == Tunnel::Cloudflare {
            return true;
        }
        i += 1;
    }
    false
}

// checkVia(flags.get('via'), addresses); tunnels[i] = tunnelOfAddress(addresses[i]) (host)
pub fn check_via(flags: &[FlagRow], tunnels: &[TunnelRow]) -> ViaOut {
    let external = any_cloudflare(tunnels);
    let Some(i) = flag_index(flags, "via") else {
        return ViaOut { err: if external { ViaErr::Missing } else { ViaErr::Fine }, via: None };
    };
    let mut via: Option<CfVia> = None;
    if let FlagVal::Text(v) = &flags[i].value {
        if v == "cloudflare" {
            via = Some(CfVia::Cloudflare);
        } else if v == "proxy" {
            via = Some(CfVia::Proxy);
        }
    }
    if via.is_none() {
        return ViaOut { err: ViaErr::Bad, via: None };
    }
    if !external {
        return ViaOut { err: ViaErr::NotExternal, via: None };
    }
    ViaOut { err: ViaErr::Fine, via }
}

pub fn effective_via(stored: Option<CfVia>) -> CfVia {
    match stored {
        Some(v) => v,
        None => CfVia::Cloudflare,
    }
}

pub fn has_cloudflare_tunnel_origin(tunnels: &[TunnelRow], bindings: &[BindingRow]) -> bool {
    if any_cloudflare(tunnels) {
        return true;
    }
    let mut i = 0;
    while i < bindings.len() {
        if bindings[i].tunnel == Tunnel::Cloudflare {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- planAddresses
fn via_name(v: CfVia) -> &'static str {
    match v {
        CfVia::Cloudflare => "cloudflare",
        CfVia::Proxy => "proxy",
    }
}

fn via_help() -> &'static str {
    "--via=cloudflare 는 실제 Cloudflare 가 앞에서 CF-Connecting-IP 를 붙여 주는 통로이고, --via=proxy 는 직접 둔 HTTPS 프록시라 IP 머리글을 믿지 않고 암호 실패 제한을 한 묶음으로 세. 프록시·터널 예시는 lair host guide [tailscale|cloudflare|proxy] 로 봐."
}

fn plan_fail(err: PlanErr, current: &Current) -> Plan {
    Plan {
        err, addresses: Vec::new(), removed_addresses: Vec::new(), removed_bindings: Vec::new(), kept_bindings: Vec::new(),
        via: current.via, enabled: current.enabled, changed: false, notice: None,
    }
}

fn copy_list(v: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        out.push(v[i].clone());
        i += 1;
    }
    out
}

fn list_has(v: &[String], x: &str) -> bool {
    let mut i = 0;
    while i < v.len() {
        if v[i] == x {
            return true;
        }
        i += 1;
    }
    false
}

// planAddresses without the resolveWebBindings check (host runs it on the Fine plan: addresses, kept_bindings
// for remove, the current bindings otherwise). kept_bindings is filled only for remove.
pub fn plan_addresses(current: &Current, op: Op, given: &[String], via: Option<CfVia>, init: bool) -> Plan {
    if op == Op::Via {
        let Some(v) = via else { return plan_fail(PlanErr::ViaUsage, current) };
        if current.cf_origin {
            return plan_fail(PlanErr::ViaBlocked, current);
        }
        let mut plan = plan_fail(PlanErr::Fine, current);
        plan.addresses = copy_list(&current.addresses);
        let mut notice = String::new();
        if effective_via(current.via) == v {
            notice.push_str("이미 ");
            notice.push_str(via_name(v));
            notice.push_str(" 통로야.");
        } else {
            plan.via = Some(v);
            plan.changed = true;
            notice.push_str("통로 종류를 ");
            notice.push_str(via_name(v));
            notice.push_str(" 로 바꾸면 접속자 주소 머리글(CF-Connecting-IP)을 믿는지가 달라져. 바꾸기 전에 기존 전달 경로(터널이나 프록시)를 직접 닫았는지 확인해 줘. 주소 목록이 비었다고 그 통로가 닫힌 것은 아니야. ");
            notice.push_str(via_help());
        }
        plan.notice = Some(notice);
        return plan;
    }
    let mut plan = plan_fail(PlanErr::Fine, current);
    if op == Op::Add {
        let mut addresses = copy_list(&current.addresses);
        let mut i = 0;
        while i < given.len() {
            if !list_has(&addresses, &given[i]) {
                addresses.push(given[i].clone());
            }
            i += 1;
        }
        if addresses.len() > 8 {
            return plan_fail(PlanErr::TooMany, current);
        }
        if let Some(v) = via {
            if !init && effective_via(current.via) != v {
                return plan_fail(PlanErr::ViaMismatch, current);
            }
            plan.via = Some(v);
            plan.enabled = true;
        }
        plan.changed = addresses.len() != current.addresses.len() || plan.via != current.via || plan.enabled != current.enabled;
        plan.addresses = addresses;
        return plan;
    }
    // remove: the given origins leave the address list and the explicit web bindings (A14)
    let mut drop: HashSet<&str> = HashSet::new();
    let mut g = 0;
    while g < given.len() {
        drop.insert(&given[g]);
        g += 1;
    }
    let mut i = 0;
    while i < current.addresses.len() {
        if drop.contains(current.addresses[i].as_str()) {
            plan.removed_addresses.push(current.addresses[i].clone());
        } else {
            plan.addresses.push(current.addresses[i].clone());
        }
        i += 1;
    }
    let mut b = 0;
    while b < current.binding_origins.len() {
        if drop.contains(current.binding_origins[b].as_str()) {
            plan.removed_bindings.push(current.binding_origins[b].clone());
        } else {
            plan.kept_bindings.push(current.binding_origins[b].clone());
        }
        b += 1;
    }
    plan.changed = !plan.removed_addresses.is_empty() || !plan.removed_bindings.is_empty();
    plan
}

// newlyOpened: origins of the host-resolved bindings (first seen) not in the host-given before set
pub fn newly_opened(before: &[String], resolved: &[String], removed_bindings: usize, bindings_left: usize) -> Vec<Opened> {
    let reason = if removed_bindings > 0 && bindings_left == 0 { OpenReason::LastBinding } else { OpenReason::Recomputed };
    let mut old: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < before.len() {
        old.insert(&before[i]);
        i += 1;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<Opened> = Vec::new();
    let mut j = 0;
    while j < resolved.len() {
        if seen.insert(&resolved[j]) && !old.contains(resolved[j].as_str()) {
            out.push(Opened { origin: resolved[j].clone(), reason });
        }
        j += 1;
    }
    out
}

// newlyOpenedStop: the error text
pub fn newly_opened_stop(origins: &[String]) -> String {
    let mut s = String::from("이 삭제로 새로 열리는 웹 출처가 있어서 멈췄어(저장하지 않았어): ");
    let mut i = 0;
    while i < origins.len() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&origins[i]);
        i += 1;
    }
    s.push_str(". 열려도 괜찮으면 --yes 를 붙여 다시 실행해.");
    s
}

// dropBindingsTransform: has_bindings = settings.web?.bindings is set (an empty array counts)
pub fn drop_bindings(origins: &[String], has_bindings: bool, bindings: &[String]) -> Dropped {
    if origins.is_empty() || !has_bindings {
        return Dropped { action: DropAction::Untouched, kept: Vec::new() };
    }
    let mut gone: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < origins.len() {
        gone.insert(&origins[i]);
        i += 1;
    }
    let mut kept: Vec<String> = Vec::new();
    let mut j = 0;
    while j < bindings.len() {
        if !gone.contains(bindings[j].as_str()) {
            kept.push(bindings[j].clone());
        }
        j += 1;
    }
    let action = if kept.is_empty() { DropAction::Removed } else { DropAction::Kept };
    Dropped { action, kept }
}

// readConfiguredAddresses tail: stored = raw.cloudflare.via when it is a string ("" otherwise: any other text
// picks null the same way); bindings = resolved.bindings (read only when resolved_ok).
pub fn configured(stored: &str, tunnels: &[TunnelRow], resolved_ok: bool, bindings: &[BindingRow]) -> Configured {
    let mut origins: Vec<String> = Vec::new();
    let mut external = any_cloudflare(tunnels);
    if resolved_ok {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut i = 0;
        while i < bindings.len() {
            if seen.insert(&bindings[i].origin) {
                origins.push(bindings[i].origin.clone());
            }
            if bindings[i].tunnel == Tunnel::Cloudflare {
                external = true;
            }
            i += 1;
        }
    }
    let via = if stored == "proxy" {
        Some(CfVia::Proxy)
    } else if stored == "cloudflare" || external {
        Some(CfVia::Cloudflare)
    } else {
        None
    };
    Configured { via, origins }
}

// ---------------------------------------------------------------- offlineCleanupView (one device)
// revoked / credential: truthiness of revokedAt / webCredential; id_text: typeof id === 'string';
// origin: webOrigin when a string else ""; id_saved: webOriginId when a number; id_now: webOriginIdOf (host, origin != "")
pub fn cleanup_reason(revoked: bool, credential: bool, id_text: bool, origin: &str, id_saved: Option<i64>, id_now: Option<i64>) -> Option<Reason> {
    if revoked || !credential || !id_text {
        return None;
    }
    let Some(saved) = id_saved else { return Some(Reason::NoRecord) };
    if origin.is_empty() {
        return Some(Reason::NoRecord);
    }
    match id_now {
        None => Some(Reason::NotValid),
        Some(now) => {
            if now != saved {
                Some(Reason::IdChanged)
            } else {
                None
            }
        }
    }
}

// ---------------------------------------------------------------- isHostNotRunning
// needle occurs in t
fn has_text(t: &[u8], needle: &[u8]) -> bool {
    if needle.len() > t.len() {
        return false;
    }
    let mut i = 0;
    while i + needle.len() <= t.len() {
        if &t[i..i + needle.len()] == needle {
            return true;
        }
        i += 1;
    }
    false
}

// /이 서버가 실행 중이 아니야|이 서버 잠금 메타데이터가 없어/.test(error)
pub fn is_host_not_running(error: &str) -> bool {
    let t = error.as_bytes();
    has_text(t, "이 서버가 실행 중이 아니야".as_bytes()) || has_text(t, "이 서버 잠금 메타데이터가 없어".as_bytes())
}

// ---------------------------------------------------------------- describeEngineSteps
// ENGINE_LABELS at the pin (src/shared/contracts.ts:472-474)
fn label_of(engine: &str) -> Option<&'static str> {
    match engine {
        "codex" => Some("Codex"),
        "claude" => Some("Claude"),
        "grok" => Some("Grok"),
        "agy" => Some("Antigravity"),
        "opencode" => Some("OpenCode"),
        "kiro" => Some("Kiro"),
        "qwen" => Some("Qwen Code"),
        "gemini" => Some("Gemini CLI"),
        "copilot" => Some("GitHub Copilot"),
        "cursor" => Some("Cursor"),
        "none" => Some(""),
        _ => None,
    }
}

fn login_of(engine: &str) -> Option<&'static str> {
    match engine {
        "codex" => Some("codex login"),
        "claude" => Some("claude auth login"),
        "grok" => Some("Lair 화면의 엔진 설정에서 Grok 로그인(앱 전용 폴더에 로그인해)"),
        _ => None,
    }
}

fn engine_line(row: &EngineIn, user: &str) -> StepOut {
    let label = match label_of(&row.engine) {
        Some(l) => l,
        None => row.engine.as_str(),
    };
    let mut line = String::new();
    if row.state == "ready" && row.available {
        line.push_str(label);
        line.push_str(": 준비됨");
        if let Some(v) = &row.version {
            if !v.is_empty() {
                line.push_str(" (");
                line.push_str(v);
                line.push(')');
            }
        }
        return StepOut { engine: row.engine.clone(), ready: true, state: row.state.clone(), line };
    }
    if row.state == "missing" {
        line.push_str(label);
        line.push_str(" 가 설치돼 있지 않아. OS 사용자 ");
        line.push_str(user);
        line.push_str(" 로 ");
        line.push_str(label);
        line.push_str(" 공식 설치본을 설치해 줘(~/.local/bin 이나 PATH 의 폴더).");
    } else if row.state == "login-required" {
        line.push_str(label);
        line.push_str(" 로그인이 필요해. OS 사용자 ");
        line.push_str(user);
        line.push_str(" 로 ");
        match login_of(&row.engine) {
            Some(cmd) => line.push_str(cmd),
            None => {
                line.push_str(label);
                line.push_str(" 의 공식 로그인 명령");
            }
        }
        line.push_str(" 을 실행해 줘.");
    } else if row.state == "unsupported-version" {
        line.push_str(label);
        line.push_str(" 버전이 너무 옛날이야. OS 사용자 ");
        line.push_str(user);
        line.push_str(" 로 공식 방법으로 올려 줘.");
    } else if row.state == "checking" {
        line.push_str(label);
        line.push_str(" 상태를 확인하는 중이야. 잠시 뒤 다시 check 해 줘.");
    } else {
        line.push_str(label);
        line.push_str(" 상태: ");
        line.push_str(&row.state);
        line.push('.');
    }
    line.push_str(" (");
    line.push_str(&row.detail);
    line.push(')');
    StepOut { engine: row.engine.clone(), ready: false, state: row.state.clone(), line }
}

// have = engines is not null / undefined; rows = Object.entries(engines) (host order); user = process.env pick (host)
pub fn describe_engine_steps(have: bool, rows: &[EngineIn], user: &str) -> Vec<StepOut> {
    let mut out: Vec<StepOut> = Vec::with_capacity(rows.len() + 1);
    if !have {
        out.push(StepOut {
            engine: String::from("*"), ready: false, state: String::from("unknown"),
            line: String::from("엔진 준비는 서버가 떠 있고 실행부가 2초 안에 답할 때 확인돼. lair host serve 로 띄운 뒤 다시 check 해 줘."),
        });
        return out;
    }
    let mut i = 0;
    while i < rows.len() {
        out.push(engine_line(&rows[i], user));
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- judgeBackupAfterLoss
// cannotCheck(what, error): why = code ?? message ?? '알 수 없음' (host)
fn cannot_check(what: &str, why: &str, folder: &str) -> BackupOut {
    let mut e = String::from("결과를 확인하지 못했어. ");
    e.push_str(what);
    e.push_str(" 확인에 실패했어(");
    e.push_str(why);
    e.push_str("): ");
    e.push_str(folder);
    BackupOut { kind: BackupKind::Unknown, error: Some(e), detail: Some(folder.to_string()) }
}

fn with_folder(kind: BackupKind, head: &str, folder: &str) -> BackupOut {
    let mut e = String::from(head);
    e.push_str(folder);
    BackupOut { kind, error: Some(e), detail: Some(folder.to_string()) }
}

// folder: "" when undefined (both are falsy); the facts and why come from the host's stat / inspectRecordsBackup
pub fn backup_verdict(folder: &str, stat: StatFact, manifest: FileFact, content: ContentFact, why: &str) -> BackupOut {
    if folder.is_empty() {
        return BackupOut {
            kind: BackupKind::Unknown, error: Some(String::from("결과를 확인하지 못했어.")),
            detail: Some(String::from("이 서버와의 관리 연결이 끊겼고 백업 폴더 경로를 받지 못했어. 이 서버를 다시 띄운 뒤 백업 폴더와 완성 표지(manifest.json)를 확인해 줘.")),
        };
    }
    match stat {
        StatFact::Absent => {
            return BackupOut {
                kind: BackupKind::Failed, error: Some(String::from("이 서버가 종료되면서 백업이 중단된 것으로 보여. 미완성 폴더는 남아 있지 않아.")),
                detail: Some(folder.to_string()),
            };
        }
        StatFact::Failed => return cannot_check("백업 폴더", why, folder),
        StatFact::NotDir => return with_folder(BackupKind::Unknown, "결과를 확인하지 못했어. 백업 경로가 폴더가 아니야: ", folder),
        StatFact::Dir => {}
    }
    match manifest {
        FileFact::Absent => return with_folder(BackupKind::Unknown, "결과를 확인하지 못했어. 백업 폴더에 완성 표지(manifest.json)가 없어: ", folder),
        FileFact::Failed => return cannot_check("완성 표지(manifest.json)", why, folder),
        FileFact::Present => {}
    }
    match content {
        ContentFact::Good => BackupOut { kind: BackupKind::Done, error: None, detail: Some(folder.to_string()) },
        ContentFact::Bad => {
            let mut e = String::from("백업이 검증을 통과하지 못했어: ");
            e.push_str(why);
            BackupOut { kind: BackupKind::Failed, error: Some(e), detail: Some(folder.to_string()) }
        }
        ContentFact::Failed => cannot_check("백업 내용", why, folder),
    }
}
