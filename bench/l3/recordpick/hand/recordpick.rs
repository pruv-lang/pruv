// LMAP-DQ / LMAP-AAA hand Rust (written first): Lair dc75b4738 src/backend/session-record-view.ts, `timeOf`, `pickDelegations`,
// `pickCompactions`, the anchor check of `readRecordScope` and the range lookup of `pickRecords`, with
// `RECORD_VIEW_RECENT_RESULTS` and `RESULT_AREA_MODES` of src/shared/turn-diff.ts as fns. Records are per-field slices
// (README.md "Entries"); the picks return indices into them in the original order, and pick_delegations walks the pointer
// rows itself. `iso_parse` / `digits` /
// `days_from_civil` are copied unchanged from bench/l3/isotime/hand/isotime.rs (the hand side of `ms_from_iso`).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

// pickDelegations' status / mode and pickCompactions' kind; the host maps any text outside the union to `Other`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status { Running, Completed, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode { Research, Generate, Check, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompKind { Summary, Other }

// an anchor range of turn positions, both ends included
#[derive(Clone, Copy)]
pub struct Span {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone)]
pub struct Deleg {
    pub turn_id: String,
    pub id: String,
    pub direct: bool,
    pub status: Status,
    pub mode: Mode,
    pub completed_ms: Option<i64>,
    pub has_result: bool,
    pub undelivered: bool,
    pub correction_pending: bool,
    pub apply_scheduled: bool,
    pub pending_approval: bool,
}

#[derive(Clone)]
pub struct Comp {
    pub after_turn_id: Option<String>,
    pub covers_turn_id: Option<String>,
    pub status: Status,
    pub kind: CompKind,
    pub restart: bool,
    pub completed_ms: Option<i64>,
}

// RECORD_VIEW_RECENT_RESULTS (turn-diff.ts:31)
pub fn recent_results() -> usize {
    3
}

// RESULT_AREA_MODES (turn-diff.ts:33)
pub fn recent_mode(m: Mode) -> bool {
    m == Mode::Research || m == Mode::Generate || m == Mode::Check
}

// timeOf: `at ? Date.parse(at) : NaN`, NaN -> -Infinity (None, below every time)
pub fn time_of(at: Option<&str>) -> Option<i64> {
    match at {
        None => None,
        Some(s) => {
            if s.is_empty() {
                return None;
            }
            iso_parse(s)
        }
    }
}

// the UTF-16 length of a UTF-8 text: one unit per non-continuation byte, two for a 4-byte lead
fn utf16_len(s: &str) -> usize {
    let b = s.as_bytes();
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] & 0xC0 != 0x80 {
            n += 1;
        }
        if b[i] >= 0xF0 {
            n += 1;
        }
        i += 1;
    }
    n
}

// readRecordScope's `ok`: a non-empty string of at most 200 UTF-16 units
fn anchor_item_ok(s: &str) -> bool {
    !s.is_empty() && utf16_len(s) <= 200
}

pub fn anchor_ok(a: &str, b: &str) -> bool {
    anchor_item_ok(a) && anchor_item_ok(b)
}

// the first index of `id` in `ids` (findIndex)
fn find_index(ids: &[String], id: &str) -> Option<usize> {
    let mut k = 0;
    while k < ids.len() {
        if ids[k] == id {
            return Some(k);
        }
        k += 1;
    }
    None
}

// pickRecords' anchor lookup: None when either id is missing or from > to
pub fn anchor_range(all_turn_ids: &[String], a: &str, b: &str) -> Option<Span> {
    match find_index(all_turn_ids, a) {
        None => None,
        Some(from) => match find_index(all_turn_ids, b) {
            None => None,
            Some(to) => {
                if from <= to {
                    return Some(Span { from, to });
                }
                None
            }
        },
    }
}

// a time takes a slot that is empty or holds an earlier time (a tie keeps the held, earlier record)
fn beats(t: i64, held: Option<i64>) -> bool {
    match held {
        None => true,
        Some(u) => t > u,
    }
}

// the record in the slot has this id
fn same_id(items: &[Deleg], slot: Option<usize>, id: &str) -> bool {
    match slot {
        None => false,
        Some(r) => items[r].id == id,
    }
}

