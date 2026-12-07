pub struct Context { pub at: usize, pub filter: String, pub quoted: bool }
#[derive(Clone, Copy)]
pub enum AuthState { SignedOut, SigningIn, SignedIn, NeedsLogin }
pub enum Marker { Plain, Conflict(String), Missing }
#[derive(Clone)]
pub struct DocState {
    pub id: Option<String>, pub body: String, pub saved_body: String,
    pub running: bool, pub conflict: bool, pub missing: bool, pub gone: bool,
}
pub struct TabIn { pub key: String, pub title: String, pub doc: Option<DocState> }
pub struct TabRow {
    pub key: String, pub title: String, pub active: bool, pub unsaved: bool, pub saving: bool,
}
pub struct ClosePick { pub picked: Vec<String>, pub gone: usize }

fn space(b: u8) -> bool { b == b' ' || (9..=13).contains(&b) }

fn can_open(text: &str, at: usize) -> bool {
    at == 0 || matches!(text.as_bytes()[at - 1], b' ' | b'\n' | b'\t' | b'(' | b'[' | b'{' | b'"' | b'\'')
}

fn dot(text: &str, i: usize, end: usize) -> bool {
    let bytes = text.as_bytes();
    bytes[i] != b'\n' && bytes[i] != b'\r'
        && !(end - i >= 3 && bytes[i] == 0xe2 && bytes[i + 1] == 0x80
            && matches!(bytes[i + 2], 0xa8 | 0xa9))
}

fn quoted_at(text: &str, caret: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut found = None;
    // Whether the suffix starting one or two bytes ahead accepts the quoted grammar.
    let (mut next, mut after_next) = (true, false);
    for i in (0..caret).rev() {
        let b = bytes[i];
        if b == b'"' && next && i > 0 && bytes[i - 1] == b'@' {
            found = Some(i - 1);
        }
        let valid = if b == b'\\' {
            i + 1 < caret && dot(text, i + 1, caret) && after_next
        } else {
            b != b'"' && b != b'\n' && next
        };
        after_next = next;
        next = valid;
    }
    found
}

fn unescape_filter(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut start = 0;
    for i in 0..s.len() {
        if bytes[i] == b'\\' && i + 1 < s.len() && bytes[i + 1] == b'"' {
            out.push_str(&s[start..i]);
            start = i + 1;
        }
    }
    out.push_str(&s[start..]);
    out
}

pub fn context_at(text: &str, caret: usize) -> Option<Context> {
    if let Some(at) = quoted_at(text, caret) {
        if can_open(text, at) {
            return Some(Context { at, filter: unescape_filter(&text[at + 2..caret]), quoted: true });
        }
    }
    for at in (0..caret).rev() {
        let b = text.as_bytes()[at];
        if space(b) { break; }
        if b == b'@' {
            if can_open(text, at) {
                return Some(Context { at, filter: text[at + 1..caret].to_owned(), quoted: false });
            }
            return None;
        }
    }
    None
}

pub fn mention_text(path: &str, dir: bool) -> String {
    let mut quoted = false;
    for &b in path.as_bytes() {
        if space(b) || b == b'"' { quoted = true; break; }
    }
    let mut out = String::with_capacity(path.len() + 4);
    out.push('@');
    if quoted { out.push('"'); }
    for c in path.chars() {
        if c == '"' { out.push('\\'); }
        out.push(c);
    }
    if dir { out.push('/'); }
    if quoted { out.push('"'); }
    out
}

pub fn mcp_mention_text(name: &str, id: &str) -> String {
    let bytes = name.as_bytes();
    let mut out = String::with_capacity(name.len() + id.len() + 9);
    out.push_str("@[");
    let mut start = 0;
    let mut i = 0;
    while i < name.len() {
        let b = bytes[i];
        if space(b) {
            let run = i;
            let mut newline = matches!(b, b'\r' | b'\n');
            i += 1;
            while i < name.len() && space(bytes[i]) {
                newline |= matches!(bytes[i], b'\r' | b'\n');
                i += 1;
            }
            if newline {
                out.push_str(&name[start..run]);
                out.push(' ');
                start = i;
            }
        } else {
            if matches!(b, b'\\' | b'[' | b']') {
                out.push_str(&name[start..i]);
                out.push('\\');
                start = i;
            }
            i += 1;
        }
    }
    out.push_str(&name[start..]);
    out.push_str("](mcp:");
    out.push_str(id);
    out.push(')');
    out
}

pub fn mcp_login(auth: Option<AuthState>) -> bool {
    match auth {
        Some(AuthState::SignedIn | AuthState::SigningIn) | None => false,
        Some(_) => true,
    }
}

pub fn title_of(body: &str) -> String {
    let bytes = body.as_bytes();
    let mut first = 0;
    while first < body.len() && space(bytes[first]) { first += 1; }
    if first == body.len() { return String::new(); }
    let mut end = first;
    while end < body.len() && bytes[end] != b'\n' { end += 1; }
    while end > first && space(bytes[end - 1]) { end -= 1; }
    let line = &body[first..end];
    let mut out = String::new();
    let mut count = 0;
    for c in line.chars() {
        if count == 40 { break; }
        out.push(c);
        count += 1;
    }
    out
}

fn prefix_tail(text: &str, prefix: &str) -> Option<usize> {
    if prefix.len() > text.len() { return None; }
    for i in 0..text.len() - prefix.len() + 1 {
        let mut n = 0;
        while n < prefix.len() && text.as_bytes()[i + n] == prefix.as_bytes()[n] { n += 1; }
        if n == prefix.len() { return Some(i + n); }
    }
    None
}

pub fn marker_of(reason: &str) -> Marker {
    if prefix_tail(reason, "LAIR_NOTE_MISSING:").is_some() { return Marker::Missing; }
    if let Some(tail) = prefix_tail(reason, "LAIR_NOTE_CONFLICT:") {
        return Marker::Conflict(reason[tail..].to_owned());
    }
    Marker::Plain
}

pub fn dirty(doc: &DocState) -> bool {
    doc.body != doc.saved_body || doc.running || doc.missing
}

fn held(doc: &DocState) -> bool { doc.conflict || doc.missing }

pub fn unsaved(doc: &DocState) -> bool {
    !doc.gone && (held(doc) || doc.body != doc.saved_body || (doc.id.is_none() && !doc.body.is_empty()))
}

fn tab_flags(doc: &Option<DocState>) -> (bool, bool) {
    match doc {
        Some(d) => (unsaved(d), d.running),
        None => (false, false),
    }
}

pub fn tab_rows(tabs: &[TabIn], active: &str) -> Vec<TabRow> {
    let mut out = Vec::new();
    for tab in tabs {
        let (unsaved, saving) = tab_flags(&tab.doc);
        out.push(TabRow {
            key: tab.key.clone(), title: tab.title.clone(), active: tab.key == active, unsaved, saving,
        });
    }
    out
}

fn contains(keys: &[String], key: &str) -> bool {
    for existing in keys {
        if existing == key { return true; }
    }
    false
}

pub fn close_pick(keys: &[String], open_tabs: &[String], built: bool) -> ClosePick {
    let mut picked = Vec::new();
    let mut gone = 0;
    for key in keys {
        if built && contains(open_tabs, key) && !contains(&picked, key) {
            picked.push(key.clone());
        } else {
            gone += 1;
        }
    }
    ClosePick { picked, gone }
}
