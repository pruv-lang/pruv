// LMAP-NN hand Rust: MCP OAuth discovery rules, URL checks and authorize query assembly.
// src/backend/mcp-oauth.ts at Lair d0be5789. Walks bytes as u8 / usize and never widens to i64 (LMAPHE-S1).

pub struct Span { pub found: bool, pub start: i64, pub len: i64 }

// Length of `s` without its trailing `/` run.
fn trim_slashes(s: &str) -> usize {
    let b = s.as_bytes();
    let mut end = b.len();
    while end > 0 && b[end - 1] == b'/' { end -= 1; }
    end
}

// canonicalResource (53-58): hash dropped, `/` becomes empty, trailing `/` runs stripped.
pub fn canonical_resource(proto: &str, host: &str, pathname: &str, search: &str) -> String {
    let bytes = pathname.as_bytes();
    let mut end = if pathname == "/" { 0 } else { bytes.len() };
    while end > 0 && bytes[end - 1] == b'/' { end -= 1; }
    let mut out = String::with_capacity(proto.len() + host.len() + end + search.len() + 2);
    out.push_str(proto);
    out.push_str("//");
    out.push_str(host);
    out.push_str(&pathname[..end]);
    out.push_str(search);
    out
}

// isLoopbackHttp (60-63) on host-parsed facts.
pub fn is_loopback_http(http: bool, host: &str) -> bool {
    http && (host == "127.0.0.1" || host == "localhost" || host == "[::1]")
}

// checkSecure (66-73): 0 allowed, 1 insecure.
pub fn secure_verdict(parse_ok: bool, https: bool, mcp_loopback: bool, target_loopback: bool, same_host: bool) -> i64 {
    if parse_ok && (https || (mcp_loopback && target_loopback && same_host)) { 0 } else { 1 }
}

// checkEndpoint (76-80): 0 allowed, 1 insecure.
pub fn endpoint_verdict(parse_ok: bool, https: bool, loopback: bool) -> i64 {
    if parse_ok && (https || loopback) { 0 } else { 1 }
}

fn is_ws(c: u8) -> bool { (9..=13).contains(&c) || c == 32 }
fn fold(c: u8) -> u8 { if c.is_ascii_uppercase() { c + 32 } else { c } }

// challengeParam (128-131): span of the value inside `header`.
pub fn challenge_param(header: &str, name: &str) -> Span {
    let h = header.as_bytes();
    let nm = name.as_bytes();
    let none = Span { found: false, start: 0, len: 0 };
    let mut s: usize = 0;
    while s + nm.len() + 2 <= h.len() {
        if s == 0 || is_ws(h[s - 1]) || h[s - 1] == b',' {
            let mut k = 0;
            while k < nm.len() && fold(h[s + k]) == fold(nm[k]) { k += 1; }
            if k == nm.len() {
                let mut p = s + nm.len();
                while p < h.len() && is_ws(h[p]) { p += 1; }
                if p < h.len() && h[p] == b'=' {
                    p += 1;
                    while p < h.len() && is_ws(h[p]) { p += 1; }
                    if p < h.len() && h[p] == b'"' {
                        let mut j = p + 1;
                        while j < h.len() && h[j] != b'"' { j += 1; }
                        if j < h.len() {
                            if j == p + 1 { return none; }
                            return Span { found: true, start: (p + 1) as i64, len: (j - p - 1) as i64 };
                        }
                    } else {
                        let mut r = p;
                        while r < h.len() && !(is_ws(h[r]) || h[r] == b',' || h[r] == b'"') { r += 1; }
                        if r > p { return Span { found: true, start: p as i64, len: (r - p) as i64 }; }
                    }
                }
            }
        }
        s += 1;
    }
    none
}

// protectedResource (139-146): the index-th URL to try, "" when there is none.
pub fn protected_url(origin: &str, pathname: &str, hinted: &str, index: i64) -> String {
    if !hinted.is_empty() {
        return if index == 0 { hinted.to_string() } else { String::new() };
    }
    let path = if pathname == "/" { "" } else { pathname };
    if index == 0 { return format!("{origin}/.well-known/oauth-protected-resource{path}"); }
    if index == 1 && !path.is_empty() { return format!("{origin}/.well-known/oauth-protected-resource"); }
    String::new()
}

