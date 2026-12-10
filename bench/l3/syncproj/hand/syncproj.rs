fn unit_width(byte: u8) -> usize {
    if byte >= 240 { return 2; }
    if byte >= 128 && byte < 192 { return 0; }
    1
}
fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}

fn space_before(s: &[u8], e: usize) -> usize {
    if e >= 1 && space_len(s, e - 1) == 1 { return 1; }
    if e >= 2 && space_len(s, e - 2) == 2 { return 2; }
    if e >= 3 && space_len(s, e - 3) == 3 { return 3; }
    0
}

fn push_tail(mut output: String, src: &str, run: usize, i: usize) -> String {
    output.push_str(&src[run..i]);
    output
}

use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick { A(usize), B(usize) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionField { Drop, Copy, Compactions, Branch, SyncStamp }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompactionField { Keep, DropField, ResetDocuments }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnField { Omit, Copy, AttachmentRefs, Execution }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyNeed { Same, Diverged, DeletedElsewhere }

pub struct VvEntry { pub key: String, pub n: u64 }
pub struct VvCheck { pub key_ok: bool, pub n: Option<u64> }
pub struct RefFields { pub sha: bool, pub origin: bool, pub path_fallback: bool }
pub struct StampOps {
    pub fresh: bool,
    pub set_owner_name: bool,
    pub set_project_path: bool,
    pub delete_project_path: bool,
    pub set_project_name: bool,
    pub delete_project_name: bool,
}
pub struct TurnText { pub id: String, pub prompt: String, pub reply: String }


pub fn terminal_status(status: &str) -> bool {
    status == "completed" || status == "failed" || status == "interrupted" || status == "unknown"
}

fn hex_byte(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70)
}

fn dash_at(i: usize) -> bool {
    i == 8 || i == 13 || i == 18 || i == 23
}

pub fn safe_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i = 0;
    while i < 36 {
        if dash_at(i) {
            if bytes[i] != 45 { return false; }
        } else if !hex_byte(bytes[i]) { return false; }
        i += 1;
    }
    true
}

pub fn vv_leq(a: &[VvEntry], b: &[VvEntry]) -> bool {
    let mut theirs: HashMap<&str, usize> = HashMap::new();
    for (j, e) in b.iter().enumerate() {
        theirs.insert(&e.key, j);
    }
    for e in a {
        let mut other = 0;
        if let Some(&at) = theirs.get(e.key.as_str()) {
            if at < b.len() { other = b[at].n; }
        }
        if e.n > other { return false; }
    }
    true
}

