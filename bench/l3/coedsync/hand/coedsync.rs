// LMAP-VR hand Rust: the history window of `commit` (:516-528), `replacement` (:531-543), the `recheck` decision
// (:720-736) and the `sweep` idle filter (:771) of Lair edf5b7659 src/backend/coedit.ts. Host keeps: CodeMirror
// ChangeSet (toJSON / apply / ChangeSet.of), the history array, buf.doc.toString(), Date.now, deps.scope answers
// (awaited per peer), deps.emit, the peers Map writes, deliverPeers, settle, timers.

/// shared/comments-types.ts:14
pub const COEDIT_HISTORY_MAX: usize = 2000;
/// shared/comments-types.ts:17
pub const COEDIT_PEER_TIMEOUT_MS: i64 = 45_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Window { pub version: usize, pub drop: usize, pub history_base: usize }

/// `commit` after `history.push`: the new version, how many updates to drop from the front, the new base.
pub fn window(history_len: usize, version: usize, history_base: usize) -> Window {
    let drop = if history_len > COEDIT_HISTORY_MAX { history_len - COEDIT_HISTORY_MAX } else { 0 };
    Window { version: version + 1, drop, history_base: history_base + drop }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change { pub from: usize, pub to: usize, pub insert: String }

/// A UTF-8 continuation byte (not the first byte of a character).
fn tail(b: u8) -> bool { b >= 0x80 && b < 0xC0 }

/// The middle replacement turning `old` into `next`. Positions are UTF-16 units, as CodeMirror counts them.
pub fn replacement(old: &str, next: &str) -> Option<Change> {
    if old == next { return None; }
    let (a, b) = (old.as_bytes(), next.as_bytes());
    let limit = a.len().min(b.len());
    let mut pre = 0usize;
    while pre < limit && a[pre] == b[pre] { pre += 1; }
    // Back to a character start (the same byte position starts a character in both texts): the TS prefix-- for a
    // split surrogate pair.
    while pre > 0 && (pre < a.len() && tail(a[pre]) || pre < b.len() && tail(b[pre])) { pre -= 1; }
    // TS bounds the suffix with the prefix before that step back: when both first differing characters are outside
    // the BMP with the same high surrogate, the suffix may not reach into that character either.
    let half = pre + 3 < a.len() && pre + 3 < b.len() && a[pre] >= 0xF0 && b[pre] >= 0xF0
        && a[pre] == b[pre] && a[pre + 1] == b[pre + 1] && a[pre + 2] >> 4 == b[pre + 2] >> 4;
    let floor = if half { pre + 4 } else { pre };
    let room = (a.len() - floor).min(b.len() - floor);
    let mut suf = 0usize;
    while suf < room && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] { suf += 1; }
    while suf > 0 && (tail(a[a.len() - suf]) || tail(b[b.len() - suf])) { suf -= 1; }
    let end = a.len() - suf;
    let from = units(&old[..pre]);
    let to = from + units(&old[pre..end]);
    Some(Change { from, to, insert: next[pre..b.len() - suf].to_string() })
}

fn units(s: &str) -> usize {
    let mut n = 0usize;
    for c in s.chars() { n += c.len_utf16(); }
    n
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Owner, Participant }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Owner, Editor, Viewer }
/// The host's `scopeRole` answer for one participant: no role (out of scope), stale (generation moved twice), or a role.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer { Gone, Stale, Has(Role) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Peer { pub kind: Kind, pub role: Role, pub answer: Answer }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RoleSet { pub at: usize, pub role: Role }
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Recheck { pub removed: Vec<usize>, pub role_set: Vec<RoleSet>, pub stale: Vec<usize>, pub changed: usize }

/// Which peers leave (each gets one `closed`), which change role, which are stale for this delivery; in map order.
pub fn recheck(peers: &[Peer]) -> Recheck {
    let mut out = Recheck::default();
    for (i, p) in peers.iter().enumerate() {
        if p.kind != Kind::Participant { continue; }
        match p.answer {
            Answer::Stale => out.stale.push(i),
            Answer::Gone => { out.removed.push(i); out.changed += 1; }
            Answer::Has(role) => if p.role != role { out.role_set.push(RoleSet { at: i, role }); out.changed += 1; },
        }
    }
    out
}

/// Peers silent for longer than the timeout, in map order.
pub fn sweep(last_seen: &[i64], now: i64) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, &last) in last_seen.iter().enumerate() {
        if last < now - COEDIT_PEER_TIMEOUT_MS { out.push(i); }
    }
    out
}
