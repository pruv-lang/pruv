use std::collections::{HashMap, HashSet};
// Read projections. Blockers refer to the original session by stable row index.
#[derive(Clone)]
pub struct Write {
    pub outcome: bool,
    pub unknown: Vec<bool>,
}
#[derive(Clone)]
pub struct Delegation {
    pub id: String,
    pub mode: String,
    pub status: String,
    pub task: String,
    pub origin: Option<String>,
    pub process: Option<String>,
    pub released: Option<String>,
    pub delivered: Option<String>,
    pub corrected: Option<String>,
    pub correction_delivery: Option<String>,
    pub canceled: bool,
    pub restart: bool,
    pub interruption: Option<String>,
    pub result: Option<String>,
    pub has_result: bool,
    pub archived_result: bool,
    pub write: Option<Write>,
}
#[derive(Clone)]
pub struct Queued {
    pub state: String,
    pub stuck: Option<String>,
    pub delivery: Vec<String>,
    pub has_delivery: bool,
    pub text: String,
    pub attachments: usize,
    pub metadata: String,
}
#[derive(Clone)]
pub struct Steer {
    pub status: String,
    pub delivery: Vec<String>,
}
#[derive(Clone)]
pub struct Ask {
    pub next: String,
    pub metadata: String,
}
#[derive(Clone)]
pub struct Turn {
    pub id: String,
    pub status: String,
    pub steers: Vec<Steer>,
    pub ask: Option<Ask>,
}
#[derive(Clone)]
pub struct Session {
    pub items: Vec<Delegation>,
    pub queue: Vec<Queued>,
    pub turns: Vec<Turn>,
}
#[derive(Clone)]
pub struct Blockers {
    pub running: Vec<usize>,
    pub waiting: Vec<usize>,
    pub notices: Vec<usize>,
    pub parked: Vec<usize>,
}
#[derive(Clone)]
pub struct Language {
    pub korean: bool,
    pub keys: Vec<String>,
    pub escaped: Vec<String>,
}

fn present(s: &Option<String>) -> bool {
    s.as_ref().is_some_and(|v| !v.is_empty())
}
fn is(s: &Option<String>, v: &str) -> bool {
    s.as_deref() == Some(v)
}
pub fn write_settled(item: Option<&Delegation>) -> bool {
    item.is_some_and(settled_write)
}
fn settled_write(d: &Delegation) -> bool {
    d.mode == "write"
        && d.write
            .as_ref()
            .is_some_and(|w| w.outcome || w.unknown.iter().any(|x| *x))
}
fn pending(d: &Delegation) -> bool {
    !d.canceled
        && (!present(&d.delivered) || d.corrected.is_some() && d.correction_delivery.is_none())
}
fn undelivered(d: &Delegation, flight: bool) -> bool {
    d.status != "running" && (d.status != "interrupted" || d.restart) && pending(d) && !flight
}
fn auto_queued(q: &Queued) -> bool {
    q.state == "pending" || q.state == "waiting" && !present(&q.stuck)
}
fn live(t: &Turn) -> bool {
    matches!(
        t.status.as_str(),
        "running" | "waiting-approval" | "stopping"
    )
}
fn partial(d: &Delegation) -> bool {
    present(&d.result) || d.has_result || d.archived_result
}

