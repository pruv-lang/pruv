// LMAP-ACN hand Rust: MCP OAuth discovery rules, URL checks and authorize query assembly.
// src/backend/mcp-oauth.ts at Lair dc75b4738. Walks bytes as u8 / usize (LMAPHE-S1).
// `hinted` and `scope` are `&Option<String>` as on the Pruv entries.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access { Allowed, Insecure }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaVerdict { Ok, IssuerMismatch, NoPkce, NoMetadata, Insecure }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoverVerdict { Ok, ResourceDiffers, NoIssuer }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeSource { Challenge, Declared, Absent }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub start: usize, pub end: usize }

#[derive(Clone, Debug)]
pub struct Extra { pub name: String, pub value: String }

// Length of `s` without its trailing `/` run.
fn trim_slashes(s: &str) -> usize {
    let b = s.as_bytes();
    let mut end = b.len();
    while end > 0 && b[end - 1] == b'/' { end -= 1; }
    end
}

// canonicalResource (53-58): hash dropped, `/` becomes empty, trailing `/` runs stripped.
pub fn canonical_resource(proto: &str, host: &str, pathname: &str, search: &str) -> String {
    let mut end = 0;
    if pathname != "/" { end = trim_slashes(pathname); }
    let mut out = String::with_capacity(proto.len() + host.len() + end + search.len() + 2);
    out.push_str(proto);
    out.push_str("//");
    out.push_str(host);
    out.push_str(&pathname[..end]);
    out.push_str(search);
    out
}

// isLoopbackHttp (60-63) on host-parsed facts; LOOPBACK_HOSTS (43).
pub fn is_loopback_http(http: bool, host: &str) -> bool {
    http && (host == "127.0.0.1" || host == "localhost" || host == "[::1]")
}

// checkSecure (66-73).
pub fn secure_access(parse_ok: bool, https: bool, mcp_loopback: bool, target_loopback: bool, same_host: bool) -> Access {
    if parse_ok && (https || (mcp_loopback && target_loopback && same_host)) { return Access::Allowed; }
    Access::Insecure
}

// checkEndpoint (76-80).
pub fn endpoint_access(parse_ok: bool, https: bool, loopback: bool) -> Access {
    if parse_ok && (https || loopback) { return Access::Allowed; }
    Access::Insecure
}

fn is_ws(c: u8) -> bool { (c >= 9 && c <= 13) || c == 32 }

fn fold(c: u8) -> u8 {
    if c >= 65 && c <= 90 { return c + 32; }
    c
}

// challengeParam (128-131): span of the value inside `header`; an empty quoted value is none.
pub fn challenge_param(header: &str, name: &str) -> Option<Span> {
    let h = header.as_bytes();
    let nm = name.as_bytes();
    let n = h.len();
    let m = nm.len();
    let mut s: usize = 0;
    while s + m + 2 <= n {
        if s == 0 || is_ws(h[s - 1]) || h[s - 1] == b',' {
            let mut k = 0;
            while k < m && fold(h[s + k]) == fold(nm[k]) { k += 1; }
            if k == m {
                let mut p = s + m;
                while p < n && is_ws(h[p]) { p += 1; }
                if p < n && h[p] == b'=' {
                    p += 1;
                    while p < n && is_ws(h[p]) { p += 1; }
                    if p < n && h[p] == b'"' {
                        let mut j = p + 1;
                        while j < n && h[j] != b'"' { j += 1; }
                        if j < n {
                            if j == p + 1 { return None; }
                            return Some(Span { start: p + 1, end: j });
                        }
                    } else {
                        let mut r = p;
                        while r < n && !(is_ws(h[r]) || h[r] == b',' || h[r] == b'"') { r += 1; }
                        if r > p { return Some(Span { start: p, end: r }); }
                    }
                }
            }
        }
        s += 1;
    }
    None
}

// protectedResource (139-146): the URLs to try, in order.
pub fn protected_urls(origin: &str, pathname: &str, hinted: &Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match hinted {
        Some(h) => {
            let mut u = String::with_capacity(h.len());
            u.push_str(h);
            out.push(u);
            return out;
        }
        None => {}
    }
    let mut path_len = pathname.len();
    if pathname == "/" { path_len = 0; }
    let mut a = String::with_capacity(origin.len() + path_len + 37);
    a.push_str(origin);
    a.push_str("/.well-known/oauth-protected-resource");
    if path_len > 0 { a.push_str(pathname); }
    out.push(a);
    if path_len > 0 {
        let mut b = String::with_capacity(origin.len() + 37);
        b.push_str(origin);
        b.push_str("/.well-known/oauth-protected-resource");
        out.push(b);
    }
    out
}

