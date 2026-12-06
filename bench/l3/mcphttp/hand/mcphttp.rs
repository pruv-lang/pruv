// Hand Rust for the pure judgement parts of Lair src/backend/app-mcp-http.ts (54e1878a).
// Sockets, timers, JSON.parse, timingSafeEqual, tool and relay calls stay on the host: the host passes flags and caps.
// Byte walks use u8 / usize (LMAPHE-S1). Header values are latin1-decoded by Node; the host passes them as UTF-8, so the
// JS whitespace set that can occur in a header value is TAB..CR, SPACE and NBSP (the two bytes C2 A0).
use std::collections::HashSet;

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// Width of the JS whitespace char at i: 1 for TAB..CR and SPACE, 2 for NBSP (C2 A0), 0 otherwise.
fn ws_len(s: &str, i: usize) -> usize {
    let n = byte_len(s);
    if i >= n {
        return 0;
    }
    let c = byte(s, i);
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && i + 1 < n && byte(s, i + 1) == 160 {
        return 2;
    }
    0
}

// UTF-16 length of a UTF-8 text: every non-continuation byte is one unit, a 4-byte lead adds one more.
fn utf16_units(s: &str) -> usize {
    let n = byte_len(s);
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = byte(s, i);
        if c < 128 || c >= 192 {
            units += 1;
        }
        if c >= 240 {
            units += 1;
        }
        i += 1;
    }
    units
}

// `url.split('?')[0]`: the end of the path.
fn path_end(url: &str) -> usize {
    let n = byte_len(url);
    let mut i: usize = 0;
    while i < n && byte(url, i) != 63 {
        i += 1;
    }
    i
}

// `lit` is a prefix of the path url[..end].
fn starts_at(url: &str, end: usize, lit: &str) -> bool {
    let m = byte_len(lit);
    if m > end {
        return false;
    }
    let mut k: usize = 0;
    while k < m {
        if byte(url, k) != byte(lit, k) {
            return false;
        }
        k += 1;
    }
    true
}

// Number of decimal digits of v (v >= 0).
fn digits(v: i64) -> usize {
    let mut d: usize = 1;
    let mut t = v / 10;
    while t > 0 {
        d += 1;
        t /= 10;
    }
    d
}

pub struct Route {
    pub kind: i64,
    pub from: usize,
    pub to: usize,
}

// Route of a request target: kind 0 the main door `/mcp`, 1 `/mcp/<slug>` with the slug at [from, to), 2 neither.
pub fn route_scan(url: &str) -> Route {
    let end = path_end(url);
    if end == 4 && starts_at(url, end, "/mcp") {
        return Route { kind: 0, from: 0, to: 0 };
    }
    if starts_at(url, end, "/mcp/") {
        return Route { kind: 1, from: 5, to: end };
    }
    Route { kind: 2, from: 0, to: 0 }
}

// 0 main door, 1 relay, 404 no door.
pub fn route_pick(kind: i64, relay_known: bool) -> i64 {
    if kind == 0 {
        return 0;
    }
    if kind == 1 && relay_known {
        return 1;
    }
    404
}

// Host header equals `127.0.0.1:<port>` (or `localhost:<port>` when allowed), compared as bytes.
pub fn host_ok(h: &str, port: i64, allow_localhost: bool) -> bool {
    let n = byte_len(h);
    let p: usize = 10;
    if !(starts_at(h, n, "127.0.0.1:") || (allow_localhost && starts_at(h, n, "localhost:"))) {
        return false;
    }
    let d = digits(port);
    if n - p != d {
        return false;
    }
    let mut v = port;
    let mut idx = n;
    while idx > p {
        if byte(h, idx - 1) != 48 + (v % 10) as u8 {
            return false;
        }
        v /= 10;
        idx -= 1;
    }
    true
}

// Content-Type value cut at `;`, trimmed and lower-cased is `application/json`: 1 yes, 0 no.
pub fn content_type_is_json(ct: &str) -> i64 {
    let n = byte_len(ct);
    let lit = "application/json";
    let mut i: usize = 0;
    let mut w = ws_len(ct, i);
    while w > 0 {
        i += w;
        w = ws_len(ct, i);
    }
    if i + 16 > n {
        return 0;
    }
    let mut k: usize = 0;
    while k < 16 {
        if lower(byte(ct, i + k)) != byte(lit, k) {
            return 0;
        }
        k += 1;
    }
    let mut j = i + 16;
    let mut w2 = ws_len(ct, j);
    while w2 > 0 {
        j += w2;
        w2 = ws_len(ct, j);
    }
    if j == n || byte(ct, j) == 59 {
        return 1;
    }
    0
}

