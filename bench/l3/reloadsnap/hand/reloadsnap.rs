#[derive(Clone, Copy, Debug)]
pub enum PaneKind { Chat, New, Terminal }
pub struct PaneFacts { pub id: String, pub terminal: bool, pub session_id: Option<String>, pub showing_new: bool, pub temporary: bool }
pub struct PaneKey { pub id: String, pub kind: PaneKind, pub key: String }
#[derive(Clone, Copy, Debug)]
pub enum SaveVerdict { Write, WriteTrimmed, Fail, Drop }
pub struct RawPane { pub present: bool, pub session_id_str: bool, pub pane_id_str: bool, pub top_num: bool, pub follow_bool: bool, pub turn_limit_num: bool }
#[derive(Clone, Copy, Debug)]
pub enum Act { SetTemporary, SetText, Choice, Draft, Lost, Open, Scroll, Widen, Focus }
pub struct ActRow { pub act: Act, pub pane: usize }
pub struct LivePane { pub id: String, pub terminal_id: Option<String>, pub session_id: Option<String>, pub showing_new: bool, pub has_text: bool, pub turn_limit: i64 }
pub struct SavedNew { pub pane_id: String, pub temporary: bool, pub has_text: bool, pub has_choice: bool }
pub struct SavedTerm { pub pane_id: String, pub id: String }
pub struct SavedPane { pub pane_id: String, pub session_id: String, pub focused: bool, pub turn_limit: i64, pub live_temporary: bool }
#[derive(Clone, Copy, Debug)]
pub enum LooseChoice { Skip, Restore, Carry }

pub fn fresh(at: i64, now: i64) -> bool {
    at > 0 && now.checked_sub(at).is_some_and(|age| (0..=60_000).contains(&age))
}

pub fn without_preserved(preserved: &[String], texts: &[String]) -> Vec<String> {
    if preserved.is_empty() {
        return texts.to_vec();
    }
    let mut used = vec![false; preserved.len()];
    let mut out = Vec::new();
    for text in texts {
        if let Some(i) = preserved.iter().enumerate().position(|(i, p)| !used[i] && p == text) {
            used[i] = true;
        } else {
            out.push(text.clone());
        }
    }
    out
}

pub fn pane_keys(panes: &[PaneFacts]) -> Vec<PaneKey> {
    panes.iter().map(|p| {
        let (kind, key) = match p.session_id.as_deref() {
            _ if p.terminal => (PaneKind::Terminal, ""),
            Some(id) if !id.is_empty() && !p.showing_new && !p.temporary => (PaneKind::Chat, id),
            _ => (PaneKind::New, ""),
        };
        PaneKey { id: p.id.clone(), kind, key: key.to_owned() }
    }).collect()
}

fn quote(out: &mut String, s: &str) {
    const HEX: &[u8] = b"0123456789abcdef";
    out.push('"');
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        let escape = match b {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            8 => "\\b",
            12 => "\\f",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0..=31 => "",
            _ => continue,
        };
        out.push_str(&s[start..i]);
        if escape.is_empty() {
            out.push_str("\\u00");
            out.push(char::from(HEX[usize::from(b / 16)]));
            out.push(char::from(HEX[usize::from(b % 16)]));
        } else {
            out.push_str(escape);
        }
        start = i + 1;
    }
    out.push_str(&s[start..]);
    out.push('"');
}

pub fn layout_signature(keys: &[PaneKey]) -> String {
    let mut out = String::from("[");
    for (i, row) in keys.iter().enumerate() {
        // Domain cap: ids and keys over 1 MB end the signature early (never reached by real pane ids).
        if row.id.len() > 1_000_000 || row.key.len() > 1_000_000 { return out; }
        if i != 0 { out.push(','); }
        out.push('[');
        quote(&mut out, &row.id);
        out.push_str(match row.kind {
            PaneKind::Chat => ",\"chat\",",
            PaneKind::New => ",\"new\",",
            PaneKind::Terminal => ",\"terminal\",",
        });
        quote(&mut out, &row.key);
        out.push(']');
    }
    out.push(']');
    out
}

