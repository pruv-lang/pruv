// LMAP-UT hand Rust: Lair f332d96f1 src/backend/sync-engine.ts, the pure picks of the pull side: `remoteItem` checks (585-594),
// `consider` (596-647: skip / defer / apply / join / remote-or-local win and the version-vector bump and merge), `makeCopy` text
// picks (657-670), the `applyRemote` setting key check (696), the `firstPull` reconcile end (742), `needsCopy` (752-764) and the
// `hydrateSession` field picks (158-186, 196-226). Version vectors are `Vec<Ver>` in the JS object key order (a key keeps its
// place when its value changes; new keys go last); device ids are never integer-like. Counters are safe integers (0..2^53-1).
// Text compares of `remoteUpdated > updatedAt` / `hash > hash` use byte order (equal to UTF-16 order for ASCII timestamps / hex).

use std::collections::{HashMap, HashSet};

pub struct Ver { pub device: String, pub n: u64 }
pub struct Local { pub present: bool, pub deleted: bool, pub hash: Option<String>, pub updated: Option<String> }
pub enum Step { Ignore, Skipped, Deferred, ApplyRemote, Join, RemoteWins, LocalWins }
// `vv`: the version to store (apply / join / the merged one of a win). `loser_vv`: only for a session that diverged.
pub struct Plan { pub step: Step, pub vv: Vec<Ver>, pub loser_vv: Vec<Ver> }
pub enum CopyWhy { Diverged, DeletedElsewhere }
pub struct TurnText { pub id: String, pub prompt: Option<String>, pub reply: Option<String> }
pub enum TitleKey { Named, Unnamed }
pub struct CompactionKeep { pub account: bool, pub thread_id: bool, pub documents: bool }
pub struct BranchKeep { pub start_op: bool, pub compare: bool }
pub struct Exec { pub project_path: String, pub approval_policy: String, pub sandbox: String }

fn own(t: &str) -> String { t.to_string() }

// guarded append, as in root.pruv
fn add(mut out: String, t: &str) -> String { out.push_str(t); out }

// `a === b` of two optional texts (None = undefined)
fn opt_same(a: &Option<String>, b: &Option<String>) -> bool { a == b }

// `o === t` of an optional text and a text
fn opt_is(o: &Option<String>, t: &str) -> bool { o.as_deref() == Some(t) }

// `(o ?? '') === t`
fn or_empty_is(o: &Option<String>, t: &str) -> bool { o.as_deref().unwrap_or("") == t }

// byte order of `t` against `o ?? ''`
fn cmp_or_empty(t: &str, o: &Option<String>) -> i64 {
    match t.cmp(o.as_deref().unwrap_or("")) { std::cmp::Ordering::Less => -1, std::cmp::Ordering::Equal => 0, std::cmp::Ordering::Greater => 1 }
}

// `b[key] ?? 0`
fn vv_get(v: &[Ver], key: &str) -> u64 {
    let mut i = 0;
    while i < v.len() {
        if v[i].device == key { return v[i].n; }
        i += 1;
    }
    0
}

fn vv_has(v: &[Ver], key: &str) -> bool {
    let mut i = 0;
    while i < v.len() {
        if v[i].device == key { return true; }
        i += 1;
    }
    false
}

// vvLeq: every own entry is at most the other side's value (0 when absent)
fn vv_leq(a: &[Ver], b: &[Ver]) -> bool {
    let mut i = 0;
    while i < a.len() {
        if a[i].n > vv_get(b, &a[i].device) { return false; }
        i += 1;
    }
    true
}

fn vv_equal(a: &[Ver], b: &[Ver]) -> bool { vv_leq(a, b) && vv_leq(b, a) }

fn copy_ver(v: &Ver) -> Ver { Ver { device: own(&v.device), n: v.n } }

// vvMerge: A keys first (max of both), then B-only keys in B order
fn vv_merge(a: &[Ver], b: &[Ver]) -> Vec<Ver> {
    let mut out: Vec<Ver> = Vec::with_capacity(a.len() + b.len());
    let mut i = 0;
    while i < a.len() {
        let other = vv_get(b, &a[i].device);
        out.push(Ver { device: own(&a[i].device), n: if other > a[i].n { other } else { a[i].n } });
        i += 1;
    }
    let mut j = 0;
    while j < b.len() {
        if !vv_has(a, &b[j].device) { out.push(copy_ver(&b[j])); }
        j += 1;
    }
    out
}