// authServerMeta (155-162): the index-th URL to try, "" when there is none.
pub fn auth_meta_url(origin: &str, pathname: &str, index: i64) -> String {
    let b = pathname.as_bytes();
    let mut end = if pathname == "/" { 0 } else { b.len() };
    while end > 0 && b[end - 1] == b'/' { end -= 1; }
    let path = &pathname[..end];
    match index {
        0 => format!("{origin}/.well-known/oauth-authorization-server{path}"),
        1 => format!("{origin}/.well-known/openid-configuration{path}"),
        2 if !path.is_empty() => format!("{origin}{path}/.well-known/openid-configuration"),
        _ => String::new(),
    }
}

// 167: issuers are equal after stripping trailing `/` runs.
pub fn issuer_same(a: &str, b: &str) -> bool { a.as_bytes()[..trim_slashes(a)] == b.as_bytes()[..trim_slashes(b)] }

// 167-178: 0 ok, 1 issuer mismatch, 2 no PKCE, 3 no metadata, 4 insecure.
pub fn meta_verdict(issuer_ok: bool, pkce: bool, has_auth: bool, has_token: bool, auth_ok: bool, token_ok: bool,
                    has_reg: bool, reg_ok: bool, has_rev: bool, rev_ok: bool) -> i64 {
    if !issuer_ok { return 1; }
    if !pkce { return 2; }
    if !has_auth || !has_token { return 3; }
    if !auth_ok || !token_ok { return 4; }
    if has_reg && !reg_ok { return 4; }
    if has_rev && !rev_ok { return 4; }
    0
}

// 191-226: 0 ok, 1 declared resource differs, 2 no issuer.
pub fn discover_verdict(declared: bool, same: bool, has_server: bool, has_hint: bool) -> i64 {
    if declared && !same { return 1; }
    if !has_server && !has_hint { return 2; }
    0
}

// challengeScope.split(/\s+/).filter(Boolean).length
pub fn scope_words(text: &str) -> i64 {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut inside = false;
    for &c in b {
        if is_ws(c) { inside = false; } else { if !inside { n += 1; } inside = true; }
    }
    n as i64
}

// 207-222: 0 challenge scope, 1 declared scopes_supported, 2 none.
pub fn scope_source(challenge_words: i64, has_body: bool) -> i64 {
    if challenge_words > 0 { 0 } else if has_body { 1 } else { 2 }
}

// AUTHORIZE_RESERVED (42)
pub fn authorize_reserved(name: &str) -> bool {
    matches!(name, "response_type" | "client_id" | "redirect_uri" | "code_challenge" | "code_challenge_method" | "state" | "scope" | "resource")
}

// URLSearchParams.set on an already encoded `a=b&c=d` list: the first pair of that name takes the value, later ones go,
// a missing name is appended.
pub fn set_pair(q: &str, name: &str, value: &str) -> String {
    let b = q.as_bytes();
    let mut out = String::with_capacity(q.len() + name.len() + value.len() + 2);
    let mut seen = false;
    let mut i: usize = 0;
    while i < b.len() {
        let mut j = i;
        while j < b.len() && b[j] != b'&' { j += 1; }
        if j > i {
            let mut e = i;
            while e < j && b[e] != b'=' { e += 1; }
            if &b[i..e] == name.as_bytes() {
                if !seen {
                    seen = true;
                    if !out.is_empty() { out.push('&'); }
                    out.push_str(name); out.push('='); out.push_str(value);
                }
            } else {
                if !out.is_empty() { out.push('&'); }
                out.push_str(&q[i..j]);
            }
        }
        i = j + 1;
    }
    if !seen {
        if !out.is_empty() { out.push('&'); }
        out.push_str(name); out.push('='); out.push_str(value);
    }
    out
}

// authorizeUrl (254-269): the query of the authorization URL from encoded parts.
pub fn authorize_query(base: &str, client_id: &str, redirect_uri: &str, challenge: &str, state: &str,
                       has_scope: bool, scope: &str, resource: &str, extra: &str) -> String {
    let mut q = set_pair(base, "response_type", "code");
    q = set_pair(&q, "client_id", client_id);
    q = set_pair(&q, "redirect_uri", redirect_uri);
    q = set_pair(&q, "code_challenge", challenge);
    q = set_pair(&q, "code_challenge_method", "S256");
    q = set_pair(&q, "state", state);
    if has_scope { q = set_pair(&q, "scope", scope); }
    q = set_pair(&q, "resource", resource);
    let e = extra.as_bytes();
    let mut i: usize = 0;
    while i < e.len() {
        let mut j = i;
        while j < e.len() && e[j] != b'&' { j += 1; }
        let mut k = i;
        while k < j && e[k] != b'=' { k += 1; }
        if k < j && !authorize_reserved(&extra[i..k]) {
            q = set_pair(&q, &extra[i..k], &extra[k + 1..j]);
        }
        i = j + 1;
    }
    q
}
