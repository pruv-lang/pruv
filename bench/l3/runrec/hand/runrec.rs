// LMAP-UM hand Rust: Lair src/backend/run-record.ts (fc7754176) pure decisions. Same functions, same order, same loops
// as root.pruv. Bytes are u8, positions usize. Platform codes as pathcmp: 0 win32, 1 darwin, anything else other.
use super::form;
use std::collections::HashSet;

// ---------------------------------------------------------------- holdAbove
fn within(root_key: &str, cand_key: &str, platform: i64) -> bool {
    !root_key.is_empty() && !cand_key.is_empty() && form::within_key(root_key, cand_key, true, form::platform_of(platform))
}

pub fn hold_above(hold_key: &str, own_key: &str, platform: i64) -> bool {
    within(hold_key, own_key, platform) && !within(own_key, hold_key, platform)
}

// ---------------------------------------------------------------- delivery marks
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra { Correction, Apply }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark { Nothing, First, Correction }

pub fn mark_delivered(delivered: bool, corrected: bool, correction_set: bool) -> Mark {
    if !delivered {
        return Mark::First;
    }
    if corrected && !correction_set {
        return Mark::Correction;
    }
    Mark::Nothing
}

pub fn mark_child_delivered(delivered: bool) -> bool { !delivered }

pub fn attempt_extra(delivered: bool, corrected: bool, correction_set: bool, apply_only: bool) -> Option<Extra> {
    if delivered && corrected && !correction_set {
        return Some(Extra::Correction);
    }
    if apply_only {
        return Some(Extra::Apply);
    }
    None
}

pub fn attempts_dropped(kept: usize) -> usize {
    if kept + 1 > 20 {
        return kept + 1 - 20;
    }
    0
}

// ---------------------------------------------------------------- receipts
fn lower_hex(c: u8) -> bool { (c >= 48 && c <= 57) || (c >= 97 && c <= 102) }

