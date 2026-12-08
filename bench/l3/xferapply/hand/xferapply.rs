// LMAP-TY hand Rust: the decision half of Lair 5144fa1c7 src/backend/transfer/sessions.ts, back part (convert's reference
// survival, textsFor, tagColor / tagFor, appendTo's delegation pick, applySessions' routing, undoSessions' plan) and
// transfer/pane-sets.ts, back part (remapped, applyPaneSets' routing and localOf, undoPaneSets). The host keeps derivedId
// (sha256), transferTurn / transferDelegation copies, join, stageFiles / install / fs, the store / deps writes, JSON,
// randomUUID, Date.now and the thrown errors; it passes materialised rows and gets indices back (README.md "Entries").
// is_preset / is_legacy / is_lower_hex_color are bench/l3/convcolor's functions, copied unchanged. Bytes are walked as u8 / usize in the new code, never widened to i64 (LMAPHE-S1).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// ------------------------------------------------------------------ colors, bench/l3/convcolor copy
fn is_preset(v: &str) -> bool {
    return v == "red" || v == "orange" || v == "amber" || v == "yellow" || v == "lime" || v == "green"
        || v == "emerald" || v == "teal" || v == "sky" || v == "blue" || v == "indigo" || v == "violet"
        || v == "purple" || v == "pink" || v == "brown" || v == "gray";
}
fn is_legacy(v: &str) -> bool {
    return v == "sand" || v == "moss" || v == "slate" || v == "lavender" || v == "rose" || v == "stone"
        || v == "clay" || v == "olive" || v == "plum";
}
fn is_lower_hex_digit(b: u8) -> bool {
    return (b >= 48 && b <= 57) || (b >= 97 && b <= 102);
}
fn is_lower_hex_color(t: &[u8]) -> bool {
    if t.len() != 7 || t[0] != 35 {
        return false;
    }
    let mut k: usize = 1;
    while k < 7 {
        if !is_lower_hex_digit(t[k]) {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// ------------------------------------------------------------------ convert (l264-296)
/// One source turn's references (the turn's own id is in the parallel `ids` list).
pub struct TurnRef {
    pub plan_of: Option<String>,
    pub revise_of: Option<String>,
    pub auto_of: Option<String>,
}
/// What survives of a converted turn's references: the index of the source turn each one points at (the host derives
/// the new id from that turn's id); `drop_auto` when the turn had an autoContinue whose `of` is not a source turn.
pub struct TurnMap {
    pub plan_of: Option<usize>,
    pub revise_of: Option<usize>,
    pub auto_of: Option<usize>,
    pub drop_auto: bool,
}

/// first index of each id
fn first_index<'a>(ids: &'a [String]) -> HashMap<&'a str, usize> {
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut i = 0;
    while i < ids.len() {
        if !at.contains_key(ids[i].as_str()) {
            at.insert(ids[i].as_str(), i);
        }
        i += 1;
    }
    return at;
}

fn lookup(at: &HashMap<&str, usize>, id: &Option<String>) -> Option<usize> {
    return match id {
        Some(x) => at.get(x.as_str()).copied(),
        None => None,
    };
}

/// `convert`'s `turnId` per picked turn: planOf / reviseOf / autoContinue.of survive only when they name a source turn.
pub fn turn_maps(ids: &[String], refs: &[TurnRef], picked: &[usize]) -> Vec<TurnMap> {
    let known = first_index(ids);
    let mut out: Vec<TurnMap> = Vec::new();
    let mut i = 0;
    while i < picked.len() {
        let p = picked[i];
        if p < refs.len() {
            let auto = lookup(&known, &refs[p].auto_of);
            out.push(TurnMap {
                plan_of: lookup(&known, &refs[p].plan_of),
                revise_of: lookup(&known, &refs[p].revise_of),
                auto_of: auto,
                drop_auto: refs[p].auto_of.is_some() && auto.is_none(),
            });
        }
        i += 1;
    }
    return out;
}

pub struct DelRef {
    pub turn_id: String,
    pub delivered: Option<String>,
    pub corrected: Option<String>,
    pub retry_of: Option<String>,
    pub followup_of: Option<String>,
}
/// A kept delegation: its index in the list, and the source turn / delegation each reference points at.
pub struct DelMap {
    pub at: usize,
    pub delivered: Option<usize>,
    pub corrected: Option<usize>,
    pub retry_of: Option<usize>,
    pub followup_of: Option<usize>,
}

/// `convert`'s delegations: kept when their turn is a source turn; deliveredTurnId / correctionDeliveredTurnId survive
/// when they name a source turn, retryOf / followupOf when they name a source delegation.
pub fn delegation_maps(turn_ids: &[String], del_ids: &[String], dels: &[DelRef], picked: &[usize]) -> Vec<DelMap> {
    let turns = first_index(turn_ids);
    let delegations = first_index(del_ids);
    let mut out: Vec<DelMap> = Vec::new();
    let mut i = 0;
    while i < picked.len() {
        let p = picked[i];
        if p < dels.len() && turns.contains_key(dels[p].turn_id.as_str()) {
            out.push(DelMap {
                at: p,
                delivered: lookup(&turns, &dels[p].delivered),
                corrected: lookup(&turns, &dels[p].corrected),
                retry_of: lookup(&delegations, &dels[p].retry_of),
                followup_of: lookup(&delegations, &dels[p].followup_of),
            });
        }
        i += 1;
    }
    return out;
}

/// `delegationId`: a delivery / child id is remapped when it is a source delegation, else kept as it is.
pub struct IdRef {
    pub known: bool,
    pub at: usize,
}
pub fn id_refs(del_ids: &[String], ids: &[String]) -> Vec<IdRef> {
    let known = first_index(del_ids);
    let mut out: Vec<IdRef> = Vec::new();
    let mut i = 0;
    while i < ids.len() {
        match known.get(ids[i].as_str()) {
            Some(&a) => out.push(IdRef { known: true, at: a }),
            None => out.push(IdRef { known: false, at: 0 }),
        }
        i += 1;
    }
    return out;
}

// ------------------------------------------------------------------ textsFor (l299-310)
pub struct TextRef {
    pub has_result: bool,
    pub has_partial: bool,
}
/// A kept text row; `record` is set when the row carries a result or a partialResult.
pub struct TextOut {
    pub at: usize,
    pub record: bool,
}
pub fn texts_rows(text_ids: &[String], rows: &[TextRef], included: &[String]) -> Vec<TextOut> {
    let mut set: HashSet<&str> = HashSet::new();
    let mut k = 0;
    while k < included.len() {
        set.insert(included[k].as_str());
        k += 1;
    }
    let mut out: Vec<TextOut> = Vec::new();
    let mut i = 0;
    while i < text_ids.len() && i < rows.len() {
        if set.contains(text_ids[i].as_str()) {
            out.push(TextOut { at: i, record: rows[i].has_result || rows[i].has_partial });
        }
        i += 1;
    }
    return out;
}

// ------------------------------------------------------------------ tagColor / tagFor (l335-344)
pub enum TagColor {
    Keep,
    Blue,
}
/// `tagColor`: a preset, a legacy name or `#` + 6 lowercase hex stays; anything else (or no value) is the default blue.
pub fn tag_color(value: &Option<String>) -> TagColor {
    return match value {
        Some(v) => {
            if is_preset(v) || is_legacy(v) || is_lower_hex_color(v.as_bytes()) {
                TagColor::Keep
            } else {
                TagColor::Blue
            }
        }
        None => TagColor::Blue,
    };
}

/// JS `String.prototype.trim` whitespace, one code point
fn js_space(c: char) -> bool {
    let u = c as u32;
    return (u >= 9 && u <= 13) || u == 32 || u == 160 || u == 5760 || (u >= 8192 && u <= 8202)
        || u == 8232 || u == 8233 || u == 8239 || u == 8287 || u == 12288 || u == 65279;
}

/// The byte span of `text` kept by `slice(0, max_units)` over UTF-16 units; `split` when the cut falls inside a
/// surrogate pair (the JS result then ends with a lone high surrogate that the host adds).
pub struct Cut {
    pub none: bool,
    pub start: usize,
    pub end: usize,
    pub split: bool,
}

fn cut_from(text: &str, start: usize, max_units: usize) -> Cut {
    let mut units = 0;
    let mut end = start;
    let mut split = false;
    for c in text[start..].chars() {
        let w = if (c as u32) >= 65536 { 2 } else { 1 };
        if units + w > max_units {
            if w == 2 && units + 1 == max_units {
                split = true;
            }
            break;
        }
        units += w;
        end += c.len_utf8();
    }
    return Cut { none: false, start, end, split };
}

/// `tagFor`'s name: trim, then the first `max_units` UTF-16 units; empty -> none.
pub fn tag_name(name: &str, max_units: usize) -> Cut {
    let mut start = 0;
    let mut stop = name.len();
    for c in name.chars() {
        if !js_space(c) {
            break;
        }
        start += c.len_utf8();
    }
    for c in name[start..].chars().rev() {
        if !js_space(c) {
            break;
        }
        stop -= c.len_utf8();
    }
    if start >= stop || max_units == 0 {
        return Cut { none: true, start: 0, end: 0, split: false };
    }
    let cut = cut_from(&name[..stop], start, max_units);
    if cut.end == start && !cut.split {
        return Cut { none: true, start: 0, end: 0, split: false };
    }
    return cut;
}

/// `remapped`'s name cut: `slice(0, max_units)`.
pub fn name_cut(name: &str, max_units: usize) -> Cut {
    return cut_from(name, 0, max_units);
}

// ------------------------------------------------------------------ appendTo selection (l392-405)
/// The delegations appendTo carries: those of an added turn, or referenced by an added turn's delivery, that the local
/// session does not already hold (`present[i]` is the host's answer for the derived id of delegation i).
pub fn pick_delegations(del_ids: &[String], del_turns: &[String], added: &[String], referenced: &[String], present: &[bool]) -> Vec<usize> {
    let mut a: HashSet<&str> = HashSet::new();
    let mut k = 0;
    while k < added.len() {
        a.insert(added[k].as_str());
        k += 1;
    }
    let mut r: HashSet<&str> = HashSet::new();
    k = 0;
    while k < referenced.len() {
        r.insert(referenced[k].as_str());
        k += 1;
    }
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < del_ids.len() && i < del_turns.len() && i < present.len() {
        if (a.contains(del_turns[i].as_str()) || r.contains(del_ids[i].as_str())) && !present[i] {
            out.push(i);
        }
        i += 1;
    }
    return out;
}

// ------------------------------------------------------------------ applySessions routing (l440-478)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Skip,
    Append,
    Create,
    Copy,
    Other,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Skip,
    Append,
    Create,
    Copy,
    Invalid,
}
/// choice = selected or default; skipped when the choice is skip or the bundle has no such source.
pub fn route(default_choice: Choice, selected: Option<Choice>, has_source: bool) -> Route {
    let choice = match selected {
        Some(c) => c,
        None => default_choice,
    };
    if choice == Choice::Skip || !has_source {
        return Route::Skip;
    }
    return match choice {
        Choice::Append => Route::Append,
        Choice::Create => Route::Create,
        Choice::Copy => Route::Copy,
        _ => Route::Invalid,
    };
}