pub fn save_verdict(len: usize, trimmed_len: usize, must_keep: bool) -> SaveVerdict {
    if len <= 4_000_000 { SaveVerdict::Write }
    else if must_keep { SaveVerdict::Fail }
    else if trimmed_len <= 4_000_000 { SaveVerdict::WriteTrimmed }
    else { SaveVerdict::Drop }
}

pub fn read_ok(version_is_number: bool, version: i64, saved_at_is_number: bool, saved_at: i64, now: i64, panes_is_array: bool, layout_is_string: bool) -> bool {
    version_is_number && version == 3 && saved_at_is_number && panes_is_array && layout_is_string
        && now.checked_sub(saved_at).is_some_and(|age| (0..=30_000).contains(&age))
}

pub fn kept_panes(rows: &[RawPane]) -> Vec<bool> {
    rows.iter().map(|r| r.present && r.session_id_str && r.pane_id_str
        && r.top_num && r.follow_bool && r.turn_limit_num).collect()
}

fn find_pane(same: bool, live: &[LivePane], id: &str) -> Option<usize> {
    if !same { return None; }
    live.iter().position(|p| p.id == id)
}

pub fn new_plan(same: bool, live: &[LivePane], saved: &[SavedNew]) -> Vec<ActRow> {
    let mut out = Vec::new();
    for s in saved {
        if let Some(pane) = find_pane(same, live, &s.pane_id) {
            out.push(ActRow { act: Act::SetTemporary, pane });
            if s.has_text && !live[pane].has_text {
                out.push(ActRow { act: Act::SetText, pane });
            }
            if s.has_choice { out.push(ActRow { act: Act::Choice, pane }); }
        }
    }
    out
}

pub fn term_plan(same: bool, live: &[LivePane], saved: &[SavedTerm]) -> Vec<ActRow> {
    let mut out = Vec::new();
    for (i, s) in saved.iter().enumerate() {
        match find_pane(same, live, &s.pane_id) {
            Some(pane) if live[pane].terminal_id.as_deref() == Some(s.id.as_str()) => {
                if !live[pane].has_text { out.push(ActRow { act: Act::Draft, pane }); }
            }
            _ => out.push(ActRow { act: Act::Lost, pane: i }),
        }
    }
    out
}

pub fn restore_plan(same: bool, live: &[LivePane], saved: &[SavedPane]) -> Vec<ActRow> {
    let mut out = Vec::new();
    let mut focus = None;
    for s in saved {
        let Some(pane) = find_pane(same, live, &s.pane_id) else { continue };
        let p = &live[pane];
        if p.terminal_id.is_some() { continue; }
        let session = p.session_id.as_deref();
        if s.live_temporary {
            if session.is_some_and(|id| !id.is_empty() && id != s.session_id) { continue; }
            out.push(ActRow { act: Act::Open, pane });
        } else if session != Some(s.session_id.as_str()) {
            continue;
        }
        if s.focused { focus = Some(pane); }
        if s.turn_limit > p.turn_limit && s.turn_limit <= 100_000 {
            out.push(ActRow { act: Act::Widen, pane });
        }
        out.push(ActRow { act: Act::Scroll, pane });
    }
    if let Some(pane) = focus { out.push(ActRow { act: Act::Focus, pane }); }
    out
}

pub fn loose_text(has_saved_text: bool, showing_new: bool, terminal: bool, has_text: bool) -> bool {
    has_saved_text && showing_new && !terminal && !has_text
}

pub fn loose_choice(has_saved: bool, showing_new: bool, terminal: bool, focused_has_own_choice: bool, saved_chosen: bool, saved_mode_execute: bool, app_chosen: bool) -> LooseChoice {
    if !has_saved { LooseChoice::Skip }
    else if showing_new && !terminal && !focused_has_own_choice { LooseChoice::Restore }
    else if (saved_chosen || !saved_mode_execute) && !app_chosen { LooseChoice::Carry }
    else { LooseChoice::Skip }
}