enum Group {
    Skip,
    Running,
    Waiting,
    Notice,
    Parked,
}
fn group(
    d: &Delegation,
    auto: &HashSet<&str>,
    listed: &HashSet<&str>,
    flight: &HashSet<&str>,
    unconfirmed: &HashSet<&str>,
) -> Group {
    use Group::*;
    if is(&d.origin, "direct") {
        return Skip;
    }
    if d.status == "running" {
        return Running;
    }
    if d.status == "unknown" && d.mode != "write" {
        if !is(&d.process, "gone") && !present(&d.released) {
            return Running;
        }
        return if !present(&d.delivered) { Notice } else { Skip };
    }
    let id = d.id.as_str();
    let flying = flight.contains(id);
    if d.mode == "write" {
        if settled_write(d) || present(&d.delivered) {
            return Skip;
        }
        return if d.status == "interrupted"
            || undelivered(d, flying)
            || flying
            || unconfirmed.contains(id)
        {
            Waiting
        } else {
            Skip
        };
    }
    if !pending(d) {
        return Skip;
    }
    let on_auto = auto.contains(id) || flying;
    if d.status == "interrupted" {
        if d.restart && is(&d.interruption, "app-exit") && !partial(d) {
            return Notice;
        }
        if on_auto {
            return Waiting;
        }
        return if listed.contains(id) || unconfirmed.contains(id) {
            Parked
        } else {
            Notice
        };
    }
    if on_auto {
        Waiting
    } else if undelivered(d, flying) {
        Parked
    } else {
        Skip
    }
}
fn wait_at(rows: &mut Vec<usize>, old: Option<usize>, i: usize) {
    if let Some(k) = old {
        rows[k] = i
    } else {
        rows.push(i)
    }
}
pub fn restart_blockers(s: &Session) -> Blockers {
    let (mut auto, mut listed, mut flight, mut unconfirmed) = (
        HashSet::new(),
        HashSet::new(),
        HashSet::new(),
        HashSet::new(),
    );
    for q in &s.queue {
        for id in &q.delivery {
            listed.insert(id.as_str());
            if auto_queued(q) {
                auto.insert(id.as_str());
            }
        }
    }
    for t in &s.turns {
        for st in &t.steers {
            if st.status == "delivered" {
                continue;
            }
            let active = live(t);
            for id in &st.delivery {
                unconfirmed.insert(id.as_str());
                if active {
                    flight.insert(id.as_str());
                }
            }
        }
    }
    let (mut slots, mut settled) = (HashMap::new(), HashSet::new());
    let (mut running, mut waiting, mut notices, mut parked) = (vec![], vec![], vec![], vec![]);
    for (i, d) in s.items.iter().enumerate() {
        let id = d.id.as_str();
        match group(d, &auto, &listed, &flight, &unconfirmed) {
            Group::Skip => (),
            Group::Running => running.push(i),
            Group::Notice => {
                notices.push(i);
                settled.insert(id);
            }
            Group::Parked => {
                parked.push(i);
                settled.insert(id);
            }
            Group::Waiting => {
                let old = slots.get(id).copied();
                if old.is_none() {
                    slots.insert(id, waiting.len());
                }
                wait_at(&mut waiting, old, i);
            }
        }
    }
    for q in &s.queue {
        for id in &q.delivery {
            if let Some((i, d)) = s.items.iter().enumerate().find(|(_, d)| d.id == *id) {
                if is(&d.origin, "direct")
                    || settled.contains(id.as_str())
                    || settled_write(d)
                    || !undelivered(d, flight.contains(id.as_str()))
                {
                    continue;
                }
                if d.mode == "write" || auto_queued(q) {
                    let old = slots.get(id.as_str()).copied();
                    if old.is_none() {
                        slots.insert(id.as_str(), waiting.len());
                    }
                    wait_at(&mut waiting, old, i);
                }
            }
        }
    }
    Blockers {
        running,
        waiting,
        notices,
        parked,
    }
}
// JS whitespace and Markdown prefixes shared with browserappr.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

/// JS `trim()`.
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_at(b, lo);
        if w == 0 {
            break;
        }
        lo += w;
    }
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 {
            break;
        }
        hi -= w;
    }
    &t[lo..hi]
}

/// Byte count of the markdown prefix `#{1,6}\s+`, `[-*>]\s+` or `\d+\.\s+` of a trimmed line, 0 if none.
fn md_prefix(t: &[u8]) -> usize {
    let n = t.len();
    if n == 0 {
        return 0;
    }
    let c = t[0];
    let mut k = 0;
    if c == b'#' {
        while k < n && k < 7 && t[k] == b'#' {
            k += 1;
        }
        if k > 6 {
            return 0;
        }
    } else if c == b'-' || c == b'*' || c == b'>' {
        k = 1;
    } else if c.is_ascii_digit() {
        while k < n && t[k].is_ascii_digit() {
            k += 1;
        }
        if k >= n || t[k] != b'.' {
            return 0;
        }
        k += 1;
    } else {
        return 0;
    }
    if k >= n {
        return 0;
    }
    if space_at(t, k) == 0 {
        return 0;
    }
    while k < n {
        let w = space_at(t, k);
        if w == 0 {
            break;
        }
        k += w;
    }
    k
}

fn stripped(line: &str) -> &str {
    &line[md_prefix(line.as_bytes())..]
}

#[path = "../keyredact/hand/keyredact.rs"]
mod keyredact;

