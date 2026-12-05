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

pub fn vv_leq(a_keys: &[String], a_n: &[i64], b_keys: &[String], b_n: &[i64]) -> bool {
    if a_keys.len() != a_n.len() || b_keys.len() != b_n.len() { return false; }
    let mut positions: HashMap<&str, i64> = HashMap::new();
    let mut j = 0;
    while j < b_keys.len() {
        positions.insert(&b_keys[j], j as i64);
        j += 1;
    }
    let mut i = 0;
    while i < a_keys.len() {
        let mut other = 0;
        if let Some(&index) = positions.get(a_keys[i].as_str()) {
            if index >= 0 && (index as usize) < b_n.len() {
                other = b_n[index as usize];
            }
        }
        if a_n[i] > other { return false; }
        i += 1;
    }
    true
}

pub fn vv_merge(a_keys: &[String], a_n: &[i64], b_keys: &[String], b_n: &[i64]) -> Vec<i64> {
    assert!(a_keys.len() as u64 + b_keys.len() as u64 <= 1099511627776);
    let mut out = Vec::new();
    if a_keys.len() != a_n.len() || b_keys.len() != b_n.len() { return out; }
    let mut positions: HashMap<&str, i64> = HashMap::new();
    let mut j = 0;
    while j < b_keys.len() {
        positions.insert(&b_keys[j], j as i64);
        j += 1;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < a_keys.len() {
        let key = a_keys[i].as_str();
        seen.insert(key);
        let mut source = i as i64;
        if let Some(&index) = positions.get(key) {
            if index >= 0 && (index as usize) < b_n.len() && b_n[index as usize] > a_n[i] {
                source = a_keys.len() as i64 + index;
            }
        }
        out.push(source);
        i += 1;
    }
    let mut k = 0;
    while k < b_keys.len() {
        if !seen.contains(b_keys[k].as_str()) {
            out.push(a_keys.len() as i64 + k as i64);
        }
        k += 1;
    }
    out
}

pub fn vv_equal(a_keys: &[String], a_n: &[i64], b_keys: &[String], b_n: &[i64]) -> bool {
    vv_leq(a_keys, a_n, b_keys, b_n) && vv_leq(b_keys, b_n, a_keys, a_n)
}

pub fn vv_valid(is_object: bool, key_ok: &[bool], n: &[i64]) -> bool {
    if !is_object || key_ok.len() != n.len() { return false; }
    let mut i = 0;
    while i < n.len() {
        if !key_ok[i] || n[i] < 0 || n[i] > 9007199254740991 { return false; }
        i += 1;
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

pub fn compaction_field(name: &str) -> i64 {
    if name == "account" || name == "threadId" { return 1; }
    if name == "restart" { return 2; }
    0
}

pub fn branch_field(name: &str) -> bool {
    name != "startOp" && name != "compare"
}

pub fn ref_fields(mode: &str, has_sha: bool, has_origin: bool) -> i64 {
    if mode == "copy" && has_sha { return 1; }
    if mode == "reference" {
        if has_origin { return 2; }
        return 4;
    }
    0
}

pub fn sync_stamp(own_exists: bool, owner_is_me: bool, has_conflict_of: bool,
                  has_project_path: bool, has_project_name: bool) -> i64 {
    if own_exists && (!owner_is_me || has_conflict_of) { return 0; }
    let fresh = if own_exists { 0 } else { 1 };
    let path = if has_project_path { 4 } else { 8 };
    let name = if has_project_name { 16 } else { 32 };
    fresh + 2 + path + name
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

pub fn need_copy(loser_ids: &[String], loser_prompts: &[String], loser_replies: &[String],
                 has_winner: bool, winner_ids: &[String], winner_prompts: &[String],
                 winner_replies: &[String], tomb_ids: &[String]) -> i64 {
    if !has_winner {
        if tomb_ids.is_empty() && !loser_ids.is_empty() { return 2; }
        let mut known: HashSet<&str> = HashSet::new();
        let mut t = 0;
        while t < tomb_ids.len() {
            known.insert(&tomb_ids[t]);
            t += 1;
        }
        let mut i = 0;
        while i < loser_ids.len() {
            if !known.contains(loser_ids[i].as_str()) { return 2; }
            i += 1;
        }
        return 0;
    }
    if loser_ids.len() != loser_prompts.len() || loser_ids.len() != loser_replies.len()
        || winner_ids.len() != winner_prompts.len() || winner_ids.len() != winner_replies.len() {
        return 1;
    }
    let mut theirs: HashMap<&str, i64> = HashMap::new();
    let mut w = 0;
    while w < winner_ids.len() {
        theirs.insert(&winner_ids[w], w as i64);
        w += 1;
    }
    let mut i = 0;
    while i < loser_ids.len() {
        match theirs.get(loser_ids[i].as_str()) {
            Some(&index) => {
                if index < 0 || (index as usize) >= winner_ids.len() { return 1; }
                let j = index as usize;
                if winner_prompts[j] != loser_prompts[i] || winner_replies[j] != loser_replies[i] {
                    return 1;
                }
            }
            None => return 1,
        }
        i += 1;
    }
    0
}

pub fn session_field(name: &str) -> i64 {
    if name == "id" { return 1; }
    if name == "title" { return 1; }
    if name == "customTitle" { return 1; }
    if name == "pinned" { return 1; }
    if name == "folderId" { return 1; }
    if name == "engine" { return 1; }
    if name == "model" { return 1; }
    if name == "effort" { return 1; }
    if name == "mode" { return 1; }
    if name == "createdAt" { return 1; }
    if name == "updatedAt" { return 1; }
    if name == "compactions" { return 2; }
    if name == "branch" { return 3; }
    if name == "instructionLanguage" { return 1; }
    if name == "sync" { return 4; }
    0
}

fn turn_field_kind(name: &str) -> i64 {
    if name == "id" { return 1; }
    if name == "prompt" { return 1; }
    if name == "reply" { return 1; }
    if name == "status" { return 1; }
    if name == "error" { return 1; }
    if name == "failure" { return 1; }
    if name == "createdAt" { return 1; }
    if name == "completedAt" { return 1; }
    if name == "usage" { return 1; }
    if name == "costUsd" { return 1; }
    if name == "attachments" { return 2; }
    if name == "resultFiles" { return 1; }
    if name == "changes" { return 1; }
    if name == "changesDropped" { return 1; }
    if name == "merged" { return 1; }
    if name == "steers" { return 1; }
    if name == "plan" { return 1; }
    if name == "planOf" { return 1; }
    if name == "reviseOf" { return 1; }
    if name == "handoff" { return 1; }
    if name == "engineModels" { return 1; }
    if name == "execution" { return 3; }
    if name == "answerLanguage" { return 1; }
    if name == "suggestions" { return 1; }
    if name == "report" { return 1; }
    if name == "activity" { return 1; }
    if name == "activityDropped" { return 1; }
    0
}

pub fn turn_field(name: &str, defined: bool, truthy: bool) -> i64 {
    if !defined { return 0; }
    let kind = turn_field_kind(name);
    if kind == 3 && !truthy { return 0; }
    kind
}