// `{ ...L, [me]: (L[me] ?? 0) + 1 }`: the own counter keeps its place, a new one goes last (counters stay safe integers)
fn vv_bump(l: &[Ver], me: &str) -> Vec<Ver> {
    let mut out: Vec<Ver> = Vec::with_capacity(l.len() + 1);
    let mut found = false;
    let mut i = 0;
    while i < l.len() {
        if l[i].device == me {
            found = true;
            out.push(Ver { device: own(&l[i].device), n: if l[i].n < 9007199254740991 { l[i].n + 1 } else { l[i].n } });
        } else {
            out.push(copy_ver(&l[i]));
        }
        i += 1;
    }
    if !found { out.push(Ver { device: me.to_string(), n: 1 }); }
    out
}

fn vv_copy(v: &[Ver]) -> Vec<Ver> {
    let mut out: Vec<Ver> = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        out.push(copy_ver(&v[i]));
        i += 1;
    }
    out
}

fn plan(step: Step, vv: Vec<Ver>) -> Plan { Plan { step, vv, loser_vv: Vec::new() } }

// remoteItem (585-594): the host reads the file, hashes, and passes the facts. `shape_ok` is the tombstone shape + hash check or
// the body present + hash check.
pub fn item_ok(kind: &str, item_kind: &str, id: &str, item_id: &str, vv_ok: bool, item_vv: &[Ver], entry_vv: &[Ver],
               item_hash: &str, entry_hash: &str, shape_ok: bool) -> bool {
    if item_kind != kind || item_id != id || !vv_ok { return false; }
    if !vv_equal(item_vv, entry_vv) || item_hash != entry_hash { return false; }
    shape_ok
}

// consider (596-647) up to the first host call: what the host does next, and with which version vector
pub fn consider(l: &[Ver], r: &[Ver], row_hash: &Option<String>, is_session: bool, ok: bool, busy: bool, local: &Local, me: &str,
                remote_deleted: bool, remote_updated: &str, item_hash: &str) -> Plan {
    if vv_leq(r, l) { return plan(Step::Ignore, Vec::new()); }
    if !ok { return plan(Step::Skipped, Vec::new()); }
    if is_session && busy { return plan(Step::Deferred, Vec::new()); }
    let has_row = row_hash.is_some();
    let unsent = local.present && (!has_row || !opt_same(&local.hash, row_hash));
    if !unsent && has_row && vv_leq(l, r) { return plan(Step::ApplyRemote, vv_merge(l, r)); }
    if !local.present { return plan(Step::ApplyRemote, vv_merge(l, r)); }
    if opt_is(&local.hash, item_hash) { return plan(Step::Join, vv_merge(l, r)); }
    let remote_wins = if remote_deleted != local.deleted {
        remote_deleted
    } else if !has_row && !local.deleted {
        true
    } else if !or_empty_is(&local.updated, remote_updated) {
        cmp_or_empty(remote_updated, &local.updated) > 0
    } else {
        cmp_or_empty(item_hash, &local.hash) > 0
    };
    let bumped = if unsent { vv_bump(l, me) } else { Vec::new() };
    let mine: &[Ver] = if unsent { &bumped } else { l };
    let merged = vv_merge(mine, r);
    let mut loser_vv = Vec::new();
    if is_session { loser_vv = if remote_wins { vv_copy(mine) } else { vv_copy(r) }; }
    Plan { step: if remote_wins { Step::RemoteWins } else { Step::LocalWins }, vv: merged, loser_vv }
}

// the tombstone set holds this turn's id
fn known_has(known: &HashSet<&str>, t: &TurnText) -> bool { known.contains(t.id.as_str()) }

// the winner slot of this turn's id (the last turn of a repeated id)
fn slot_of(theirs: &HashMap<&str, usize>, t: &TurnText) -> Option<usize> { theirs.get(t.id.as_str()).copied() }

fn same_turn(a: &TurnText, b: &TurnText) -> bool { opt_same(&a.prompt, &b.prompt) && opt_same(&a.reply, &b.reply) }

// needsCopy (752-764); the winner lookup keeps the last turn of a repeated id
pub fn needs_copy(loser: &[TurnText], has_winner: bool, winner: &[TurnText], tomb: &[String]) -> Option<CopyWhy> {
    if !has_winner {
        let mut known: HashSet<&str> = HashSet::new();
        let mut k = 0;
        while k < tomb.len() {
            known.insert(&tomb[k]);
            k += 1;
        }
        let mut i = 0;
        while i < loser.len() {
            if !known_has(&known, &loser[i]) { return Some(CopyWhy::DeletedElsewhere); }
            i += 1;
        }
        return None;
    }
    let mut theirs: HashMap<&str, usize> = HashMap::new();
    let mut w = 0;
    while w < winner.len() {
        theirs.insert(&winner[w].id, w);
        w += 1;
    }
    let mut i = 0;
    while i < loser.len() {
        match slot_of(&theirs, &loser[i]) {
            None => return Some(CopyWhy::Diverged),
            Some(o) => {
                if !same_turn(&winner[o], &loser[i]) { return Some(CopyWhy::Diverged); }
            }
        }
        i += 1;
    }
    None
}