// authServerMeta (155-162): the URLs to try, in order.
pub fn auth_meta_urls(origin: &str, pathname: &str) -> Vec<String> {
    let mut end = 0;
    if pathname != "/" { end = trim_slashes(pathname); }
    let mut out: Vec<String> = Vec::new();
    let mut a = String::with_capacity(origin.len() + end + 39);
    a.push_str(origin);
    a.push_str("/.well-known/oauth-authorization-server");
    a.push_str(&pathname[..end]);
    out.push(a);
    let mut b = String::with_capacity(origin.len() + end + 33);
    b.push_str(origin);
    b.push_str("/.well-known/openid-configuration");
    b.push_str(&pathname[..end]);
    out.push(b);
    if end > 0 {
        let mut c = String::with_capacity(origin.len() + end + 33);
        c.push_str(origin);
        c.push_str(&pathname[..end]);
        c.push_str("/.well-known/openid-configuration");
        out.push(c);
    }
    out
}

// 167: issuers are equal after stripping trailing `/` runs.
pub fn issuer_same(a: &str, b: &str) -> bool {
    let ea = trim_slashes(a);
    let eb = trim_slashes(b);
    if ea != eb { return false; }
    let (x, y) = (&a.as_bytes()[..ea], &b.as_bytes()[..eb]);
    let mut i = 0;
    while i < ea {
        if x[i] != y[i] { return false; }
        i += 1;
    }
    true
}

// 167-178.
pub fn meta_verdict(issuer_ok: bool, pkce: bool, has_auth: bool, has_token: bool, auth_ok: bool, token_ok: bool,
                    has_reg: bool, reg_ok: bool, has_rev: bool, rev_ok: bool) -> MetaVerdict {
    if !issuer_ok { return MetaVerdict::IssuerMismatch; }
    if !pkce { return MetaVerdict::NoPkce; }
    if !has_auth || !has_token { return MetaVerdict::NoMetadata; }
    if !auth_ok || !token_ok { return MetaVerdict::Insecure; }
    if has_reg && !reg_ok { return MetaVerdict::Insecure; }
    if has_rev && !rev_ok { return MetaVerdict::Insecure; }
    MetaVerdict::Ok
}

// 191-226.
pub fn discover_verdict(declared: bool, same: bool, has_server: bool, has_hint: bool) -> DiscoverVerdict {
    if declared && !same { return DiscoverVerdict::ResourceDiffers; }
    if !has_server && !has_hint { return DiscoverVerdict::NoIssuer; }
    DiscoverVerdict::Ok
}

// challengeScope.split(/\s+/).filter(Boolean).length
pub fn scope_words(text: &str) -> usize {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut inside = false;
    let mut i = 0;
    while i < b.len() {
        if is_ws(b[i]) {
            inside = false;
        } else {
            if !inside { n += 1; }
            inside = true;
        }
        i += 1;
    }
    n
}

// 207-222.
pub fn scope_source(challenge_words: usize, has_body: bool) -> ScopeSource {
    if challenge_words > 0 { return ScopeSource::Challenge; }
    if has_body { return ScopeSource::Declared; }
    ScopeSource::Absent
}

// AUTHORIZE_RESERVED (42)
pub fn authorize_reserved(name: &str) -> bool {
    name == "response_type" || name == "client_id" || name == "redirect_uri"
        || name == "code_challenge" || name == "code_challenge_method" || name == "state"
        || name == "scope" || name == "resource"
}

// URLSearchParams.set on an already encoded `a=b&c=d` list: the first pair of that name takes the value, later ones go,
// a missing name is appended.
pub fn set_pair(q: &str, name: &str, value: &str) -> String {
    let b = q.as_bytes();
    let nm = name.as_bytes();
    let mut out = String::with_capacity(q.len() + name.len() + value.len() + 2);
    let mut seen = false;
    let mut i: usize = 0;
    while i < b.len() {
        let mut j = i;
        while j < b.len() && b[j] != b'&' { j += 1; }
        if j > i {
            let mut e = i;
            while e < j && b[e] != b'=' { e += 1; }
            let mut same = e - i == nm.len();
            let mut k = 0;
            while same && k < nm.len() {
                if b[i + k] != nm[k] { same = false; }
                k += 1;
            }
            if same {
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
// An extra whose name or value is over 100000 bytes is skipped, as in the Pruv port (LMAPACN-G1).
pub fn authorize_query(base: &str, client_id: &str, redirect_uri: &str, challenge: &str, state: &str,
                       scope: &Option<String>, resource: &str, extras: &[Extra]) -> String {
    let mut q = set_pair(base, "response_type", "code");
    q = set_pair(&q, "client_id", client_id);
    q = set_pair(&q, "redirect_uri", redirect_uri);
    q = set_pair(&q, "code_challenge", challenge);
    q = set_pair(&q, "code_challenge_method", "S256");
    q = set_pair(&q, "state", state);
    match scope {
        Some(sc) => {
            q = set_pair(&q, "scope", sc);
        }
        None => {}
    }
    q = set_pair(&q, "resource", resource);
    let mut i = 0;
    while i < extras.len() {
        let e = &extras[i];
        let n = e.name.as_str();
        let v = e.value.as_str();
        if n.len() <= 100000 && v.len() <= 100000 && !authorize_reserved(n) {
            q = set_pair(&q, n, v);
        }
        i += 1;
    }
    q
}
