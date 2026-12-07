#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SendErr { NotFound, Disconnected, VersionMismatch, RemoteDenied, Unconfirmed }
#[derive(Clone, Copy, PartialEq)]
pub enum TurnStatus { Running, Completed, Failed, Cancelled }
#[derive(Clone)]
pub struct Turn { pub status: TurnStatus, pub reply: Option<String>, pub prompt: String }
#[derive(Clone)]
pub struct Host { pub host_id: String, pub name: String, pub current: bool }
#[derive(Debug)]
pub enum View { Loading, Failed, Empty, Rows }
#[derive(Debug)]
pub enum PillMode { Name, Radios }
pub struct ListIn { pub loading: bool, pub failed: bool, pub rows: Vec<String>, pub picked: Option<String>, pub new_chat: bool }
pub struct ListOut { pub view: View, pub picked: Option<String>, pub new_chat: bool }

pub const ALL_TURNS_MAX: usize = 200;
const MAX_TEXT: usize = 1 << 40;

pub fn send_error_code(code: &Option<String>) -> Option<SendErr> {
    let code = code.as_ref()?;
    if code == "computer-not-found" { return Some(SendErr::NotFound); }
    if code == "computer-disconnected" { return Some(SendErr::Disconnected); }
    if code == "computer-version-mismatch" { return Some(SendErr::VersionMismatch); }
    if code == "remote-denied" { return Some(SendErr::RemoteDenied); }
    if code == "unconfirmed" { return Some(SendErr::Unconfirmed); }
    None
}

pub fn receivable(hosts: &[Host], wired: bool) -> Vec<Host> {
    let mut out = Vec::new();
    if wired {
        for host in hosts {
            if !host.current { out.push(host.clone()); }
        }
    }
    out
}

pub fn available(hosts: &[Host], wired: bool) -> bool {
    if wired {
        for host in hosts {
            if !host.current { return true; }
        }
    }
    false
}

// ECMAScript WhiteSpace + LineTerminator encoded in UTF-8.
fn space_width(s: &str, at: usize, end: usize) -> usize {
    let bytes = s.as_bytes();
    let a = bytes[at];
    if a == 32 || (9..=13).contains(&a) { return 1; }
    if end - at >= 2 && a == 194 && bytes[at + 1] == 160 { return 2; }
    if end - at >= 3 {
        let b = bytes[at + 1];
        let c = bytes[at + 2];
        if (a == 225 && b == 154 && c == 128)
            || (a == 226 && b == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && b == 129 && c == 159)
            || (a == 227 && b == 128 && c == 128)
            || (a == 239 && b == 187 && c == 191)
        { return 3; }
    }
    0
}

fn trim_bounds(s: &str) -> (usize, usize) {
    let mut start = 0;
    let mut end = s.len();
    while start < end {
        let width = space_width(s, start, end);
        if width == 0 { break; }
        start += width;
    }
    while end > start {
        if space_width(s, end - 1, end) == 1 { end -= 1; }
        else if end - start >= 2 && space_width(s, end - 2, end) == 2 { end -= 2; }
        else if end - start >= 3 && space_width(s, end - 3, end) == 3 { end -= 3; }
        else { break; }
    }
    if !s.is_char_boundary(start) || !s.is_char_boundary(end) { return (0, s.len()); }
    (start, end)
}

fn nonblank(s: &str) -> bool {
    let (start, end) = trim_bounds(s);
    start < end
}

pub fn last_replied(turns: &[Turn]) -> Option<usize> {
    let mut end = turns.len();
    while end > 0 {
        end -= 1;
        let turn = &turns[end];
        if turn.status == TurnStatus::Completed {
            if let Some(reply) = &turn.reply {
                if nonblank(reply) { return Some(end); }
            }
        }
    }
    None
}

pub fn last_turn_steps() -> (usize, usize, usize) { (1, 20, ALL_TURNS_MAX) }

pub fn content_all(turns: &[Turn], request: &str, response: &str, cut_line: &str) -> Option<String> {
    let cut = turns.len() > ALL_TURNS_MAX;
    let mut i = if cut { turns.len() - ALL_TURNS_MAX } else { 0 };
    let mut out = String::new();
    let mut found = false;
    while i < turns.len() {
        let turn = &turns[i];
        if turn.status == TurnStatus::Completed {
            if let Some(reply) = &turn.reply {
                let (lo, hi) = trim_bounds(reply);
                if lo < hi {
                    let (start, end) = trim_bounds(&turn.prompt);
                    if out.len() + (hi - lo) + (end - start) + request.len() + response.len() + cut_line.len() + 11 > MAX_TEXT { return None; }
                    if found { out.push_str("\n\n---\n\n"); }
                    else if cut { out.push_str(cut_line); out.push_str("\n\n"); }
                    found = true;
                    out.push_str(request);
                    out.push('\n');
                    out.push_str(&turn.prompt[start..end]);
                    out.push_str("\n\n");
                    out.push_str(response);
                    out.push('\n');
                    out.push_str(&reply[lo..hi]);
                }
            }
        }
        i += 1;
    }
    if found { Some(out) } else { None }
}

pub fn target_key(session: &str, host: &str, picked: &Option<String>) -> String {
    let mut out = String::new();
    out.push_str(session);
    out.push('\n');
    out.push_str(host);
    out.push('\n');
    if let Some(id) = picked { out.push_str(id); }
    out
}

pub fn locked(sending: bool, unconfirmed: bool) -> bool { sending || unconfirmed }
pub fn send_disabled(busy: bool, loading: bool, picked: bool, new_chat: bool, sending: bool, unconfirmed: bool) -> bool {
    busy || loading || (!picked && !new_chat) || locked(sending, unconfirmed)
}
pub fn submit_blocked(busy: bool, loading: bool, sending: bool, unconfirmed: bool) -> bool {
    busy || loading || locked(sending, unconfirmed)
}
pub fn submit_stale(closed: bool, sending: bool, unconfirmed: bool) -> bool {
    closed || locked(sending, unconfirmed)
}
pub fn lock_on_error(code: &Option<String>) -> bool {
    send_error_code(code) == Some(SendErr::Unconfirmed)
}

pub fn pill_mode(count: usize) -> PillMode {
    if count <= 1 { PillMode::Name } else { PillMode::Radios }
}
pub fn row_selected(picked: &Option<String>, id: &Option<String>) -> bool { picked == id }

pub fn paint_list(input: &ListIn) -> ListOut {
    let view = if input.loading { View::Loading }
        else if input.failed { View::Failed }
        else if input.rows.is_empty() { View::Empty }
        else { View::Rows };
    let picked = match &input.picked {
        Some(id) => {
            if !input.loading && !input.failed {
                for row in &input.rows {
                    if row == id { return ListOut { view, picked: Some(id.clone()), new_chat: input.new_chat }; }
                }
                None
            } else { Some(id.clone()) }
        }
        None => None,
    };
    ListOut { view, picked, new_chat: input.new_chat }
}