// makeCopy (657-670): `prior.ownerName || '다른 기기'`
pub fn copy_from_name(owner: &Option<String>) -> String {
    match owner {
        Some(o) if !o.is_empty() => own(o),
        _ => own("다른 기기"),
    }
}

// `${originalTitle} (충돌 사본 · ${fromName})`
pub fn copy_title(title: &str, owner: &Option<String>) -> String {
    let from = copy_from_name(owner);
    let mut out = String::with_capacity(title.len() + from.len() + 24);
    out = add(out, title);
    out = add(out, " (충돌 사본 · ");
    out = add(out, &from);
    out = add(out, ")");
    out
}

// the conflictTitleI18n key: named when `prior.ownerName` is truthy
pub fn title_key(owner: &Option<String>) -> TitleKey {
    match owner {
        Some(o) if !o.is_empty() => TitleKey::Named,
        _ => TitleKey::Unnamed,
    }
}

// applyRemote setting check (696): the key is a known setting key and is the item id
pub fn setting_key_ok(key: &str, id: &str, keys: &[String]) -> bool {
    if key != id { return false; }
    let mut i = 0;
    while i < keys.len() {
        if keys[i] == key { return true; }
        i += 1;
    }
    false
}

// firstPull (742): the first reconcile is over when nothing was skipped or deferred
pub fn reconcile_done(skipped: usize, deferred: usize, reconciling: bool) -> bool { skipped == 0 && deferred == 0 && reconciling }

// hydrateSession (158-186, 196-226)
// `if (base.instructionLanguage !== 'en') delete`: kept only when it is 'en'
pub fn keep_instruction(lang: &Option<String>) -> bool { opt_is(lang, "en") }

// the kept fields of a received compaction that this device already has (`own`): account / threadId when defined, the restart
// documents when both restarts are objects and the own one has an array
pub fn compaction_keep(has_own: bool, account_set: bool, thread_set: bool, restarts: bool, own_documents: bool) -> CompactionKeep {
    CompactionKeep { account: has_own && account_set, thread_id: has_own && thread_set, documents: has_own && restarts && own_documents }
}

// the branch link: startOp / compare are kept when the own branch has the same root and turn
pub fn branch_keep(own_root: &Option<String>, next_root: &Option<String>, own_at: &Option<String>, next_at: &Option<String>,
                   start_op_set: bool, compare_set: bool) -> BranchKeep {
    let same = opt_same(own_root, next_root) && opt_same(own_at, next_at);
    BranchKeep { start_op: same && start_op_set, compare: same && compare_set }
}

// an unknown folder id is dropped (S4)
pub fn drop_folder(is_text: bool, known: bool) -> bool { is_text && !known }

// the projectPath of a received session: `None` leaves the field as it is
pub fn project_path(owner_is_me: bool, origin: &Option<String>, current: &Option<String>, existing: bool) -> Option<String> {
    if !owner_is_me {
        return match origin {
            Some(o) => Some(own(o)),
            None => Some(match current { Some(c) => own(c), None => String::new() }),
        };
    }
    if !existing {
        return Some(match origin { Some(o) => own(o), None => String::new() });
    }
    None
}

// `typeof projectPath === 'string' && isAbsolute(projectPath) ? projectPath : ctx.directory`
pub fn use_project_path(is_text: bool, absolute: bool) -> bool { is_text && absolute }

// the attachment this device already has is kept (same mode, same name, same hash for a copy)
pub fn attachment_kept(has_kept: bool, kept_mode: &str, ref_kind: &str, kept_name: &str, safe_name: &str, ref_sha: &Option<String>,
                       kept_sha: &Option<String>) -> bool {
    if !has_kept || kept_mode != ref_kind || kept_name != safe_name { return false; }
    if ref_kind != "copy" { return true; }
    match ref_sha {
        None => true,
        Some(s) => s.is_empty() || opt_is(kept_sha, s),
    }
}

// the execution fields kept from this device's turn, with the lair defaults
pub fn exec_fields(keep_path: &Option<String>, directory: &str, approval: &Option<String>, sandbox: &Option<String>) -> Exec {
    Exec {
        project_path: match keep_path { Some(p) => own(p), None => own(directory) },
        approval_policy: match approval { Some(a) => own(a), None => own("on-request") },
        sandbox: match sandbox { Some(s) => own(s), None => own("read-only") },
    }
}

// seenAt: a conflict copy starts unseen (only when new); else a missing seenAt becomes the session's updatedAt
pub fn seen_at(conflict_of: bool, existing: bool, seen_is_text: bool, updated: &str) -> Option<String> {
    if conflict_of {
        if !existing { return Some("1970-01-01T00:00:00.000Z".to_string()); }
        return None;
    }
    if !seen_is_text { return Some(updated.to_string()); }
    None
}