// The first failing status of the main door ladder, 0 admit.
pub fn admit_verdict(
    stopped: bool, route_ok: bool, method_post: bool, host_ok: bool, origin_present: bool, auth_len_ok: bool,
    auth_eq: bool, type_is_json: bool, declared_known: bool, declared_len: i64, max_body: i64, receiving: i64,
    max_receiving: i64,
) -> i64 {
    if stopped {
        return 503;
    }
    if !route_ok {
        return 404;
    }
    if !method_post {
        return 405;
    }
    if !host_ok || origin_present {
        return 403;
    }
    if !auth_len_ok || !auth_eq {
        return 401;
    }
    if !type_is_json {
        return 415;
    }
    if declared_known && declared_len > max_body {
        return 413;
    }
    if receiving >= max_receiving {
        return 503;
    }
    0
}

// One body chunk: the running size over the cap answers 413, else 0.
pub fn read_verdict(running: i64, chunk_len: i64, max_body: i64) -> i64 {
    if running + chunk_len > max_body {
        return 413;
    }
    0
}

// After the body read: 503 when stopped, 1 drop silently (read failed), 0 go on.
pub fn after_read(read_failed: bool, stopped: bool) -> i64 {
    if stopped {
        return 503;
    }
    if read_failed {
        return 1;
    }
    0
}

// JSON-RPC envelope: 0 request, 1 invalid request (-32600), 2 notification, 3 invalid id (-32600).
// id_kind: 0 absent, 1 text, 2 number, 3 other. method_ok: a non-empty text.
pub fn envelope_verdict(is_object: bool, jsonrpc_ok: bool, method_ok: bool, id_kind: i64) -> i64 {
    if !is_object || !jsonrpc_ok || !method_ok {
        return 1;
    }
    if id_kind == 0 {
        return 2;
    }
    if id_kind == 3 {
        return 3;
    }
    0
}

// 0 unknown, 1 initialize, 2 ping, 3 tools/list, 4 tools/call, 5 notifications/cancelled.
pub fn method_code(method: &str) -> i64 {
    if method == "initialize" {
        return 1;
    }
    if method == "ping" {
        return 2;
    }
    if method == "tools/list" {
        return 3;
    }
    if method == "tools/call" {
        return 4;
    }
    if method == "notifications/cancelled" {
        return 5;
    }
    0
}

// Cancel a running call: a `notifications/cancelled` of the same generation whose requestId is a text or a number.
pub fn cancel_pick(code: i64, same_generation: bool, target_kind: i64) -> bool {
    code == 5 && same_generation && (target_kind == 1 || target_kind == 2)
}

// 10 initialize, 11 ping, 12 relay tools/list, 13 main tools/list, 14 tools/call, 15 unsupported (-32601).
pub fn dispatch_pick(code: i64, relay: bool) -> i64 {
    if code == 1 {
        return 10;
    }
    if code == 2 {
        return 11;
    }
    if code == 3 {
        if relay {
            return 12;
        }
        return 13;
    }
    if code == 4 {
        return 14;
    }
    15
}

// initialize answer: bit 1 echo the text protocol version, bit 2 the relay server name, bit 4 instructions.
pub fn initialize_shape(relay: bool, version_is_text: bool, has_instructions: bool) -> i64 {
    let mut bits: i64 = 0;
    if version_is_text {
        bits += 1;
    }
    if relay {
        bits += 2;
    }
    if !relay && has_instructions {
        bits += 4;
    }
    bits
}

// Relay tools/list: 0 ask the relay, 1 answer from the cache, 2 -32603 not available.
pub fn list_branch(attached: bool, same_generation: bool, has_cached: bool) -> i64 {
    if !attached || !same_generation {
        if has_cached {
            return 1;
        }
        return 2;
    }
    0
}

// A result is written only when not aborted and the generation is unchanged.
pub fn write_gate(aborted: bool, same_generation: bool) -> bool {
    !aborted && same_generation
}

// A status is written (or a cancel answers 204) only when no header was sent and the socket is alive.
pub fn can_write(headers_sent: bool, destroyed: bool) -> bool {
    !headers_sent && !destroyed
}

// tools/call precheck: 0 start, 1 -32000 unavailable, 2 unknown tool (-32602), 3 arguments not an object (-32602),
// 4 same call still running (400), 5 too many calls (error result). args_state: 0 absent, 1 object, 2 other.
pub fn call_precheck(
    attached: bool, same_generation: bool, relay: bool, tool_known: bool, name_is_text: bool, args_state: i64,
    key_running: bool, calls_n: i64, max_calls: i64,
) -> i64 {
    if !attached || !same_generation {
        return 1;
    }
    if relay {
        if !name_is_text {
            return 2;
        }
    } else if !tool_known {
        return 2;
    }
    if args_state == 2 {
        return 3;
    }
    if key_running {
        return 4;
    }
    if calls_n >= max_calls {
        return 5;
    }
    0
}

