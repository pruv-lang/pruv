// LMAP-J / LMAP-AAE hand Rust (written first): the link/feature/permission decision of
// desktop/transfer/settings-compare.ts and the last-focused page of desktop/targets/window-registry.ts (Lair
// dc75b4738). No Electron, no IO. root.pruv has the same structure (README.md has the structure notes).
#![allow(dead_code)]

// ---------------------------------------------------------------- list helper
fn includes(list: &[String], value: &str) -> bool {
    let mut i = 0;
    while i < list.len() {
        if list[i] == value {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- desktop/transfer/settings-compare.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsError { PeerOffline, PeerOutdated, Denied, Failed }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Listing { Offline, Unsupported, Supported }

/// `peer(hostId)`: the connection (`present`), its phase, host features, permission and participant flag.
fn peer_check(present: bool, phase: &str, features: &[String], permission: &str, participant: bool) -> Result<(), SettingsError> {
    if !present || phase != "connected" {
        return Err(SettingsError::PeerOffline);
    }
    if !includes(features, "settings-compare") {
        return Err(SettingsError::PeerOutdated);
    }
    if permission != "full" || participant {
        return Err(SettingsError::Denied);
    }
    Ok(())
}

/// `target(computer)`: this computer has no peer.
pub fn target_check(local: bool, present: bool, phase: &str, features: &[String], permission: &str, participant: bool) -> Result<(), SettingsError> {
    if local {
        return Err(SettingsError::PeerOffline);
    }
    peer_check(present, phase, features, permission, participant)
}

/// `peers()`: online and supported of one listed computer.
pub fn peer_listing(present: bool, phase: &str, features: &[String]) -> Listing {
    if !present || phase != "connected" {
        return Listing::Offline;
    }
    if includes(features, "settings-compare") { Listing::Supported } else { Listing::Unsupported }
}

/// `errorResult(error)`: the app action code wins, then the settings error, then failed.
pub fn error_of(app_code: &str, settings_error: Option<SettingsError>) -> SettingsError {
    if app_code == "computer-disconnected" || app_code == "computer-not-found" {
        return SettingsError::PeerOffline;
    }
    if app_code == "computer-version-mismatch" {
        return SettingsError::PeerOutdated;
    }
    if app_code == "remote-denied" {
        return SettingsError::Denied;
    }
    match settings_error {
        Some(e) => e,
        None => SettingsError::Failed,
    }
}

// ---------------------------------------------------------------- desktop/targets/window-registry.ts
/// The fixed page context handed back by `add` (`PageContext` without the target, which stays in the entry).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PageRef { pub page_id: u64, pub contents_id: u64 }

/// One registered page. `rank` is the `order` map value; the two destroyed flags are what Electron's `isDestroyed()`
/// reports for the page's contents and window (set by the host).
struct Entry { page_id: u64, contents_id: u64, target: String, window: u64, staged: bool, rank: u64, contents_dead: bool, window_dead: bool }

/// `entries` keeps the Map insertion order (a re-add goes to the end).
struct Registry { entries: Vec<Entry>, next_page_id: u64, sequence: u64 }

impl Registry {
    fn new() -> Registry {
        Registry { entries: Vec::new(), next_page_id: 0, sequence: 0 }
    }

    fn find(&self, contents_id: u64) -> Option<usize> {
        let mut i = 0;
        while i < self.entries.len() {
            if self.entries[i].contents_id == contents_id {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn remove(&mut self, contents_id: u64) {
        if let Some(i) = self.find(contents_id) {
            self.entries.drain(i..i + 1);
        }
    }

    fn add(&mut self, window: u64, contents_id: u64, target: &str, staged: bool) -> u64 {
        self.next_page_id += 1;
        let page_id = self.next_page_id;
        self.remove(contents_id);
        self.sequence += 1;
        let rank = self.sequence;
        self.entries.push(Entry { page_id, contents_id, target: target.to_string(), window, staged, rank, contents_dead: false, window_dead: false });
        page_id
    }

    /// The window's `focus` event: each page registered on it (in registration order) moves to the front.
    fn focus(&mut self, window: u64) {
        let mut i = 0;
        while i < self.entries.len() {
            if self.entries[i].window == window {
                self.sequence += 1;
                self.entries[i].rank = self.sequence;
            }
            i += 1;
        }
    }

    fn destroy_contents(&mut self, contents_id: u64) {
        if let Some(i) = self.find(contents_id) {
            self.entries[i].contents_dead = true;
        }
    }

    fn destroy_window(&mut self, window: u64) {
        let mut i = 0;
        while i < self.entries.len() {
            if self.entries[i].window == window {
                self.entries[i].window_dead = true;
            }
            i += 1;
        }
    }

    fn is_live(&self, ctx: PageRef) -> bool {
        match self.find(ctx.contents_id) {
            Some(i) => self.entries[i].page_id == ctx.page_id && !self.entries[i].contents_dead,
            None => false,
        }
    }

    fn activate(&mut self, ctx: PageRef, replacing: Option<PageRef>) -> bool {
        let staged = match self.find(ctx.contents_id) {
            Some(i) => self.entries[i].staged,
            None => false,
        };
        if !staged || !self.is_live(ctx) {
            return false;
        }
        let mut rank: Option<u64> = None;
        if let Some(r) = replacing {
            if let Some(j) = self.find(r.contents_id) {
                rank = Some(self.entries[j].rank);
                if self.entries[j].page_id == r.page_id {
                    self.remove(r.contents_id);
                }
            }
        }
        if let Some(k) = self.find(ctx.contents_id) {
            self.entries[k].staged = false;
            if let Some(v) = rank {
                self.entries[k].rank = v;
            }
        }
        true
    }

    /// `lastFocused(targetId?)`: the highest rank among live, non-staged pages (of that target); first wins a tie.
    /// Ranks start at 1.
    fn last_focused(&self, target: Option<&str>) -> Option<u64> {
        let mut best: Option<u64> = None;
        let mut best_rank: u64 = 0;
        let mut i = 0;
        while i < self.entries.len() {
            let e = &self.entries[i];
            let wanted = match target {
                Some(t) => e.target == t,
                None => true,
            };
            if wanted && !e.staged && !e.contents_dead && !e.window_dead && e.rank > best_rank {
                best = Some(e.page_id);
                best_rank = e.rank;
            }
            i += 1;
        }
        best
    }
}

// ---------------------------------------------------------------- one registry session
/// `LastFocused` is `lastFocused()`, `LastFocusedOf` is `lastFocused(targetId)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op { Add, AddStaged, Focus, DestroyContents, DestroyWindow, Remove, IsLive, Activate, LastFocused, LastFocusedOf }

/// One call or Electron event: `page` and `contents` are the context of `IsLive` / `Activate`.
pub struct Event { pub op: Op, pub window: u64, pub contents: u64, pub page: u64, pub target: String, pub replacing: Option<PageRef> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply { Added(u64), Flag(bool), Last(u64), NoPage, Unit }

fn last_reply(found: Option<u64>) -> Reply {
    match found {
        Some(p) => Reply::Last(p),
        None => Reply::NoPage,
    }
}

pub fn registry_session(events: &[Event]) -> Vec<Reply> {
    let mut reg = Registry::new();
    let mut out: Vec<Reply> = Vec::with_capacity(events.len());
    let mut j = 0;
    while j < events.len() {
        let e = &events[j];
        let mut reply = Reply::Unit;
        match e.op {
            Op::Add => reply = Reply::Added(reg.add(e.window, e.contents, &e.target, false)),
            Op::AddStaged => reply = Reply::Added(reg.add(e.window, e.contents, &e.target, true)),
            Op::Focus => reg.focus(e.window),
            Op::DestroyContents => reg.destroy_contents(e.contents),
            Op::DestroyWindow => reg.destroy_window(e.window),
            Op::Remove => reg.remove(e.contents),
            Op::IsLive => reply = Reply::Flag(reg.is_live(PageRef { page_id: e.page, contents_id: e.contents })),
            Op::Activate => reply = Reply::Flag(reg.activate(PageRef { page_id: e.page, contents_id: e.contents }, e.replacing)),
            Op::LastFocused => reply = last_reply(reg.last_focused(None)),
            Op::LastFocusedOf => reply = last_reply(reg.last_focused(Some(&e.target))),
        }
        out.push(reply);
        j += 1;
    }
    out
}
