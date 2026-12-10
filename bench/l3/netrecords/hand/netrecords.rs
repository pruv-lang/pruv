// Hand Rust for the network request ring bookkeeping, the stored-text / header decisions and the edit-candidate pick
// (LMAP-OG, LMAP-ZL). Bytes are u8, lengths and positions usize.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetEvent { FrameNavigated, RequestWillBeSent, ResponseReceived, DataReceived, LoadingFinished, LoadingFailed, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetStep { Nothing, MainFrame, MainFrameLoader, Redirect, NewRecord, Response, Data, Finished, FailedCanceled, FailedText, FailedGeneric }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipStep { Empty, Keep, Recut }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HeaderStep { Blank, Secret, Address, Plain }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Editable { Other, Richtext, Plaintext }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PropKind { Editable, Focusable, Other }

#[derive(Clone, Copy)]
pub struct EventFacts {
    pub has_id: bool, pub has_existing: bool, pub redirect: bool, pub url_is_text: bool, pub frame_main: bool,
    pub loader_is_text: bool, pub data_ok: bool, pub canceled: bool, pub error_text: bool,
}
#[derive(Clone, Copy)]
pub struct Sizes { pub url: usize, pub post: usize, pub failure: usize, pub mime: usize }
pub struct Header { pub name: String, pub value: String }
#[derive(Clone, Copy)]
pub struct DocRow { pub main: bool, pub is_doc: bool, pub loader_eq: bool }
#[derive(Clone, Copy)]
pub struct Prop { pub kind: PropKind, pub editable: Editable, pub is_true: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EditPick { pub editor: bool, pub richtext: bool, pub focusable: bool }

// Byte end of the longest whole-char prefix of `s` that fits `max` UTF-16 units (JS `slice(0, max)`).
pub fn slice_end(s: &str, max: usize) -> usize {
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut at = 0usize;
    let mut units = 0usize;
    while at < n {
        let c = bytes[at];
        if c < 128 || c >= 192 {
            let w = if c >= 240 { 2 } else { 1 };
            if units + w > max {
                return at;
            }
            units += w;
        }
        at += 1;
    }
    n
}

pub fn post_cut(post: &str) -> bool {
    slice_end(post, 2048) < post.len()
}

// JS `text.length`.
fn utf16_units(s: &str) -> usize {
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut at = 0usize;
    let mut units = 0usize;
    while at < n {
        let c = bytes[at];
        if c >= 240 {
            units += 2;
        } else if c < 128 || c >= 192 {
            units += 1;
        }
        at += 1;
    }
    units
}

pub fn over_net_limit(text: &str) -> bool {
    let units = utf16_units(text);
    units > 1048576 || (units > 349525 && text.len() > 1048576)
}

fn fold_byte(c: u8) -> u8 {
    if c >= 65 && c <= 90 { c + 32 } else { c }
}

// Does `word` (lowercase ASCII) stand at byte `at` of `s`, ignoring ASCII case.
fn fold_at(s: &str, at: usize, word: &str) -> bool {
    let bytes = s.as_bytes();
    let w = word.as_bytes();
    if w.len() > bytes.len() || at > bytes.len() - w.len() {
        return false;
    }
    let mut k = 0usize;
    while k < w.len() {
        if fold_byte(bytes[at + k]) != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

// SECRET_NAME as a substring test; the four SECRET_HEADERS names all contain "cookie" or "auth".
pub fn secret_header_name(name: &str) -> bool {
    let n = name.len();
    let mut at = 0usize;
    while at < n {
        if fold_at(name, at, "token") || fold_at(name, at, "secret") || fold_at(name, at, "key")
            || fold_at(name, at, "session") || fold_at(name, at, "auth") || fold_at(name, at, "password")
            || fold_at(name, at, "passwd") || fold_at(name, at, "pwd") || fold_at(name, at, "credential")
            || fold_at(name, at, "cookie") || fold_at(name, at, "code") || fold_at(name, at, "sig")
            || fold_at(name, at, "otp") || fold_at(name, at, "jwt") || fold_at(name, at, "bearer")
        {
            return true;
        }
        at += 1;
    }
    false
}

pub fn address_header_name(name: &str) -> bool {
    let n = name.len();
    (n == 8 && (fold_at(name, 0, "location") || fold_at(name, 0, "referrer"))) || (n == 7 && fold_at(name, 0, "referer"))
}

// The host runs `redact` before this and `redactText` after a `Recut`, then cuts at `slice_end(again, limit)`.
pub fn clip_step(text: &str, masked: &str, limit: usize) -> ClipStep {
    if over_net_limit(text) {
        return ClipStep::Empty;
    }
    if utf16_units(masked) > limit {
        return ClipStep::Recut;
    }
    ClipStep::Keep
}

pub fn header_step(name: &str, value: &str) -> HeaderStep {
    if over_net_limit(name) {
        return HeaderStep::Blank;
    }
    if secret_header_name(name) {
        return HeaderStep::Secret;
    }
    if address_header_name(name) && !over_net_limit(value) {
        return HeaderStep::Address;
    }
    HeaderStep::Plain
}

// Byte total of the stored (already clipped) header pairs; a pair with a side over 1 MiB cannot come out of clip.
pub fn header_bytes(headers: &[Header]) -> usize {
    let n = headers.len();
    let mut total = 0usize;
    let mut i = 0usize;
    while i < n {
        let h = &headers[i];
        let a = h.name.len();
        let b = h.value.len();
        if a <= 1048576 && b <= 1048576 {
            total += a + b;
        }
        i += 1;
    }
    total
}

pub fn net_weight(s: Sizes, req: usize, res: usize) -> usize {
    200 + s.url + s.post + s.failure + s.mime + req + res
}

pub fn bytes_after(bytes: usize, weight: usize, old: usize) -> usize {
    bytes + weight - old
}

// How many oldest records to drop: while count > 200 or (bytes > 1 MiB and count > 1). weights are oldest first.
// None: a weight larger than the byte total (not reachable, the total is the sum of the weights).
pub fn ring_evict(weights: &[usize], bytes: usize) -> Option<usize> {
    let n = weights.len();
    let mut dropped = 0usize;
    let mut total = bytes;
    while n - dropped > 200 || (total > 1048576 && n - dropped > 1) {
        let w = weights[dropped];
        if w > total {
            return None;
        }
        total -= w;
        dropped += 1;
    }
    Some(dropped)
}

// Ascending indices of the records lifted to the current document generation.
pub fn confirm_pick(loader_set: bool, rows: &[DocRow]) -> Vec<usize> {
    let n = rows.len();
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i < n {
        let r = &rows[i];
        if loader_set && r.main && r.is_doc && r.loader_eq {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn is_main(frame_known: bool, same: bool) -> bool {
    if frame_known { same } else { true }
}

pub fn net_event_verdict(kind: NetEvent, f: EventFacts) -> NetStep {
    if kind == NetEvent::FrameNavigated {
        if !f.frame_main { return NetStep::Nothing; }
        if f.loader_is_text { return NetStep::MainFrameLoader; }
        return NetStep::MainFrame;
    }
    if !f.has_id { return NetStep::Nothing; }
    if kind == NetEvent::RequestWillBeSent {
        if !f.url_is_text { return NetStep::Nothing; }
        if f.has_existing && f.redirect { return NetStep::Redirect; }
        return NetStep::NewRecord;
    }
    if !f.has_existing { return NetStep::Nothing; }
    if kind == NetEvent::ResponseReceived { return NetStep::Response; }
    if kind == NetEvent::DataReceived {
        if f.data_ok { return NetStep::Data; }
        return NetStep::Nothing;
    }
    if kind == NetEvent::LoadingFinished { return NetStep::Finished; }
    if kind == NetEvent::LoadingFailed {
        if f.canceled { return NetStep::FailedCanceled; }
        if f.error_text { return NetStep::FailedText; }
        return NetStep::FailedGeneric;
    }
    NetStep::Nothing
}

pub fn edit_candidate(editable: Editable, focusable: bool) -> EditPick {
    let editor = (editable == Editable::Richtext || editable == Editable::Plaintext) && focusable;
    EditPick { editor, richtext: editor && editable == Editable::Richtext, focusable }
}

// The last property of each name wins.
pub fn edit_scan(props: &[Prop]) -> EditPick {
    let n = props.len();
    let mut editable = Editable::Other;
    let mut focusable = false;
    let mut i = 0usize;
    while i < n {
        let p = &props[i];
        if p.kind == PropKind::Editable {
            editable = p.editable;
        } else if p.kind == PropKind::Focusable {
            focusable = p.is_true;
        }
        i += 1;
    }
    edit_candidate(editable, focusable)
}