pub fn vv_merge(a: &[VvEntry], b: &[VvEntry]) -> Vec<Pick> {
    let mut theirs: HashMap<&str, usize> = HashMap::new();
    for (j, e) in b.iter().enumerate() {
        theirs.insert(&e.key, j);
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for (i, e) in a.iter().enumerate() {
        seen.insert(&e.key);
        let pick = match theirs.get(e.key.as_str()) {
            Some(&j) if j < b.len() && b[j].n > e.n => Pick::B(j),
            _ => Pick::A(i),
        };
        out.push(pick);
    }
    for (k, e) in b.iter().enumerate() {
        if !seen.contains(e.key.as_str()) {
            out.push(Pick::B(k));
        }
    }
    out
}

pub fn vv_equal(a: &[VvEntry], b: &[VvEntry]) -> bool {
    vv_leq(a, b) && vv_leq(b, a)
}

pub fn vv_valid(is_object: bool, checks: &[VvCheck]) -> bool {
    if !is_object { return false; }
    for c in checks {
        if !c.key_ok { return false; }
        match c.n {
            Some(n) => if n > 9007199254740991 { return false; },
            None => return false,
        }
    }
    true
}

fn variant(c: u8) -> u8 {
    let mut value = c - 48;
    if c >= 97 {
        value = c - 97 + 10;
    } else if c >= 65 {
        value = c - 65 + 10;
    }
    let low = value % 4;
    if low < 2 { return 56 + low; }
    97 + low - 2
}

pub fn conflict_copy_id(hex: &str) -> String {
    let bytes = hex.as_bytes();
    if bytes.len() < 32 { return String::new(); }
    let mut v = 0;
    while v < 32 {
        if !hex_byte(bytes[v]) { return String::new(); }
        v += 1;
    }
    let mut out = String::with_capacity(36);
    let mut i = 0;
    let mut j = 0;
    while i < 36 {
        if dash_at(i) {
            out.push('-');
        } else {
            let mut c = bytes[j];
            if i == 14 { c = 52; }
            if i == 19 { c = variant(c); }
            out.push(char::from(c));
            j += 1;
        }
        i += 1;
    }
    out
}

pub fn compaction_keep(item_truthy: bool, running: bool) -> bool {
    item_truthy && !running
}

pub fn compaction_field(name: &str) -> CompactionField {
    if name == "account" || name == "threadId" { return CompactionField::DropField; }
    if name == "restart" { return CompactionField::ResetDocuments; }
    CompactionField::Keep
}

pub fn branch_field(name: &str) -> bool {
    name != "startOp" && name != "compare"
}

pub fn ref_fields(mode: &str, has_sha: bool, has_origin: bool) -> RefFields {
    let reference = mode == "reference";
    RefFields {
        sha: mode == "copy" && has_sha,
        origin: reference && has_origin,
        path_fallback: reference && !has_origin,
    }
}

pub fn sync_stamp(own_exists: bool, owner_is_me: bool, has_conflict_of: bool,
                  has_project_path: bool, has_project_name: bool) -> StampOps {
    let mine = !own_exists || (owner_is_me && !has_conflict_of);
    StampOps {
        fresh: !own_exists,
        set_owner_name: mine,
        set_project_path: mine && has_project_path,
        delete_project_path: mine && !has_project_path,
        set_project_name: mine && has_project_name,
        delete_project_name: mine && !has_project_name,
    }
}

fn replace_byte(c: u8) -> bool {
    c < 32 || c == 127 || c == 92 || c == 47 || c == 58 || c == 42
        || c == 63 || c == 34 || c == 60 || c == 62 || c == 124
}

pub fn safe_file_name(name: &str) -> String {
    let bytes = name.as_bytes();
    // Whitespace control bytes become underscores before trim.
    let mut start = 0;
    while start < bytes.len() && bytes[start] >= 32 {
        let width = space_len(bytes, start);
        if width == 0 { break; }
        start += width;
    }
    let mut end = bytes.len();
    while end > start && bytes[end - 1] >= 32 {
        let width = space_before(bytes, end);
        if width == 0 || width > end - start { break; }
        end -= width;
    }
    let mut cut = start;
    let mut units = 0;
    while cut < end {
        let step = unit_width(bytes[cut]);
        if units + step > 150 { break; }
        units += step;
        cut += 1;
    }
    let kept = &name[start..cut];
    if kept.len() > 450 || kept.is_empty() || kept == "." || kept == ".." { return "file".to_owned(); }

    let mut out = String::with_capacity(cut - start);
    let mut run = start;
    let mut i = start;
    while i < cut {
        if replace_byte(bytes[i]) {
            out = push_tail(out, name, run, i);
            out.push('_');
            run = i + 1;
        }
        i += 1;
    }
    push_tail(out, name, run, cut)
}

pub fn need_copy(losers: &[TurnText], winner: Option<&[TurnText]>, tomb_ids: &[String]) -> CopyNeed {
    let Some(winner) = winner else {
        if tomb_ids.is_empty() && !losers.is_empty() { return CopyNeed::DeletedElsewhere; }
        let mut known: HashSet<&str> = HashSet::new();
        for id in tomb_ids {
            known.insert(id);
        }
        for turn in losers {
            if !known.contains(turn.id.as_str()) { return CopyNeed::DeletedElsewhere; }
        }
        return CopyNeed::Same;
    };
    let mut theirs: HashMap<&str, usize> = HashMap::new();
    for (w, turn) in winner.iter().enumerate() {
        theirs.insert(&turn.id, w);
    }
    for turn in losers {
        match theirs.get(turn.id.as_str()) {
            Some(&j) => {
                if j >= winner.len() { return CopyNeed::Diverged; }
                let other = &winner[j];
                if other.prompt != turn.prompt || other.reply != turn.reply { return CopyNeed::Diverged; }
            }
            None => return CopyNeed::Diverged,
        }
    }
    CopyNeed::Same
}

pub fn session_field(name: &str) -> SessionField {
    if name == "id" { return SessionField::Copy; }
    if name == "title" { return SessionField::Copy; }
    if name == "customTitle" { return SessionField::Copy; }
    if name == "pinned" { return SessionField::Copy; }
    if name == "folderId" { return SessionField::Copy; }
    if name == "engine" { return SessionField::Copy; }
    if name == "model" { return SessionField::Copy; }
    if name == "effort" { return SessionField::Copy; }
    if name == "mode" { return SessionField::Copy; }
    if name == "createdAt" { return SessionField::Copy; }
    if name == "updatedAt" { return SessionField::Copy; }
    if name == "compactions" { return SessionField::Compactions; }
    if name == "branch" { return SessionField::Branch; }
    if name == "instructionLanguage" { return SessionField::Copy; }
    if name == "sync" { return SessionField::SyncStamp; }
    SessionField::Drop
}

fn turn_field_kind(name: &str) -> TurnField {
    if name == "id" { return TurnField::Copy; }
    if name == "prompt" { return TurnField::Copy; }
    if name == "reply" { return TurnField::Copy; }
    if name == "status" { return TurnField::Copy; }
    if name == "error" { return TurnField::Copy; }
    if name == "failure" { return TurnField::Copy; }
    if name == "createdAt" { return TurnField::Copy; }
    if name == "completedAt" { return TurnField::Copy; }
    if name == "usage" { return TurnField::Copy; }
    if name == "costUsd" { return TurnField::Copy; }
    if name == "attachments" { return TurnField::AttachmentRefs; }
    if name == "resultFiles" { return TurnField::Copy; }
    if name == "changes" { return TurnField::Copy; }
    if name == "changesDropped" { return TurnField::Copy; }
    if name == "merged" { return TurnField::Copy; }
    if name == "steers" { return TurnField::Copy; }
    if name == "plan" { return TurnField::Copy; }
    if name == "planOf" { return TurnField::Copy; }
    if name == "reviseOf" { return TurnField::Copy; }
    if name == "handoff" { return TurnField::Copy; }
    if name == "engineModels" { return TurnField::Copy; }
    if name == "execution" { return TurnField::Execution; }
    if name == "answerLanguage" { return TurnField::Copy; }
    if name == "suggestions" { return TurnField::Copy; }
    if name == "report" { return TurnField::Copy; }
    if name == "activity" { return TurnField::Copy; }
    if name == "activityDropped" { return TurnField::Copy; }
    if name == "autoCompactions" { return TurnField::Copy; }
    TurnField::Omit
}

pub fn turn_field(name: &str, defined: bool, truthy: bool) -> TurnField {
    if !defined { return TurnField::Omit; }
    let kind = turn_field_kind(name);
    if kind == TurnField::Execution && !truthy { return TurnField::Omit; }
    kind
}
