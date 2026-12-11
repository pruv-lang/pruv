// LMAP-AEA hand Rust: Lair fc7754176.
// src/desktop/browser/nav-guard.ts:34-138, src/desktop/browser-origin-allow.ts:5-9,
// src/desktop/browser/local-file.ts:7. Host parsing, callback answers and state writes stay in the harness.
#![allow(dead_code)]

#[derive(Clone, Copy)]
pub struct GuardTab {
    pub takeover: bool,
    pub human: bool,
    pub owner: bool,
    pub shared: bool,
    pub run: bool,
    pub user_turn: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    Navigate,
    Redirect,
    Popup,
}

pub enum SidSource {
    Owner,
    Shared,
}

pub enum Who {
    User,
    Agent,
}

pub struct Mark {
    pub who: Who,
    pub sid: Option<SidSource>,
}

pub struct LastBlock {
    pub url: String,
    pub at: i64,
}

pub enum Verdict {
    Refused,
    Pass,
    Blocked,
    Counted,
}

pub enum BlockedView {
    Web,
    WebCanAllow,
    FileOutside,
    FilePopup,
}

pub fn origin_allowed_in(origins: &[String], origin: &Option<String>) -> bool {
    match origin {
        Some(o) => {
            let n = origins.len();
            let mut k = 0;
            while k < n {
                if origins[k] == *o {
                    return true;
                }
                k += 1;
            }
            return false;
        }
        None => return false,
    }
}

pub fn is_file_url(url: &str) -> bool {
    let b = url.as_bytes();
    return b.len() >= 5 && b[0] | 32 == b'f' && b[1] | 32 == b'i'
        && b[2] | 32 == b'l' && b[3] | 32 == b'e' && b[4] == b':';
}

pub fn human_control(tab: GuardTab) -> bool {
    return tab.takeover || tab.human;
}

pub fn restricted(tab: GuardTab) -> bool {
    return !human_control(tab) && (tab.owner || (tab.shared && tab.run));
}

pub fn agent_uses(tab: GuardTab) -> bool {
    return tab.owner || tab.shared;
}

pub fn agent_busy(tab: GuardTab) -> bool {
    return restricted(tab);
}

fn sid_source(tab: GuardTab) -> Option<SidSource> {
    if tab.owner {
        return Some(SidSource::Owner);
    }
    if tab.shared {
        return Some(SidSource::Shared);
    }
    return None;
}

pub fn find_blocked(tab: GuardTab, sid_live: bool) -> bool {
    let missing = match sid_source(tab) { None => true, Some(_) => false };
    return restricted(tab) && (missing || sid_live);
}

pub fn human_downloads(tab: GuardTab, shared_live: bool) -> bool {
    if human_control(tab) {
        return true;
    }
    if (!tab.owner && !tab.shared) || (!tab.owner && tab.user_turn) {
        return true;
    }
    return !tab.owner && !shared_live;
}

pub fn mark_of(tab: GuardTab) -> Mark {
    let mut who = Who::User;
    if restricted(tab) {
        who = Who::Agent;
    }
    return Mark { who, sid: sid_source(tab) };
}

fn local_file_passes(url: &str, file_inside: bool) -> bool {
    return is_file_url(url) && file_inside;
}

fn web_auto_approved(auto: bool, is_web: bool) -> bool {
    return auto && is_web;
}

pub fn origin_allowed(
    tab_origins: &[String], auto: bool, is_local: bool, is_web: bool, origin: &Option<String>,
) -> bool {
    return is_local || web_auto_approved(auto, is_web) || origin_allowed_in(tab_origins, origin);
}

pub fn call_allows(
    project: &[String], attempt: &[String], auto: bool, is_local: bool, is_web: bool, origin: &Option<String>,
) -> bool {
    return is_local || web_auto_approved(auto, is_web)
        || origin_allowed_in(project, origin) || origin_allowed_in(attempt, origin);
}

pub fn navigation_passes(
    tab: GuardTab, url: &str, is_web: bool, is_local: bool, file_inside: bool,
    tab_origins: &[String], auto: bool, origin: &Option<String>,
) -> bool {
    return local_file_passes(url, file_inside)
        || (is_web && (!restricted(tab) || origin_allowed(tab_origins, auto, is_local, is_web, origin)));
}

pub fn frame_passes(
    tab: GuardTab, url: &str, is_web: bool, is_local: bool, file_inside: bool,
    tab_origins: &[String], auto: bool, origin: &Option<String>,
) -> bool {
    let owned = !tab.human && (tab.owner || (tab.shared && tab.run));
    return local_file_passes(url, file_inside)
        || (is_web && (!owned || origin_allowed(tab_origins, auto, is_local, is_web, origin)));
}

pub fn keep_end(url: &str) -> usize {
    let bytes = url.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let mut units = 0;
    while i < n {
        if bytes[i] < 128 || bytes[i] >= 192 {
            let mut width = 1;
            if bytes[i] >= 240 {
                width = 2;
            }
            if units + width > 200 {
                return i;
            }
            units += width;
        }
        i += 1;
    }
    return n;
}

pub fn navigation_allowed(
    tab: GuardTab, url: &str, is_web: bool, is_local: bool, file_inside: bool,
    tab_origins: &[String], auto: bool, origin: &Option<String>, last: &Option<LastBlock>, now: i64,
) -> Verdict {
    if !is_web && !local_file_passes(url, file_inside) {
        return Verdict::Refused;
    }
    if navigation_passes(tab, url, is_web, is_local, file_inside, tab_origins, auto, origin) {
        return Verdict::Pass;
    }
    match last {
        Some(block) => {
            if block.url != url || now - 500 > block.at {
                return Verdict::Counted;
            }
            return Verdict::Blocked;
        }
        None => return Verdict::Counted,
    }
}

pub fn blocked_view(is_file: bool, kind: MoveKind, file_inside: bool, sid_live: bool) -> BlockedView {
    if is_file {
        let popup = match kind {
            MoveKind::Navigate => false,
            MoveKind::Redirect => false,
            MoveKind::Popup => true,
        };
        if popup && file_inside {
            return BlockedView::FilePopup;
        }
        return BlockedView::FileOutside;
    }
    if sid_live {
        return BlockedView::WebCanAllow;
    }
    return BlockedView::Web;
}