// pickDelegations over the visible turns (shown + the anchor range of all_turn_ids)
pub fn pick_delegations(shown_turn_ids: &[String], all_turn_ids: &[String], range: Option<Span>, items: &[Deleg],
                        queue_delivery: &Vec<Vec<String>>, shown_ptrs: &Vec<Vec<String>>,
                        turn_ptrs: &Vec<Vec<String>>) -> Vec<usize> {
    let mut visible: HashSet<String> = HashSet::new();
    let mut w = 0;
    while w < shown_turn_ids.len() {
        visible.insert(shown_turn_ids[w].to_owned());
        w += 1;
    }
    if let Some(s) = range {
        let mut u = s.from;
        while u <= s.to {
            visible.insert(all_turn_ids[u].to_owned());
            u += 1;
        }
    }
    // pointed ids: every queue entry's delivery, then the pointer row of each shown turn and of each turn in the range
    // (a turn's row is its delivery.delegationIds then each steer's delivery)
    let mut pointed: HashSet<String> = HashSet::new();
    let mut qi = 0;
    while qi < queue_delivery.len() {
        let qrow = &queue_delivery[qi];
        let mut qk = 0;
        while qk < qrow.len() {
            pointed.insert(qrow[qk].to_owned());
            qk += 1;
        }
        qi += 1;
    }
    let mut si = 0;
    while si < shown_ptrs.len() {
        let srow = &shown_ptrs[si];
        let mut sk = 0;
        while sk < srow.len() {
            pointed.insert(srow[sk].to_owned());
            sk += 1;
        }
        si += 1;
    }
    if let Some(s) = range {
        let mut ti = s.from;
        while ti <= s.to {
            let trow = &turn_ptrs[ti];
            let mut tk = 0;
            while tk < trow.len() {
                pointed.insert(trow[tk].to_owned());
                tk += 1;
            }
            ti += 1;
        }
    }
    // the recent_results() latest completed result delegations, ties keep the earlier one (stable sort)
    let n = items.len();
    let mut r0: Option<usize> = None;
    let mut r1: Option<usize> = None;
    let mut r2: Option<usize> = None;
    let mut t0: Option<i64> = None;
    let mut t1: Option<i64> = None;
    let mut t2: Option<i64> = None;
    let mut i = 0;
    while i < n {
        let d = &items[i];
        if d.status == Status::Completed && recent_mode(d.mode) && d.has_result {
            match d.completed_ms {
                Some(t) => {
                    if beats(t, t0) {
                        r2 = r1;
                        t2 = t1;
                        r1 = r0;
                        t1 = t0;
                        r0 = Some(i);
                        t0 = Some(t);
                    } else if beats(t, t1) {
                        r2 = r1;
                        t2 = t1;
                        r1 = Some(i);
                        t1 = Some(t);
                    } else if beats(t, t2) {
                        r2 = Some(i);
                        t2 = Some(t);
                    }
                }
                None => {}
            }
        }
        i += 1;
    }
    let mut out: Vec<usize> = Vec::new();
    let mut j = 0;
    while j < n {
        let d = &items[j];
        if d.direct || d.status == Status::Running || d.undelivered
            || same_id(items, r0, &d.id) || same_id(items, r1, &d.id) || same_id(items, r2, &d.id)
            || d.correction_pending || d.apply_scheduled || d.pending_approval
            || visible.contains(d.turn_id.as_str()) || pointed.contains(d.id.as_str()) {
            out.push(j);
        }
        j += 1;
    }
    out
}

// pickCompactions over the visible turns (shown + the anchor range of all_turn_ids)
pub fn pick_compactions(shown_turn_ids: &[String], all_turn_ids: &[String], range: Option<Span>, items: &[Comp]) -> Vec<usize> {
    let mut visible: HashSet<String> = HashSet::new();
    let mut w = 0;
    while w < shown_turn_ids.len() {
        visible.insert(shown_turn_ids[w].to_owned());
        w += 1;
    }
    if let Some(s) = range {
        let mut q = s.from;
        while q <= s.to {
            visible.insert(all_turn_ids[q].to_owned());
            q += 1;
        }
    }
    let mut position: HashMap<String, usize> = HashMap::new();
    let nt = all_turn_ids.len();
    let mut t = 0;
    while t < nt {
        position.insert(all_turn_ids[t].to_owned(), t);
        t += 1;
    }
    let n = items.len();
    // the furthest position of a completed restart record
    let mut restart_at: Option<usize> = None;
    let mut i = 0;
    while i < n {
        let x = &items[i];
        if x.restart && x.status == Status::Completed {
            match &x.after_turn_id {
                Some(after) => {
                    if !after.is_empty() {
                        if let Some(&p) = position.get(after.as_str()) {
                            match restart_at {
                                None => restart_at = Some(p),
                                Some(r) => {
                                    if p > r {
                                        restart_at = Some(p);
                                    }
                                }
                            }
                        }
                    }
                }
                None => {}
            }
        }
        i += 1;
    }
    // the first record with the latest completion time
    let mut latest: Option<usize> = None;
    let mut latest_ms: Option<i64> = None;
    let mut c = 0;
    while c < n {
        match items[c].completed_ms {
            Some(at) => {
                if beats(at, latest_ms) {
                    latest = Some(c);
                    latest_ms = Some(at);
                }
            }
            None => {}
        }
        c += 1;
    }
    let mut out: Vec<usize> = Vec::new();
    let mut j = 0;
    while j < n {
        let x = &items[j];
        let mut keep = j + 1 == n || x.status == Status::Running;
        if let Some(l) = latest {
            if l == j {
                keep = true;
            }
        }
        if !keep {
            match &x.after_turn_id {
                None => keep = true,
                Some(after) => {
                    if after.is_empty() {
                        keep = true;
                    } else {
                        match position.get(after.as_str()) {
                            None => keep = true,
                            Some(&p) => {
                                let done = x.status == Status::Completed;
                                if visible.contains(after.as_str()) {
                                    keep = true;
                                }
                                if let Some(r) = restart_at {
                                    if x.restart && done && p == r {
                                        keep = true;
                                    }
                                }
                                if x.kind == CompKind::Summary && done && nt > 0 {
                                    if after == &all_turn_ids[nt - 1] {
                                        keep = true;
                                    }
                                    match &x.covers_turn_id {
                                        Some(covers) => {
                                            if covers == &all_turn_ids[nt - 1] {
                                                keep = true;
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if keep {
            out.push(j);
        }
        j += 1;
    }
    out
}