// `${path}|${typeof id}:${id}`; the host renders a number id text.
pub fn call_key(path: &str, id_is_number: bool, id_text: &str) -> String {
    let mut out = String::with_capacity(path.len() + id_text.len() + 8);
    out.push_str(path);
    out.push_str("|");
    if id_is_number {
        out.push_str("number");
    } else {
        out.push_str("string");
    }
    out.push_str(":");
    out.push_str(id_text);
    out
}

// `lair_${slug}`.
pub fn relay_name(slug: &str) -> String {
    let mut out = String::with_capacity(slug.len() + 5);
    out.push_str("lair_");
    out.push_str(slug);
    out
}

// attach: the next name set equals the opening one. Names are joined text cut by cumulative ends; duplicates collapse
// like `new Set` / `new Map`. 0 equal, 1 count differs, 2 a name is missing, 3 malformed ends.
pub fn names_equal(open_joined: &str, open_ends: &[i64], next_joined: &str, next_ends: &[i64]) -> i64 {
    let mut open: HashSet<&str> = HashSet::new();
    let mut a: usize = 0;
    let mut i: usize = 0;
    while i < open_ends.len() {
        let e = open_ends[i];
        if e < a as i64 || e > open_joined.len() as i64 {
            return 3;
        }
        let b = e as usize;
        if !open_joined.is_char_boundary(a) || !open_joined.is_char_boundary(b) {
            return 3;
        }
        open.insert(&open_joined[a..b]);
        a = b;
        i += 1;
    }
    let mut next: HashSet<&str> = HashSet::new();
    a = 0;
    i = 0;
    while i < next_ends.len() {
        let e = next_ends[i];
        if e < a as i64 || e > next_joined.len() as i64 {
            return 3;
        }
        let b = e as usize;
        if !next_joined.is_char_boundary(a) || !next_joined.is_char_boundary(b) {
            return 3;
        }
        let name = &next_joined[a..b];
        if !open.contains(name) {
            return 2;
        }
        next.insert(name);
        a = b;
        i += 1;
    }
    if next.len() != open.len() {
        return 1;
    }
    0
}

pub struct HookPath {
    pub a_from: usize,
    pub a_to: usize,
    pub b_from: usize,
    pub b_to: usize,
}

// `/hooks/<a>/<b>` on the path before `?`, two non-empty segments without `/`; all zero when not matched.
pub fn hook_path_pick(url: &str) -> HookPath {
    let none = HookPath { a_from: 0, a_to: 0, b_from: 0, b_to: 0 };
    let end = path_end(url);
    if !starts_at(url, end, "/hooks/") {
        return none;
    }
    let mut j: usize = 7;
    while j < end && byte(url, j) != 47 {
        j += 1;
    }
    if j == 7 || j == end {
        return none;
    }
    let mut k = j + 1;
    while k < end && byte(url, k) != 47 {
        k += 1;
    }
    if k == j + 1 || k != end {
        return none;
    }
    HookPath { a_from: 7, a_to: j, b_from: j + 1, b_to: k }
}

// x-lair-event-id: kind 0 absent, 1 text, 2 array. Rejected (400) when an array, blank after trim, or over max_len UTF-16 units.
pub fn event_header_ok(kind: i64, value: &str, max_len: usize) -> bool {
    if kind == 2 {
        return false;
    }
    if kind == 0 {
        return true;
    }
    let n = byte_len(value);
    let mut i: usize = 0;
    let mut w = ws_len(value, i);
    while w > 0 {
        i += w;
        w = ws_len(value, i);
    }
    if i >= n {
        return false;
    }
    utf16_units(value) <= max_len
}

// First failing status of the webhook door ladder, 0 admit.
pub fn hook_admit_verdict(
    path_ok: bool, method_post: bool, host_ok: bool, event_ok: bool, declared_known: bool, declared_len: i64,
    max_body: i64, receiving: i64, max_receiving: i64,
) -> i64 {
    if !path_ok {
        return 404;
    }
    if !method_post {
        return 405;
    }
    if !host_ok {
        return 403;
    }
    if !event_ok {
        return 400;
    }
    if declared_known && declared_len > max_body {
        return 413;
    }
    if receiving >= max_receiving {
        return 503;
    }
    0
}

// After the body: 404 when a segment does not decode, 503 without an ingest, else 404 not-found or 202.
pub fn hook_result_status(decode_ok: bool, has_ingest: bool, not_found: bool) -> i64 {
    if !decode_ok {
        return 404;
    }
    if !has_ingest {
        return 503;
    }
    if not_found {
        return 404;
    }
    202
}

fn hook_type_max() -> usize {
    200
}

// The content-type header is passed on only when it is a text of at most 200 UTF-16 units.
pub fn hook_type_kept(is_text: bool, value: &str) -> bool {
    is_text && utf16_units(value) <= hook_type_max()
}