fn cut(text: &str, mut left: usize) -> usize {
    for (i, c) in text.char_indices() {
        if c.len_utf16() > left {
            return i;
        }
        left -= c.len_utf16();
    }
    text.len()
}
fn first_line(out: &mut String, text: &str, l: &Language) {
    let masked = keyredact::redact_provider_keys(text, &l.keys, &l.escaped);
    for raw in masked.split('\n') {
        let line = trimmed(raw);
        if line.is_empty() {
            continue;
        }
        let clean = stripped(line).replace("**", "");
        let plain = trimmed(&clean);
        let end = cut(plain, 60);
        out.push_str(&plain[..end]);
        if end < plain.len() {
            out.push_str("…");
        }
        return;
    }
}
fn label(out: &mut String, ko: bool, parked: bool, unknown: bool, has: bool) {
    if parked && ko {
        out.push_str("결과가 아직 전달되지 않은 위임(결과는 이전 대화의 위임 카드에 남아 있음. 그 대화에 멈춘 전달이 있으면 사람이 이어서 실행해 그 대화로 받을 수 있음): ");
    } else if parked {
        out.push_str("Delegation whose result has not been delivered (the result remains in the previous chat's delegation card; if that chat has a paused delivery, a person can resume it to receive the result there): ");
    } else if unknown && ko && has {
        out.push_str(
            "결과를 알 수 없는 위임(프로세스는 없음, 출력 일부가 위임 카드에 남아 있음): ",
        );
    } else if unknown && ko {
        out.push_str("결과를 알 수 없는 위임(프로세스는 없음, 종료 기록 없음): ");
    } else if unknown && has {
        out.push_str("Delegation with unknown result (process is gone, partial output remains in the delegation card): ");
    } else if unknown {
        out.push_str("Delegation with unknown result (process is gone, no end record): ");
    } else if ko && has {
        out.push_str("중단된 위임(출력 일부가 위임 카드에 남아 있음): ");
    } else if ko {
        out.push_str("앱 종료로 중단된 위임(결과 없음): ");
    } else if has {
        out.push_str("Interrupted delegation (partial output remains in the delegation card): ");
    } else {
        out.push_str("Delegation interrupted by app exit (no result): ");
    }
}
fn append_line(out: &mut String, d: &Delegation, parked: bool, l: &Language) {
    label(out, l.korean, parked, d.status == "unknown", partial(d));
    if parked {
        out.push_str(&d.id)
    } else {
        out.push_str(&d.id[..cut(&d.id, 8)])
    }
    out.push_str(" ");
    first_line(out, &d.task, l);
    out.push_str("\n");
}
fn lines(
    s: &Session,
    b: &Blockers,
    l: &Language,
    known: &HashSet<&str>,
    next: Option<&str>,
) -> String {
    let mut out = String::new();
    for &i in &b.notices {
        if let Some(d) = s.items.get(i) {
            if !known.contains(d.id.as_str()) {
                append_line(&mut out, d, false, l);
            }
        }
    }
    for &i in &b.parked {
        if let Some(d) = s.items.get(i) {
            if !next.is_some_and(|n| n.contains(&d.id)) {
                append_line(&mut out, d, true, l);
            }
        }
    }
    if !out.is_empty() {
        out.push_str("\n");
    }
    out
}
pub fn restart_notice_lines(s: &Session, b: &Blockers, l: &Language) -> String {
    lines(s, b, l, &HashSet::new(), None)
}
pub fn ask_with_fresh_notices(
    s: &Session,
    b: &Blockers,
    l: &Language,
    a: &Ask,
    known: &[String],
) -> Option<Ask> {
    let mut ids = HashSet::new();
    for id in known {
        ids.insert(id.as_str());
    }
    let mut next = lines(s, b, l, &ids, Some(&a.next));
    if next.is_empty() {
        return None;
    }
    next.push_str(&a.next);
    Some(Ask {
        next,
        metadata: a.metadata.clone(),
    })
}
pub fn prepare_save(s: &Session, turn_id: &str, a: &Ask) -> Session {
    let mut copy = s.clone();
    for t in &mut copy.turns {
        if t.id == turn_id {
            t.ask = Some(a.clone());
            break;
        }
    }
    copy
}
fn notice_ids<'a>(s: &Session, noticed: &'a [String]) -> HashSet<&'a str> {
    let b = restart_blockers(s);
    let mut current = HashSet::new();
    for i in b.notices {
        if let Some(d) = s.items.get(i) {
            current.insert(d.id.as_str());
        }
    }
    let mut ids = HashSet::new();
    for id in noticed {
        if current.contains(id.as_str()) {
            ids.insert(id.as_str());
        }
    }
    ids
}
fn keep(q: &mut Queued, ids: &HashSet<&str>) -> bool {
    let mut w = 0;
    for i in 0..q.delivery.len() {
        if !ids.contains(q.delivery[i].as_str()) {
            if w < i {
                q.delivery.swap(w, i);
            }
            w += 1;
        }
    }
    if w == q.delivery.len() {
        return true;
    }
    q.delivery.truncate(w);
    if w > 0 {
        return true;
    }
    q.has_delivery = false;
    !q.text.is_empty() || q.attachments != 0
}
fn settle_queue(queue: &mut Vec<Queued>, ids: &HashSet<&str>) {
    let mut w = 0;
    for i in 0..queue.len() {
        if keep(&mut queue[i], ids) {
            if w < i {
                queue.swap(w, i);
            }
            w += 1;
        }
    }
    queue.truncate(w);
}
pub fn settle_restart_notices(s: &mut Session, noticed: &[String], turn_id: &str) {
    let ids = notice_ids(s, noticed);
    if ids.is_empty() {
        return;
    }
    for d in &mut s.items {
        if ids.contains(d.id.as_str()) {
            d.delivered = Some(turn_id.to_owned());
        }
    }
    settle_queue(&mut s.queue, &ids);
}
pub trait Store {
    fn save(&mut self, copy: &Session) -> Option<String>;
}
pub fn save_restart_ask(
    store: &mut impl Store,
    s: &Session,
    turn_id: &str,
    a: &Ask,
) -> Option<String> {
    store.save(&prepare_save(s, turn_id, a))
}
