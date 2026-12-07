// Hand Rust for Lair composer-sources.ts (c324aeda): the per-session attachment source table, its tab index,
// prune by live ids / live sessions, tab change marks and the chip key text. The host keeps the `Sources` value and
// passes it back; `watchTabs` / unwatch / scheduleRender stay on the host (`has_any` and `tab_change.changed` are
// the two facts it acts on). One flat table replaces the nested Map + tab index: rows keep the TS Map order per session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind { Tab, Selection, Pick }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceMark { Changed, Closed }

#[derive(Clone, Debug)]
pub struct SourceRow {
    pub session: String,
    pub attachment: String,
    pub kind: SourceKind,
    pub tab_id: String,
    pub url: String,
    pub title: String,
    pub mark: Option<SourceMark>,
}

#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub rows: Vec<SourceRow>,
}

pub struct TabChangeOut {
    pub rows: Vec<SourceRow>,
    pub changed: bool,
}

fn find_row(rows: &[SourceRow], session: &str, attachment: &str) -> Option<usize> {
    let n = rows.len();
    let mut i = 0;
    while i < n {
        if rows[i].session == session && rows[i].attachment == attachment {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub fn has_any(s: &Sources) -> bool {
    !s.rows.is_empty()
}

pub fn set_source(s: Sources, session: &str, attachment: &str, kind: SourceKind, tab_id: &str, url: &str, title: &str) -> Sources {
    let mut v = s;
    if let Some(at) = find_row(&v.rows, session, attachment) {
        v.rows.remove(at);
    }
    v.rows.push(SourceRow {
        session: session.to_owned(),
        attachment: attachment.to_owned(),
        kind,
        tab_id: tab_id.to_owned(),
        url: url.to_owned(),
        title: title.to_owned(),
        mark: None,
    });
    v
}

pub fn drop_source(s: Sources, session: &str, attachment: &str) -> Sources {
    let mut v = s;
    if let Some(at) = find_row(&v.rows, session, attachment) {
        v.rows.remove(at);
    }
    v
}

fn listed(list: &[String], text: &str) -> bool {
    let n = list.len();
    let mut k = 0;
    while k < n {
        if list[k] == text {
            return true;
        }
        k += 1;
    }
    false
}

// Rows of `session` whose attachment is not in `live` are dropped; the others keep their order (compacted in place).
pub fn prune_sources(s: Sources, session: &str, live: &[String]) -> Sources {
    let mut v = s;
    let n = v.rows.len();
    let mut w = 0;
    let mut j = 0;
    while j < n {
        if v.rows[j].session != session || listed(live, &v.rows[j].attachment) {
            if w < j {
                v.rows.swap(w, j);
            }
            w += 1;
        }
        j += 1;
    }
    v.rows.truncate(w);
    v
}

// Rows of sessions that are not in `live_sessions` are dropped; the others keep their order.
pub fn prune_closed(s: Sources, live_sessions: &[String]) -> Sources {
    let mut v = s;
    let n = v.rows.len();
    let mut w = 0;
    let mut j = 0;
    while j < n {
        if listed(live_sessions, &v.rows[j].session) {
            if w < j {
                v.rows.swap(w, j);
            }
            w += 1;
        }
        j += 1;
    }
    v.rows.truncate(w);
    v
}

// One tab notification: the tab's copies not already Closed become Closed (tab closed), Changed (url or title
// differ) or unmarked; `changed` says whether any mark moved.
pub fn tab_change(s: Sources, tab_id: &str, closed: bool, url: &str, title: &str) -> TabChangeOut {
    let mut rows = s.rows;
    let n = rows.len();
    let mut changed = false;
    let mut i = 0;
    while i < n {
        let slot = &mut rows[i];
        if slot.kind == SourceKind::Tab && slot.tab_id == tab_id && slot.mark != Some(SourceMark::Closed) {
            let mut next = None;
            if closed {
                next = Some(SourceMark::Closed);
            } else if slot.url != url || slot.title != title {
                next = Some(SourceMark::Changed);
            }
            if slot.mark != next {
                slot.mark = next;
                changed = true;
            }
        }
        i += 1;
    }
    TabChangeOut { rows, changed }
}

// Run-time length guard (the key text never passes 2^39 bytes, far above the judged range; mirrored in root.pruv).
const KEY_MAX: usize = 549_755_813_888;

fn append(out: &mut String, s: &str) {
    if s.len() <= KEY_MAX - out.len() {
        out.push_str(s);
    }
}

fn pipe(out: &mut String) {
    if out.len() < KEY_MAX {
        out.push('|');
    }
}

fn key_of(rows: &[SourceRow], at: usize) -> String {
    let mut out = String::new();
    append(&mut out, match rows[at].kind {
        SourceKind::Tab => "tab",
        SourceKind::Selection => "selection",
        SourceKind::Pick => "pick",
    });
    pipe(&mut out);
    append(&mut out, &rows[at].tab_id);
    pipe(&mut out);
    append(&mut out, &rows[at].title);
    pipe(&mut out);
    append(&mut out, &rows[at].url);
    pipe(&mut out);
    match rows[at].mark {
        Some(SourceMark::Changed) => append(&mut out, "changed"),
        Some(SourceMark::Closed) => append(&mut out, "closed"),
        None => {}
    }
    out
}

// `kind|tabId|title|url|mark`, or "" when the attachment has no row.
pub fn source_key(s: &Sources, session: &str, attachment: &str) -> String {
    match find_row(&s.rows, session, attachment) {
        Some(at) => key_of(&s.rows, at),
        None => String::new(),
    }
}