pub fn identifier_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 { return false; }
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if c != 45 { return false; }
        } else if !(lower_hex(c) || (c >= 65 && c <= 70)) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn same_ids(a: &Vec<String>, b: &Vec<String>) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn receipt_matches(text: &Option<String>, ids: &Vec<String>, send_text: &str, send_ids: &Vec<String>) -> bool {
    match text {
        Some(t) => {
            if t != send_text {
                return false;
            }
        }
        None => return false,
    }
    let mut j = 0;
    let mut i = 0;
    while i < ids.len() {
        if identifier_ok(&ids[i]) {
            if j >= send_ids.len() || ids[i] != send_ids[j] {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    j == send_ids.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recv { Missing, Part(usize), Turn(usize) }

pub fn received_request(turn_ids: &Vec<String>, has_merged: &Vec<bool>, merged_ids: &Vec<String>, merged_len: &Vec<usize>, id: &str) -> Recv {
    let mut flat = 0;
    let mut t = 0;
    while t < turn_ids.len() {
        if has_merged[t] {
            let m = merged_len[t];
            if m > merged_ids.len() - flat {
                return Recv::Missing;
            }
            let mut p = 0;
            while p < m {
                if merged_ids[flat + p] == id {
                    return Recv::Part(flat + p);
                }
                p += 1;
            }
            flat += m;
        } else if turn_ids[t] == id {
            return Recv::Turn(t);
        }
        t += 1;
    }
    Recv::Missing
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict { Run, Same, OtherContent, PreparedMismatch }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendFacts {
    pub stored_live: bool,
    pub stored_same: bool,
    pub state_live: bool,
    pub prepared_given: bool,
    pub prepared_same: bool,
    pub prior_found: bool,
    pub prior_same: bool,
    pub queued_found: bool,
    pub queued_same: bool,
}

pub fn judge_send(f: SendFacts) -> Verdict {
    if f.stored_live {
        if !f.stored_same {
            return Verdict::OtherContent;
        }
        if f.state_live {
            return Verdict::Same;
        }
    }
    if f.prepared_given && !f.prepared_same {
        return Verdict::PreparedMismatch;
    }
    if f.prior_found {
        if !f.prior_same {
            return Verdict::OtherContent;
        }
        return Verdict::Same;
    }
    if f.queued_found {
        if !f.queued_same {
            return Verdict::OtherContent;
        }
        return Verdict::Same;
    }
    Verdict::Run
}

// ---------------------------------------------------------------- child results
fn is_finished(delivered: &str, dropped: bool, keep: &str) -> bool {
    (!delivered.is_empty() && delivered != keep) || dropped
}

pub fn prune_child_results(ids: &Vec<String>, delivered: &Vec<String>, dropped: &Vec<bool>, keep: &str) -> Option<Vec<usize>> {
    let mut finished = 0;
    let mut i = 0;
    while i < ids.len() {
        if is_finished(&delivered[i], dropped[i], keep) {
            finished += 1;
        }
        i += 1;
    }
    if finished <= 50 {
        return None;
    }
    let to_cut = finished - 50;
    let mut cut: HashSet<&str> = HashSet::new();
    let mut taken = 0;
    i = 0;
    while i < ids.len() && taken < to_cut {
        if is_finished(&delivered[i], dropped[i], keep) {
            cut.insert(&ids[i]);
            taken += 1;
        }
        i += 1;
    }
    let mut out: Vec<usize> = Vec::with_capacity(ids.len());
    i = 0;
    while i < ids.len() {
        if !cut.contains(ids[i].as_str()) {
            out.push(i);
        }
        i += 1;
    }
    Some(out)
}

// ---------------------------------------------------------------- cross edits
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossKind { Both, Unsure, Command, Terminal, Temporary }

#[derive(Clone, Debug)]
pub struct Cross {
    pub session: String,
    pub turn: Option<String>,
    pub kind: CrossKind,
    pub title: String,
    pub paths: Vec<String>,
    pub more: Option<usize>,
    pub temporary: bool,
}

fn own(s: &str) -> String { s.to_string() }

fn copy_paths(paths: &Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < paths.len() {
        out.push(own(&paths[i]));
        i += 1;
    }
    out
}

fn copy_turn(turn: &Option<String>) -> Option<String> {
    match turn {
        Some(t) => Some(own(t)),
        None => None,
    }
}

fn copy_cross(c: &Cross) -> Cross {
    Cross { session: own(&c.session), turn: copy_turn(&c.turn), kind: c.kind, title: own(&c.title), paths: copy_paths(&c.paths), more: c.more, temporary: c.temporary }
}

fn same_line(a: &Cross, b: &Cross) -> bool {
    if a.session != b.session || a.kind != b.kind {
        return false;
    }
    match (&a.turn, &b.turn) {
        (Some(x), Some(y)) => x == y,
        (Some(_), None) => false,
        (None, Some(_)) => false,
        (None, None) => true,
    }
}

fn has_line(list: &Vec<Cross>, line: &Cross) -> bool {
    let mut j = 0;
    while j < list.len() {
        if same_line(&list[j], line) {
            return true;
        }
        j += 1;
    }
    false
}

pub fn merge_cross_edits(merged: Vec<Cross>, lines: &Vec<Cross>) -> Vec<Cross> {
    let mut out = merged;
    let mut i = 0;
    while i < lines.len() {
        if out.len() >= 50 {
            break;
        }
        if !has_line(&out, &lines[i]) {
            out.push(copy_cross(&lines[i]));
        }
        i += 1;
    }
    out
}

fn same_key(key: &str, slot_key: &str, platform: i64) -> bool {
    !hold_above(key, slot_key, platform) && !hold_above(slot_key, key, platform)
}

fn joined_byte(s: &str, h: &str, k: usize) -> u8 {
    if k < s.len() {
        return s.as_bytes()[k];
    }
    if k == s.len() {
        return 58;
    }
    h.as_bytes()[k - s.len() - 1]
}

fn joined_eq(s1: &str, h1: &str, s2: &str, h2: &str) -> bool {
    if s1.len() + h1.len() != s2.len() + h2.len() {
        return false;
    }
    let n = s1.len() + 1 + h1.len();
    let mut k = 0;
    while k < n {
        if joined_byte(s1, h1, k) != joined_byte(s2, h2, k) {
            return false;
        }
        k += 1;
    }
    true
}

fn dup_before(it_session: &Vec<String>, it_hold: &Vec<String>, i: usize) -> bool {
    let mut j = 0;
    while j < i {
        if joined_eq(&it_session[j], &it_hold[j], &it_session[i], &it_hold[i]) {
            return true;
        }
        j += 1;
    }
    false
}

fn first_with(it_session: &Vec<String>, sid: &str) -> Option<usize> {
    let mut j = 0;
    while j < it_session.len() {
        if it_session[j] == sid {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn offset_of(theirs_len: &Vec<usize>, i: usize) -> usize {
    let mut s: usize = 0;
    let mut k = 0;
    while k < i {
        let l = theirs_len[k];
        if l > 1073741824 - s {
            return 1073741824;
        }
        s += l;
        k += 1;
    }
    s
}

fn mine_first(mine: &Vec<String>, i: usize) -> bool {
    let mut j = 0;
    while j < i {
        if mine[j] == mine[i] {
            return false;
        }
        j += 1;
    }
    true
}

fn in_range(theirs: &Vec<String>, from: usize, to: usize, p: &str) -> bool {
    let mut j = from;
    while j < to {
        if theirs[j] == p {
            return true;
        }
        j += 1;
    }
    false
}

fn plain_line(kind: CrossKind, session: &str, title: &str, temporary: bool) -> Cross {
    Cross { session: own(session), turn: None, kind, title: own(title), paths: Vec::new(), more: None, temporary }
}

fn push_both(out: Vec<Cross>, mine: &Vec<String>, theirs: &Vec<String>, from: usize, to: usize, session: &str, hold: &str, title: &str) -> Vec<Cross> {
    let mut paths: Vec<String> = Vec::new();
    let mut total = 0;
    let mut k = 0;
    while k < mine.len() {
        if mine_first(mine, k) && in_range(theirs, from, to, &mine[k]) {
            total += 1;
            if total <= 5 {
                paths.push(own(&mine[k]));
            }
        }
        k += 1;
    }
    let mut res = out;
    if total == 0 {
        return res;
    }
    let mut more: Option<usize> = None;
    if total > 5 {
        more = Some(total - 5);
    }
    res.push(Cross { session: own(session), turn: Some(own(hold)), kind: CrossKind::Both, title: own(title), paths, more, temporary: false });
    res
}

fn peer_request(it_session: &Vec<String>, it_request: &Vec<bool>, it_key: &Vec<String>, sid: &str, slot_key: &str, platform: i64) -> Option<usize> {
    let mut j = 0;
    while j < it_session.len() {
        if it_session[j] == sid && it_request[j] && same_key(&it_key[j], slot_key, platform) {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn first_beside(it_key: &Vec<String>, slot_key: &str, platform: i64) -> Option<usize> {
    let mut j = 0;
    while j < it_key.len() {
        if same_key(&it_key[j], slot_key, platform) {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn session_temporary(it_session: &Vec<String>, it_temp: &Vec<bool>, it_peer_temp: &Vec<bool>, sid: &str) -> bool {
    let mut seen = false;
    let mut j = 0;
    while j < it_session.len() {
        if it_session[j] == sid {
            if it_temp[j] {
                return true;
            }
            if !seen {
                seen = true;
                if it_peer_temp[j] {
                    return true;
                }
            }
        }
        j += 1;
    }
    false
}

pub fn cross_lines(slot_key: &str, platform: i64, changed_no: bool, no_files: bool, uncertain: bool, mine: &Vec<String>,
                   it_session: &Vec<String>, it_hold: &Vec<String>, it_request: &Vec<bool>, it_terminal: &Vec<bool>, it_key: &Vec<String>,
                   it_temp: &Vec<bool>, it_peer_temp: &Vec<bool>, it_title: &Vec<String>, it_peer_ok: &Vec<bool>,
                   theirs: &Vec<String>, theirs_len: &Vec<usize>) -> Vec<Cross> {
    let n = it_session.len();
    let unchanged = changed_no && mine.is_empty() && no_files;
    let mut out: Vec<Cross> = Vec::new();
    let mut first_req: Option<usize> = None;
    let mut i = 0;
    while i < n {
        if !dup_before(it_session, it_hold, i) {
            let same = same_key(&it_key[i], slot_key, platform);
            let request = it_request[i];
            if request && same {
                if first_req.is_none() {
                    first_req = Some(i);
                }
            }
            if it_temp[i] || it_peer_temp[i] {
                if !unchanged && same {
                    out.push(plain_line(CrossKind::Temporary, &it_session[i], &it_title[i], true));
                }
            } else if !request && !it_terminal[i] {
                if !unchanged && same {
                    out.push(plain_line(CrossKind::Command, &it_session[i], &it_title[i], false));
                }
            } else if !request {
                if !unchanged && same {
                    out.push(plain_line(CrossKind::Terminal, &it_session[i], &it_title[i], false));
                }
            } else if it_peer_ok[i] {
                let from = offset_of(theirs_len, i);
                let l = theirs_len[i];
                if from <= theirs.len() && l <= theirs.len() - from {
                    out = push_both(out, mine, theirs, from, from + l, &it_session[i], &it_hold[i], &it_title[i]);
                }
            }
        }
        i += 1;
    }
    if uncertain {
        let mut at = first_req;
        if at.is_none() {
            at = first_beside(it_key, slot_key, platform);
        }
        if let Some(k) = at {
            if k < n {
                let sid = &it_session[k];
                if !sid.is_empty() {
                    let mut turn: Option<String> = None;
                    if let Some(p) = peer_request(it_session, it_request, it_key, sid, slot_key, platform) {
                        if p < n && !it_hold[p].is_empty() {
                            turn = Some(own(&it_hold[p]));
                        }
                    }
                    let mut title = String::new();
                    if let Some(t) = first_with(it_session, sid) {
                        if t < n {
                            title = own(&it_title[t]);
                        }
                    }
                    out.push(Cross { session: own(sid), turn, kind: CrossKind::Unsure, title, paths: Vec::new(), more: None, temporary: session_temporary(it_session, it_temp, it_peer_temp, sid) });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- mentioned files (text parts)
// the length of the JS white space char at t[k] (\s: 1, 2 or 3 bytes), 0 when none; the char must end by `hi`
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 { return 2; }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((0x80..=0x8A).contains(&e) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

fn is_digit(c: u8) -> bool { c >= 48 && c <= 57 }
fn alpha(c: u8) -> bool { (c >= 65 && c <= 90) || (c >= 97 && c <= 122) }
fn alnum(c: u8) -> bool { is_digit(c) || alpha(c) }

fn strip_line_end(t: &[u8], s: usize, e: usize) -> usize {
    let mut k = e;
    while k > s && is_digit(t[k - 1]) {
        k -= 1;
    }
    if k == e || k == s || t[k - 1] != 58 {
        return e;
    }
    let c1 = k - 1;
    let mut m = c1;
    while m > s && is_digit(t[m - 1]) {
        m -= 1;
    }
    if m < c1 && m > s && t[m - 1] == 58 {
        return m - 1;
    }
    c1
}

pub fn path_shaped(p: &str, windows: bool) -> bool {
    let b = p.as_bytes();
    let n = b.len();
    if n == 0 {
        return false;
    }
    let c0 = b[0];
    let re1 = c0 == 47 && n > 1 && b[1] != 47 && space_at(b, 1, n) == 0;
    if !windows {
        return re1;
    }
    let absolute = c0 == 47 || c0 == 92 || (n > 2 && alpha(c0) && b[1] == 58 && (b[2] == 47 || b[2] == 92));
    if !absolute {
        return false;
    }
    let re2 = n > 3 && alpha(c0) && b[1] == 58 && (b[2] == 47 || b[2] == 92) && b[3] != 47 && b[3] != 92 && space_at(b, 3, n) == 0;
    let re3 = n > 1 && c0 == 92 && b[1] == 92;
    re1 || re2 || re3
}

pub fn has_extension(p: &str) -> bool {
    let b = p.as_bytes();
    let n = b.len();
    let mut e = n;
    while e > 0 && alnum(b[e - 1]) {
        e -= 1;
    }
    if e == 0 || n - e < 1 || n - e > 10 {
        return false;
    }
    b[e - 1] == 46
}

pub fn is_network(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 2 && (b[0] == 47 || b[0] == 92) && (b[1] == 47 || b[1] == 92)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat { Folder, File, Missing, Unknown }

pub fn keep_found(found: Stat, ext: bool) -> bool {
    if found == Stat::Folder {
        return false;
    }
    if found == Stat::Missing && !ext {
        return false;
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decoded { Skip, Use, Fallback }

pub fn decoded_verdict(found: Stat) -> Decoded {
    if found == Stat::Folder {
        return Decoded::Skip;
    }
    if found == Stat::File {
        return Decoded::Use;
    }
    Decoded::Fallback
}

pub fn link_paths(reply: &str) -> Vec<String> {
    let t = reply.as_bytes();
    let n = t.len();
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < n {
        let mut next = i + 1;
        let mut hit = false;
        let mut a = i;
        let mut b = i;
        if t[i] == 93 && i + 1 < n && t[i + 1] == 40 {
            let j = i + 2;
            if j < n && t[j] == 60 {
                let mut k = j + 1;
                while k < n && t[k] != 62 && t[k] != 10 {
                    k += 1;
                }
                if k > j + 1 && k + 1 < n && t[k] == 62 && t[k + 1] == 41 {
                    hit = true;
                    a = j + 1;
                    b = k;
                    next = k + 2;
                }
            }
            if !hit {
                let mut k = j;
                while k < n && t[k] != 41 && space_at(t, k, n) == 0 {
                    k += 1;
                }
                if k > j && k < n && t[k] == 41 {
                    hit = true;
                    a = j;
                    b = k;
                    next = k + 1;
                }
            }
        } else if t[i] == 96 {
            let mut k = i + 1;
            while k < n && t[k] != 96 && t[k] != 10 {
                k += 1;
            }
            if k > i + 1 && k < n && t[k] == 96 {
                hit = true;
                a = i + 1;
                b = k;
                next = k + 1;
            }
        }
        if hit && a <= b && b <= n {
            let e = strip_line_end(t, a, b);
            if reply.is_char_boundary(a) && reply.is_char_boundary(e) {
                let p = &reply[a..e];
                if seen.insert(p) {
                    out.push(own(p));
                }
            }
        }
        i = next;
    }
    out
}

fn ws_before(t: &[u8], i: usize) -> bool {
    if space_at(t, i - 1, i) == 1 {
        return true;
    }
    if i >= 2 && space_at(t, i - 2, i) == 2 {
        return true;
    }
    i >= 3 && space_at(t, i - 3, i) == 3
}

fn class_before(t: &[u8], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    if ws_before(t, i) {
        return true;
    }
    let c = t[i - 1];
    if c == 40 || c == 91 || c == 123 || c == 58 {
        return true;
    }
    if i >= 3 {
        let a = t[i - 3];
        let b = t[i - 2];
        if a == 239 && b == 188 && (c == 136 || c == 187 || c == 154) {
            return true;
        }
        if a == 227 && b == 128 && (c == 140 || c == 142) {
            return true;
        }
    }
    false
}

fn drive_before(t: &[u8], i: usize) -> bool {
    if i < 2 || t[i - 1] != 58 || !alpha(t[i - 2]) {
        return false;
    }
    !(i >= 3 && alpha(t[i - 3]))
}

fn stop_at(t: &[u8], k: usize, n: usize) -> bool {
    if space_at(t, k, n) > 0 {
        return true;
    }
    let c = t[k];
    if c == 96 || c == 39 || c == 34 || c == 60 || c == 62 || c == 40 || c == 41 || c == 44 {
        return true;
    }
    k + 2 < n && c == 239 && t[k + 1] == 188 && (t[k + 2] == 136 || t[k + 2] == 137 || t[k + 2] == 140)
}

fn punct_end(t: &[u8], s: usize, e: usize) -> usize {
    let mut k = e;
    while k > s {
        let c = t[k - 1];
        if c == 46 || c == 44 || c == 59 || c == 58 || c == 33 || c == 63 || c == 41 {
            k -= 1;
        } else if k >= s + 3 && t[k - 3] == 227 && t[k - 2] == 128 && (t[k - 1] == 129 || t[k - 1] == 130 || t[k - 1] == 141 || t[k - 1] == 143) {
            k -= 3;
        } else {
            break;
        }
    }
    k
}

pub fn plain_paths(reply: &str) -> Vec<String> {
    let t = reply.as_bytes();
    let n = t.len();
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < n {
        let mut next = i + 1;
        let mut hit = false;
        if class_before(t, i) {
            let c = t[i];
            if c == 47 && !drive_before(t, i) {
                let mut k = i + 1;
                while k < n && !stop_at(t, k, n) {
                    k += 1;
                }
                if k > i + 1 {
                    hit = true;
                    next = k;
                }
            }
            if !hit && alpha(c) && i + 3 < n && t[i + 1] == 58 && (t[i + 2] == 92 || t[i + 2] == 47) {
                let mut k = i + 3;
                while k < n && !stop_at(t, k, n) {
                    k += 1;
                }
                if k > i + 3 {
                    hit = true;
                    next = k;
                }
            }
        }
        if hit && i < next && next <= n {
            let e = punct_end(t, i, next);
            if reply.is_char_boundary(i) && reply.is_char_boundary(e) {
                let p = &reply[i..e];
                if seen.insert(p) {
                    out.push(own(p));
                }
            }
        }
        i = next;
    }
    out
}

fn is_hangul(a: u8, b: u8, c: u8) -> bool {
    if c < 128 || c > 191 {
        return false;
    }
    if a == 234 {
        return b >= 176 && b <= 191;
    }
    if a == 235 || a == 236 {
        return b >= 128 && b <= 191;
    }
    a == 237 && b >= 128 && b <= 158 && (b < 158 || c <= 163)
}

pub fn hangul_stripped(raw: &str) -> Option<String> {
    let t = raw.as_bytes();
    let n = t.len();
    let mut e = n;
    while e >= 3 && is_hangul(t[e - 3], t[e - 2], t[e - 1]) {
        e -= 3;
    }
    if e == n || e == 0 || !raw.is_char_boundary(e) {
        return None;
    }
    Some(own(&raw[0..e]))
}

// ---------------------------------------------------------------- discovery
#[derive(Clone, Copy)]
pub enum Source { Mentioned, Changed }

pub struct MentionedFile {
    pub path: String,
    pub source: Source,
}

fn probe(path: &str) -> (Stat, bool, f64) {
    let (kind, is_file, mtime) = discovery_host::stat(path);
    let mut verdict = Stat::Unknown;
    if kind == 0 { verdict = Stat::Folder; }
    else if kind == 1 { verdict = Stat::File; }
    else if kind == 2 { verdict = Stat::Missing; }
    (verdict, is_file, f64::from_bits(mtime))
}

fn contains_path(files: &Vec<String>, path: &str) -> bool {
    let mut i = 0;
    while i < files.len() {
        if files[i] == path { return true; }
        i += 1;
    }
    false
}

fn changed_outside(path: &str, work: &str, started_at: f64, no_folder: bool) -> bool {
    if work.is_empty() || !started_at.is_finite() {
        return false;
    }
    let (_, is_file, mtime) = probe(path);
    is_file && (no_folder || !discovery_host::within(work, path)) && mtime >= started_at
}

fn viewable_candidates(raw: &str, stripped: &Option<String>) -> bool {
    use discovery_host::viewable;
    match stripped {
        Some(path) => viewable(raw) || viewable(path),
        None => viewable(raw),
    }
}

pub fn mentioned_files(reply: &str, windows: bool, work: &str, started_at: f64, no_folder: bool) -> Vec<MentionedFile> {
    use discovery_host::{decode, same, viewable};
    let links = link_paths(reply);
    let mut files = Vec::<String>::new();
    let mut extra = 0usize;
    let mut i = 0usize;
    while i < links.len() {
        let path = &links[i];
        i += 1;
        if files.len() >= 100 {
            if !(viewable(path) || path.as_bytes().contains(&b'%')) { continue; }
            extra += 1;
            if extra > 100 { continue; }
        }
        if !path_shaped(path, windows) || (!work.is_empty() && same(path, work)) { continue; }
        let (found, _, _) = probe(path);
        if found == Stat::Missing && !is_network(path) {
            let decoded = decode(path);
            if !decoded.is_empty() && path_shaped(&decoded, windows) && !is_network(&decoded)
                && (work.is_empty() || !same(&decoded, work))
            {
                let (decoded_found, _, _) = probe(&decoded);
                match decoded_verdict(decoded_found) {
                    Decoded::Skip => continue,
                    Decoded::Use => {
                        if !contains_path(&files, &decoded) { files.push(decoded); }
                        continue;
                    }
                    Decoded::Fallback => {}
                }
            }
        }
        if keep_found(found, has_extension(path)) && !contains_path(&files, path) {
            files.push(path.clone());
        }
    }
    let plain = plain_paths(reply);
    let mut seen = HashSet::<String>::new();
    let mut j = 0;
    while j < files.len() {
        seen.insert(files[j].clone());
        j += 1;
    }
    j = 0;
    while j < plain.len() {
        let raw = &plain[j];
        j += 1;
        let stripped = hangul_stripped(raw);
        if files.len() >= 100 {
            if !viewable_candidates(raw, &stripped) { continue; }
            extra += 1;
            if extra > 200 { continue; }
        }
        if path_shaped(raw, windows) && probe(raw).1 {
            if seen.insert(raw.clone()) { files.push(raw.clone()); }
        } else {
            match stripped {
                Some(path) => {
                    if path_shaped(&path, windows) && probe(&path).1 {
                        if seen.insert(path.clone()) { files.push(path); }
                    }
                }
                None => {}
            }
        }
    }
    let mut out = Vec::new();
    let mut k = 0;
    while k < files.len() {
        let path = &files[k];
        let source = if changed_outside(path, work, started_at, no_folder) { Source::Changed } else { Source::Mentioned };
        out.push(MentionedFile { path: path.clone(), source });
        k += 1;
    }
    out
}
