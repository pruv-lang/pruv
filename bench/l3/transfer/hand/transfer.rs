// LMAP-J hand Rust (written first): the link/feature/permission decision of desktop/transfer/settings-compare.ts and
// the last-focused page of desktop/targets/window-registry.ts (Lair 657ef63e). No Electron, no IO. root.pruv has the
// same structure (README.md has the structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helpers
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn includes(list: &[String], value: &str) -> bool {
    let mut i = 0;
    while i < list.len() {
        if same(&list[i], value) {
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
    if !present || !same(phase, "connected") {
        return Err(SettingsError::PeerOffline);
    }
    if !includes(features, "settings-compare") {
        return Err(SettingsError::PeerOutdated);
    }
    if !same(permission, "full") || participant {
        return Err(SettingsError::Denied);
    }
    Ok(())
}

/// `target(computer)`: this computer has no peer.
fn target_check(local: bool, present: bool, phase: &str, features: &[String], permission: &str, participant: bool) -> Result<(), SettingsError> {
    if local {
        return Err(SettingsError::PeerOffline);
    }
    peer_check(present, phase, features, permission, participant)
}

/// `peers()`: online and supported of one listed computer.
fn peer_listing(present: bool, phase: &str, features: &[String]) -> Listing {
    if !present || !same(phase, "connected") {
        return Listing::Offline;
    }
    if includes(features, "settings-compare") { Listing::Supported } else { Listing::Unsupported }
}

/// `errorResult(error)`: the app action code wins, then the settings error, then failed.
pub fn error_of(app_code: &str, settings_error: Option<SettingsError>) -> SettingsError {
    if same(app_code, "computer-disconnected") || same(app_code, "computer-not-found") {
        return SettingsError::PeerOffline;
    }
    if same(app_code, "computer-version-mismatch") {
        return SettingsError::PeerOutdated;
    }
    if same(app_code, "remote-denied") {
        return SettingsError::Denied;
    }
    match settings_error {
        Some(e) => e,
        None => SettingsError::Failed,
    }
}

// ---------------------------------------------------------------- desktop/targets/window-registry.ts
/// The fixed page context handed back by `add` (the target stays in the entry).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PageRef { pub page_id: i64, pub contents_id: i64 }

/// One registered page. `rank` is the `order` map value; the two destroyed flags are what Electron's `isDestroyed()`
/// reports for the page's contents and window (set by the host).
struct Entry { page_id: i64, contents_id: i64, target: String, window: i64, staged: bool, rank: i64, contents_dead: bool, window_dead: bool }

/// `entries` keeps the Map insertion order (a re-add goes to the end).
pub struct Registry { entries: Vec<Entry>, next_page_id: i64, sequence: i64 }

impl Registry {
    pub fn new() -> Registry {
        Registry { entries: Vec::new(), next_page_id: 0, sequence: 0 }
    }

    fn find(&self, contents_id: i64) -> i64 {
        let mut i = 0;
        while i < self.entries.len() {
            if self.entries[i].contents_id == contents_id {
                return i as i64;
            }
            i += 1;
        }
        -1
    }

    pub fn add(&mut self, window: i64, contents_id: i64, target: &str, staged: bool) -> PageRef {
        self.next_page_id += 1;
        let page_id = self.next_page_id;
        self.remove(contents_id);
        self.sequence += 1;
        let rank = self.sequence;
        self.entries.push(Entry { page_id, contents_id, target: target.to_string(), window, staged, rank, contents_dead: false, window_dead: false });
        PageRef { page_id, contents_id }
    }

    pub fn remove(&mut self, contents_id: i64) {
        let i = self.find(contents_id);
        if i >= 0 {
            self.entries.drain(i as usize..i as usize + 1);
        }
    }

    /// The window's `focus` event: each page registered on it (in registration order) moves to the front.
    pub fn focus(&mut self, window: i64) {
        let mut i = 0;
        while i < self.entries.len() {
            if self.entries[i].window == window {
                self.sequence += 1;
                self.entries[i].rank = self.sequence;
            }
            i += 1;
        }
    }

    pub fn destroy_contents(&mut self, contents_id: i64) {
        let i = self.find(contents_id);
        if i >= 0 {
            self.entries[i as usize].contents_dead = true;
        }
    }

    pub fn destroy_window(&mut self, window: i64) {
        let mut i = 0;
        while i < self.entries.len() {
            if self.entries[i].window == window {
                self.entries[i].window_dead = true;
            }
            i += 1;
        }
    }

    pub fn is_live(&self, ctx: PageRef) -> bool {
        let i = self.find(ctx.contents_id);
        i >= 0 && self.entries[i as usize].page_id == ctx.page_id && !self.entries[i as usize].contents_dead
    }

    pub fn activate(&mut self, ctx: PageRef, replacing: Option<PageRef>) -> bool {
        let i = self.find(ctx.contents_id);
        if i < 0 || !self.entries[i as usize].staged || !self.is_live(ctx) {
            return false;
        }
        let mut rank: Option<i64> = None;
        if let Some(r) = replacing {
            let j = self.find(r.contents_id);
            if j >= 0 {
                rank = Some(self.entries[j as usize].rank);
                if self.entries[j as usize].page_id == r.page_id {
                    self.remove(r.contents_id);
                }
            }
        }
        let k = self.find(ctx.contents_id);
        if k >= 0 {
            self.entries[k as usize].staged = false;
            if let Some(v) = rank {
                self.entries[k as usize].rank = v;
            }
        }
        true
    }

    /// `lastFocused(targetId?)`: the highest rank among live, non-staged pages (of that target); first wins a tie.
    pub fn last_focused(&self, has_target: bool, target: &str) -> Option<i64> {
        let mut best: Option<i64> = None;
        let mut best_rank: i64 = -1;
        let mut i = 0;
        while i < self.entries.len() {
            let e = &self.entries[i];
            let wanted = !has_target || same(&e.target, target);
            if wanted && !e.staged && !e.contents_dead && !e.window_dead && e.rank > best_rank {
                best = Some(e.page_id);
                best_rank = e.rank;
            }
            i += 1;
        }
        best
    }
}

// ---------------------------------------------------------------- test drivers (harness only)
// Vec<String> inputs (LG-13 open): the host passes one joined str plus end offsets (LMAP-E form).
fn list_of(joined: &str, ends: &[i64]) -> Option<Vec<String>> {
    let mut list: Vec<String> = Vec::with_capacity(ends.len());
    let mut a: i64 = 0;
    let mut k = 0;
    while k < ends.len() {
        let b = ends[k];
        if b < a || b > joined.len() as i64 || !joined.is_char_boundary(b as usize) {
            return None;
        }
        list.push(joined[a as usize..b as usize].to_string());
        a = b;
        k += 1;
    }
    Some(list)
}

fn error_code(r: Result<(), SettingsError>) -> i64 {
    match r {
        Ok(()) => 0,
        Err(SettingsError::PeerOffline) => 1,
        Err(SettingsError::PeerOutdated) => 2,
        Err(SettingsError::Denied) => 3,
        Err(SettingsError::Failed) => 4,
    }
}

/// -1 bad ends; else target*100 + usable*10 + listing (target: 0 ok, 1 peer-offline, 2 peer-outdated, 3 denied;
/// usable 0/1; listing 0 offline, 1 unsupported, 2 supported).
pub fn peer_test(local: bool, present: bool, phase: &str, joined: &str, ends: &[i64], permission: &str, participant: bool) -> i64 {
    match list_of(joined, ends) {
        Some(features) => {
            let t = error_code(target_check(local, present, phase, &features, permission, participant));
            let usable = if peer_check(present, phase, &features, permission, participant).is_ok() { 1 } else { 0 };
            let listing = match peer_listing(present, phase, &features) {
                Listing::Offline => 0,
                Listing::Unsupported => 1,
                Listing::Supported => 2,
            };
            t * 100 + usable * 10 + listing
        }
        None => -1,
    }
}

/// One registry session. op 0 add(a window, b contents, c staged), 1 remove(b), 2 focus(a), 3 activate(ctx a/b,
/// replacing c/d, none when c < 0), 4 destroy contents b, 5 destroy window a, 6 lastFocused (target when c == 1).
/// The string of event k is joined[ends[k-1]..ends[k]]. out[k]: add page id, activate 0/1, lastFocused page id or 0.
/// -1 bad ends or lengths, else the event count.
pub fn registry_session_test(op: &[i64], a: &[i64], b: &[i64], c: &[i64], d: &[i64], joined: &str, ends: &[i64], out: &mut [i64]) -> i64 {
    let mut reg = Registry::new();
    let mut s: i64 = 0;
    let mut k = 0;
    while k < op.len() {
        let e = ends[k];
        if e < s || e > joined.len() as i64 || !joined.is_char_boundary(e as usize) {
            return -1;
        }
        let text = &joined[s as usize..e as usize];
        let mut v: i64 = 0;
        if op[k] == 0 {
            v = reg.add(a[k], b[k], text, c[k] == 1).page_id;
        } else if op[k] == 1 {
            reg.remove(b[k]);
        } else if op[k] == 2 {
            reg.focus(a[k]);
        } else if op[k] == 3 {
            let replacing = if c[k] >= 0 { Some(PageRef { page_id: c[k], contents_id: d[k] }) } else { None };
            if reg.activate(PageRef { page_id: a[k], contents_id: b[k] }, replacing) { v = 1; }
        } else if op[k] == 4 {
            reg.destroy_contents(b[k]);
        } else if op[k] == 5 {
            reg.destroy_window(a[k]);
        } else if op[k] == 6 {
            if let Some(p) = reg.last_focused(c[k] == 1, text) { v = p; }
        }
        out[k] = v;
        s = e;
        k += 1;
    }
    op.len() as i64
}
