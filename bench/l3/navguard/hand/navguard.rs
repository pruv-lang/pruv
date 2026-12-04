// LMAP-DX hand Rust (written first): Lair b64726c5 src/desktop/browser/nav-guard.ts (the pure half of `createNavGuard`),
// src/desktop/browser-origin-allow.ts `originAllowedIn` (with `ALL_SITES_ORIGIN` of src/shared/browser-origins.ts:60 as a
// fn) and src/desktop/browser/local-file.ts `isFileUrl`. The host parses the URL once (origin text + scheme code), answers
// the four deps callbacks as flags and applies the packed verdicts (README.md "Entries").
#![allow(dead_code)]

// tab bits (README.md "Entries"): 1 takeover, 2 human, 4 owner, 8 shared, 16 run, 32 userTurn
fn takeover(tab: i64) -> bool {
    tab & 1 != 0
}

fn human(tab: i64) -> bool {
    tab & 2 != 0
}

fn owner(tab: i64) -> bool {
    tab & 4 != 0
}

fn shared(tab: i64) -> bool {
    tab & 8 != 0
}

fn run(tab: i64) -> bool {
    tab & 16 != 0
}

fn user_turn(tab: i64) -> bool {
    tab & 32 != 0
}

// ALL_SITES_ORIGIN ('*', browser-origins.ts:60)
fn is_all_sites(o: &str) -> bool {
    let b = o.as_bytes();
    b.len() == 1 && b[0] == b'*'
}

// scheme codes of the host parse: -1 `new URL` threw, 0 other, 1 `http:`, 2 `https:`
fn is_http(scheme: i64) -> bool {
    scheme == 1 || scheme == 2
}

// kind codes: navigate 0, redirect 1, popup 2
pub fn kind_popup() -> i64 {
    2
}

// originAllowedIn: one walk answers both set lookups ('*' with an http(s) URL, or the origin itself)
pub fn origin_allowed_in(origins: &[String], origin: &str, scheme: i64) -> bool {
    if scheme < 0 {
        return false;
    }
    let mut k = 0;
    while k < origins.len() {
        if (is_all_sites(&origins[k]) && is_http(scheme)) || origins[k] == origin {
            return true;
        }
        k += 1;
    }
    false
}

// isFileUrl: /^file:/i
pub fn is_file_url(url: &str) -> bool {
    let b = url.as_bytes();
    b.len() >= 5 && b[0] | 32 == b'f' && b[1] | 32 == b'i' && b[2] | 32 == b'l' && b[3] | 32 == b'e' && b[4] == b':'
}

pub fn human_control(tab: i64) -> bool {
    takeover(tab) || human(tab)
}

pub fn restricted(tab: i64) -> bool {
    !human_control(tab) && (owner(tab) || (shared(tab) && run(tab)))
}

pub fn agent_uses(tab: i64) -> bool {
    owner(tab) || shared(tab)
}

pub fn agent_busy(tab: i64) -> bool {
    restricted(tab)
}

// `ownerSessionId ?? sharedSessionId` as a source: 0 none, 1 owner, 2 shared (KD-1)
fn sid_source(tab: i64) -> i64 {
    if owner(tab) {
        1
    } else if shared(tab) {
        2
    } else {
        0
    }
}

// sid_live: the host's hasLiveAttempt(sid), asked only when restricted and sid is set
pub fn find_blocked(tab: i64, sid_live: i64) -> bool {
    restricted(tab) && (sid_source(tab) == 0 || sid_live != 0)
}

// shared_live: the host's hasLiveAttempt(shared), asked only on the last line
pub fn human_downloads(tab: i64, shared_live: i64) -> bool {
    if human_control(tab) {
        return true;
    }
    if (!owner(tab) && !shared(tab)) || (!owner(tab) && user_turn(tab)) {
        return true;
    }
    !owner(tab) && shared_live == 0
}

// markOf: who (0 user, 1 agent) + 2 * sid source
pub fn mark_of(tab: i64) -> i64 {
    let who = if restricted(tab) { 1 } else { 0 };
    who + 2 * sid_source(tab)
}

// localFilePasses: a file URL inside the tab's folder (file_inside: the host's fileInside answer)
fn local_file_passes(url: &str, file_inside: i64) -> bool {
    is_file_url(url) && file_inside != 0
}

pub fn origin_allowed(tab_origins: &[String], is_local: i64, origin: &str, scheme: i64) -> bool {
    is_local != 0 || origin_allowed_in(tab_origins, origin, scheme)
}

// callAllows over project ∪ attempt: two walks, no merged set
pub fn call_allows(project: &[String], attempt: &[String], is_local: i64, origin: &str, scheme: i64) -> bool {
    is_local != 0 || origin_allowed_in(project, origin, scheme) || origin_allowed_in(attempt, origin, scheme)
}

pub fn navigation_passes(tab: i64, url: &str, is_web: i64, is_local: i64, file_inside: i64, tab_origins: &[String],
                         origin: &str, scheme: i64) -> bool {
    local_file_passes(url, file_inside)
        || (is_web != 0 && (!restricted(tab) || origin_allowed(tab_origins, is_local, origin, scheme)))
}

pub fn frame_passes(tab: i64, url: &str, is_web: i64, is_local: i64, file_inside: i64, tab_origins: &[String],
                    origin: &str, scheme: i64) -> bool {
    let owned = !human(tab) && (owner(tab) || (shared(tab) && run(tab)));
    local_file_passes(url, file_inside) || (is_web != 0 && (!owned || origin_allowed(tab_origins, is_local, origin, scheme)))
}

// the byte end of `url.slice(0, 200)`: UTF-16 units counted from UTF-8 lead bytes, cut at a char boundary (KD-2)
pub fn keep_end(url: &str) -> i64 {
    let b = url.as_bytes();
    let mut i = 0;
    let mut u = 0;
    while i < b.len() {
        if b[i] < 128 || b[i] >= 192 {
            let w = if b[i] >= 240 { 2 } else { 1 };
            if u + w > 200 {
                return i as i64;
            }
            u += w;
        }
        i += 1;
    }
    b.len() as i64
}

// navigationAllowed as a packed verdict `code + 4 * cut`: 0 refused (no record), 1 pass, 2 blocked (host sets
// lastBlock = { url, at: now }), 3 blocked and counted (host also bumps blocked and, with a run, pushes url[..cut])
pub fn navigation_allowed(tab: i64, url: &str, is_web: i64, is_local: i64, file_inside: i64, tab_origins: &[String],
                          origin: &str, scheme: i64, has_last: i64, last_url: &str, last_at: i64, now: i64) -> i64 {
    if is_web == 0 && !local_file_passes(url, file_inside) {
        return 0;
    }
    if navigation_passes(tab, url, is_web, is_local, file_inside, tab_origins, origin, scheme) {
        return 1;
    }
    if has_last == 0 || last_url != url || now - last_at > 500 {
        return 3 + 4 * keep_end(url);
    }
    2
}

// recordBlocked's view: 0 web, 1 web with canAllow, 2 file outside, 3 file popup (is_file: isFileUrl(url); sid_live: the
// host's `sid && hasLiveAttempt(sid)`; file_inside read only for a popup)
pub fn blocked_view(is_file: i64, kind: i64, file_inside: i64, sid_live: i64) -> i64 {
    if is_file != 0 {
        if kind == kind_popup() && file_inside != 0 {
            return 3;
        }
        return 2;
    }
    if sid_live != 0 {
        return 1;
    }
    0
}