/// `local.get(source.parentSourceId)`: the position (in the list of source ids that were applied) of the last one equal to
/// the parent source id.
pub fn parent_pos(done: &[String], parent: &Option<String>) -> Option<usize> {
    return match parent {
        Some(p) => {
            let mut i = done.len();
            while i > 0 {
                i -= 1;
                if done[i] == *p {
                    return Some(i);
                }
            }
            None
        }
        None => None,
    };
}

pub struct Target {
    pub ok: bool,
    pub none: bool,
    pub at: usize,
}
/// the project target check: `'none'` is the work root, else the first project with that id, else missing.
pub fn project_check(target: &str, ids: &[String]) -> Target {
    if target == "none" {
        return Target { ok: true, none: true, at: 0 };
    }
    let mut i = 0;
    while i < ids.len() {
        if ids[i] == target {
            return Target { ok: true, none: false, at: i };
        }
        i += 1;
    }
    return Target { ok: false, none: false, at: 0 };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ErrCode {
    HashMismatch,
    MissingFile,
    Limit,
    WriteFailed,
}
/// the error code written for a failed item
pub fn error_code(code: &str) -> ErrCode {
    if code == "hash-mismatch" {
        return ErrCode::HashMismatch;
    }
    if code == "missing-file" {
        return ErrCode::MissingFile;
    }
    if code == "limit" {
        return ErrCode::Limit;
    }
    return ErrCode::WriteFailed;
}

// ------------------------------------------------------------------ undoSessions plan (l491-539), undoPaneSets (l161-168)
/// a session that had turn rows: the first row that names it and the cut (its id is `local_id[..cut]`)
pub struct UGroup {
    pub row: usize,
    pub cut: usize,
}
/// a turn row: its group, its row and the cut (the turn id is `local_id[cut + 1..]`)
pub struct UTurn {
    pub group: usize,
    pub row: usize,
    pub cut: usize,
}
pub struct UndoPlan {
    pub bad: bool,
    pub restored: usize,
    pub sessions: usize,
    pub groups: Vec<UGroup>,
    pub turns: Vec<UTurn>,
}

pub fn undo_groups(is_turn: &[bool], is_session: &[bool], local_ids: &[String]) -> UndoPlan {
    let mut group_of: HashMap<&str, usize> = HashMap::new();
    let mut groups: Vec<UGroup> = Vec::new();
    let mut turns: Vec<UTurn> = Vec::new();
    let mut i = 0;
    while i < is_turn.len() && i < is_session.len() && i < local_ids.len() {
        if is_turn[i] {
            let id = local_ids[i].as_bytes();
            let mut cut = 0;
            while cut < id.len() && id[cut] != 47 {
                cut += 1;
            }
            if cut == id.len() || cut == 0 {
                return UndoPlan { bad: true, restored: 0, sessions: 0, groups: Vec::new(), turns: Vec::new() };
            }
            let session = &local_ids[i][..cut];
            let g = match group_of.get(session) {
                Some(&g) => g,
                None => {
                    group_of.insert(session, groups.len());
                    groups.push(UGroup { row: i, cut });
                    groups.len() - 1
                }
            };
            turns.push(UTurn { group: g, row: i, cut });
        }
        i += 1;
    }
    let mut touched: HashSet<&str> = HashSet::new();
    let mut g = 0;
    while g < groups.len() {
        touched.insert(&local_ids[groups[g].row][..groups[g].cut]);
        g += 1;
    }
    let mut restored = turns.len();
    i = 0;
    while i < is_turn.len() && i < is_session.len() && i < local_ids.len() {
        if is_session[i] {
            touched.insert(local_ids[i].as_str());
            restored += 1;
        }
        i += 1;
    }
    return UndoPlan { bad: false, restored, sessions: touched.len(), groups, turns };
}

pub struct Live {
    pub present: bool,
    pub busy: bool,
}
/// 'transfer-undo-blocked': a session with turn rows that exists and is busy; or a created session that exists and is
/// busy or holds a turn the copy did not create. `live_row[k]` / `created_row[k]` name the created-session row of turn k.
pub fn undo_blocked(groups: &[Live], sessions: &[Live], live_row: &[usize], live_ids: &[String], created_row: &[usize], created_ids: &[String]) -> bool {
    let mut g = 0;
    while g < groups.len() {
        if groups[g].present && groups[g].busy {
            return true;
        }
        g += 1;
    }
    let mut s = 0;
    while s < sessions.len() {
        if sessions[s].present {
            if sessions[s].busy {
                return true;
            }
            let mut k = 0;
            while k < live_row.len() && k < live_ids.len() {
                if live_row[k] == s {
                    let mut found = false;
                    let mut c = 0;
                    while c < created_row.len() && c < created_ids.len() {
                        if created_row[c] == s && created_ids[c] == live_ids[k] {
                            found = true;
                            break;
                        }
                        c += 1;
                    }
                    if !found {
                        return true;
                    }
                }
                k += 1;
            }
        }
        s += 1;
    }
    return false;
}

pub struct USetRow {
    pub row: usize,
    pub remove: bool,
}
/// undoPaneSets: every pane-set row, and whether its set is still present (then it is removed).
pub fn undo_sets(is_set: &[bool], ids: &[String], present: &[String]) -> Vec<USetRow> {
    let mut have: HashSet<&str> = HashSet::new();
    let mut k = 0;
    while k < present.len() {
        have.insert(present[k].as_str());
        k += 1;
    }
    let mut out: Vec<USetRow> = Vec::new();
    let mut i = 0;
    while i < is_set.len() && i < ids.len() {
        if is_set[i] {
            out.push(USetRow { row: i, remove: have.contains(ids[i].as_str()) });
        }
        i += 1;
    }
    return out;
}

// ------------------------------------------------------------------ applyPaneSets (l99-145), remapped (l81-93)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Null,
    Local,
    Existing,
}
/// localOf for one distinct bundle session: its local id is entry `entry`'s localId (`Local`), the existing local
/// session of a skipped entry (`Existing`), or null.
pub struct Link {
    pub kind: LinkKind,
    pub entry: usize,
}
pub fn link_local(sources: &[String], keys: &[String], has_local: &[bool], skipped: &[bool], has_existing: &[bool]) -> Vec<Link> {
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<Link> = Vec::new();
    let mut i = 0;
    while i < sources.len() {
        if !at.contains_key(sources[i].as_str()) {
            at.insert(sources[i].as_str(), out.len());
            out.push(Link { kind: LinkKind::Null, entry: 0 });
        }
        i += 1;
    }
    let mut e = 0;
    while e < keys.len() && e < has_local.len() && e < skipped.len() && e < has_existing.len() {
        let key = keys[e].as_str();
        if key.len() >= 8 && &key[..8] == "session:" {
            if let Some(&s) = at.get(&key[8..]) {
                out[s] = if has_local[e] {
                    Link { kind: LinkKind::Local, entry: e }
                } else if skipped[e] && has_existing[e] {
                    Link { kind: LinkKind::Existing, entry: e }
                } else {
                    Link { kind: LinkKind::Null, entry: e }
                };
            }
        }
        e += 1;
    }
    return out;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PaneKind {
    NotObject,
    Terminal,
    Plain,
}
pub struct Pane {
    pub kind: PaneKind,
    pub session_id: Option<String>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PaneOutKind {
    Keep,
    Blank,
    Dest,
    Link,
}
/// A pane after `remapped`: kept as it is (not an object), blanked (terminal), only its dest dropped, or its sessionId
/// replaced by the local id of bundle source `at` (null or a string, the host's `localOf`).
pub struct PaneOut {
    pub out: PaneOutKind,
    pub at: usize,
}
pub fn remap_panes(panes: &[Pane], sources: &[String]) -> Vec<PaneOut> {
    let at = first_index(sources);
    let mut out: Vec<PaneOut> = Vec::new();
    let mut i = 0;
    while i < panes.len() {
        if panes[i].kind == PaneKind::NotObject {
            out.push(PaneOut { out: PaneOutKind::Keep, at: 0 });
        } else if panes[i].kind == PaneKind::Terminal {
            out.push(PaneOut { out: PaneOutKind::Blank, at: 0 });
        } else {
            match lookup(&at, &panes[i].session_id) {
                Some(a) => out.push(PaneOut { out: PaneOutKind::Link, at: a }),
                None => out.push(PaneOut { out: PaneOutKind::Dest, at: 0 }),
            }
        }
        i += 1;
    }
    return out;
}

/// a set is made only when its choice is create and the bundle holds it
pub fn pane_route(choice: Choice, has_source: bool) -> bool {
    return choice == Choice::Create && has_source;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SetCode {
    Made,
    WriteFailed,
    Limit,
}
/// the outcome of one made set: write failed, over the limit, or made
pub fn set_code(failed: bool, overflow: bool) -> SetCode {
    if failed {
        return SetCode::WriteFailed;
    }
    if overflow {
        return SetCode::Limit;
    }
    return SetCode::Made;
}
