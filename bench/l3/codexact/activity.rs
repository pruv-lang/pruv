// Live commentary and reasoning. A timer holds a slot index, never a copy of a growing draft.
#[path = "hand/codexact.rs"]
mod root;
use std::collections::HashMap;
#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Note,
    Reason,
    Message,
    Summary,
    Tick,
    Close,
}
pub struct Event {
    pub method: Method,
    pub id: String,
    pub phase: String,
    pub text: String,
    pub summary: Vec<String>,
    pub index: i64,
    pub done: bool,
    pub now: i64,
    pub start: i64,
    pub end: i64,
}
pub struct Row {
    pub id: String,
    pub note: bool,
    pub title: String,
    pub detail: String,
    pub truncated: bool,
    pub start: i64,
    pub end: i64,
    pub dropped: bool,
}
struct Part {
    text: String,
    split: bool,
}
struct Limits {
    starts: usize,
    commentary: usize,
    drafts: usize,
    summaries: usize,
    dropped: usize,
}
struct Slot {
    id: String,
    note: bool,
    collecting: bool,
    draft: String,
    split: bool,
    parts: Vec<Part>,
    body: String,
    start: i64,
    end: i64,
    sent: i64,
    timer: i64,
    visible: bool,
    dropped: bool,
}
fn time(ms: i64, now: i64) -> i64 {
    if ms > 0 && ms < 8640000000000000 {
        ms
    } else {
        now
    }
}
// True when a split pair filled the last raw slot. Later deltas cannot reuse it.
fn extend(dst: &mut String, delta: &str) -> bool {
    let mut units = dst.encode_utf16().count();
    if units > 4000 {
        let mut seen = 0;
        let mut stop = 0;
        let mut split = false;
        for (i, c) in dst.char_indices() {
            seen += c.len_utf16();
            if seen > 4000 {
                split = seen == 4001 && c.len_utf16() == 2;
                break;
            }
            stop = i + c.len_utf8();
        }
        dst.truncate(stop);
        return split;
    }
    if units == 4000 {
        return false;
    }
    for c in delta.chars() {
        units += c.len_utf16();
        if units > 4000 {
            return units == 4001 && c.len_utf16() == 2;
        }
        dst.push(c);
    }
    false
}
fn reason(parts: &[Part], summary: &[String], done: bool) -> String {
    let mut body = String::new();
    if done && !summary.is_empty() {
        for text in summary {
            if !text.is_empty() {
                if !body.is_empty() {
                    body.push_str("\n\n");
                }
                body.push_str(text);
            }
        }
    } else {
        for part in parts {
            if !part.text.is_empty() {
                if !body.is_empty() {
                    body.push_str("\n\n");
                }
                body.push_str(&part.text);
            }
        }
    }
    root::message_body(&body, "", true)
}
fn update(s: &mut Slot, e: &Event, limits: &mut Limits) -> bool {
    if e.method == Method::Note {
        if e.phase != "commentary" {
            return false;
        }
        if e.done {
            if s.collecting && limits.commentary > 0 {
                limits.commentary = limits.commentary - 1;
            }
            s.collecting = false;
        } else if !s.collecting && limits.commentary < 10000 {
            limits.commentary = limits.commentary + 1;
            s.collecting = true;
        }
        let body = root::message_body(&e.text, &s.draft, e.done);
        if e.done {
            if s.draft.len() > 0 && limits.drafts > 0 {
                limits.drafts = limits.drafts - 1;
            }
            s.draft = String::new();
            s.split = false;
        } else if root::draft_replace(false, &body, s.split, &s.draft, limits.drafts) {
            if s.draft.len() == 0 && limits.drafts < 10000 {
                limits.drafts = limits.drafts + 1;
            }
            s.draft = e.text.clone();
            s.split = false;
        }
        if body.is_empty() {
            return false;
        }
        s.body = body;
        s.note = true;
    } else if e.method == Method::Message {
        if !s.collecting || e.text.is_empty() {
            return false;
        }
        if s.draft.len() == 0 && limits.drafts < 100000 {
            limits.drafts = limits.drafts + 1;
        }
        if !s.split {
            s.split = extend(&mut s.draft, &e.text);
        }
        let body = root::message_body(&s.draft, "", true);
        if body.is_empty() {
            return false;
        }
        s.body = body;
        s.note = true;
    } else {
        if e.method == Method::Summary {
            if e.index < 0 || e.index > 100 || e.text.is_empty() {
                return false;
            }
            if s.parts.is_empty() {
                if limits.summaries >= 1000 {
                    return false;
                }
                limits.summaries = limits.summaries + 1;
            }
            while s.parts.len() <= e.index as usize {
                s.parts.push(Part {
                    text: String::new(),
                    split: false,
                });
            }
            let p = &mut s.parts[e.index as usize];
            if !p.split {
                p.split = extend(&mut p.text, &e.text);
            }
        }
        let body = reason(&s.parts, &e.summary, e.done);
        if e.done {
            if s.parts.len() > 0 && limits.summaries > 0 {
                limits.summaries = limits.summaries - 1;
            }
            s.parts = Vec::new();
        }
        if body.is_empty() {
            return false;
        }
        s.body = body;
        s.note = false;
    }
    s.end = if e.done { time(e.end, e.now) } else { 0 };
    true
}
fn flush(s: &mut Slot, now: i64) -> Row {
    s.timer = 0;
    s.sent = now;
    let n = if s.note || root::text_entry_needs_detail(&s.body) {
        root::head_len(&s.body)
    } else {
        0
    };
    Row {
        id: s.id.clone(),
        note: s.note,
        title: root::title(&s.body),
        detail: s.body[..n].to_owned(),
        truncated: n > 0 && n < s.body.len(),
        start: s.start,
        end: s.end,
        dropped: s.dropped,
    }
}
pub fn activity_stream(events: &[Event]) -> Vec<Row> {
    let mut slots = Vec::<Slot>::new();
    let mut by_id = HashMap::<String, usize>::new();
    let mut out = Vec::new();
    let mut visible = Vec::<usize>::new();
    let mut limits = Limits {
        starts: 0,
        commentary: 0,
        drafts: 0,
        summaries: 0,
        dropped: 0,
    };
    let mut sequence = 0;
    for e in events {
        if e.method == Method::Close {
            for &ix in &visible {
                let slot = &mut slots[ix];
                if slot.visible && slot.note && slot.end == 0 {
                    slot.end = e.now;
                    out.push(flush(slot, e.now));
                }
            }
            break;
        }
        if e.method == Method::Tick {
            for _ in 0..visible.len() {
                let mut next = slots.len();
                let mut first = i64::MAX;
                let mut sent = i64::MAX;
                for &i in &visible {
                    let s = &slots[i];
                    if s.timer > 0 && (s.sent, s.timer) < (sent, first) && e.now - s.sent >= 200 {
                        next = i;
                        first = s.timer;
                        sent = s.sent;
                    }
                }
                if next == slots.len() {
                    break;
                }
                out.push(flush(&mut slots[next], e.now));
            }
            continue;
        }
        if !root::item_accept(&e.id) {
            continue;
        }
        let i = match by_id.get(&e.id) {
            Some(&i) => i,
            None => {
                if e.method == Method::Message {
                    continue;
                }
                let i = slots.len();
                by_id.insert(e.id.clone(), i);
                slots.push(Slot {
                    id: e.id.clone(),
                    note: false,
                    collecting: false,
                    draft: String::new(),
                    split: false,
                    parts: Vec::new(),
                    body: String::new(),
                    start: 0,
                    end: 0,
                    sent: 0,
                    timer: 0,
                    visible: false,
                    dropped: false,
                });
                i
            }
        };
        let s = &mut slots[i];
        if s.dropped {
            continue;
        }
        if !e.done
            && matches!(e.method, Method::Note | Method::Reason)
            && s.start == 0
            && limits.starts < 10000
        {
            limits.starts += 1;
            s.start = time(e.start, e.now);
        }
        if !update(s, e, &mut limits) {
            continue;
        }
        if s.start == 0 {
            s.start = time(if e.start != -1 { e.start } else { e.end }, e.now);
        }
        if !s.visible {
            if visible.len() >= 200 {
                if limits.dropped < 10000 {
                    s.dropped = true;
                    limits.dropped += 1;
                }
                let mut row = flush(s, e.now);
                row.dropped = true;
                out.push(row);
                continue;
            }
            s.visible = true;
            visible.push(i);
        }
        if e.done || e.method == Method::Reason || e.now - s.sent >= 200 {
            out.push(flush(s, e.now));
        } else if s.timer == 0 {
            sequence += 1;
            s.timer = sequence;
        }
    }
    out
}
