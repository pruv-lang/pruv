// Parsed JSON with boxed children and ordered object fields.
pub struct Field {
    pub key: String,
    pub value: Box<Json>,
}
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Text(String),
    Array(Vec<Json>),
    Object(Vec<Field>),
}
pub enum Name {
    Missing,
    Null,
    Text(String),
}
pub enum Reply {
    Reject,
    TagName(i64),
    TagChange,
    Create(String, String, Option<String>),
    Update(String, Name, Option<String>),
    Delete(String),
    SetSession(String, Option<String>),
}
const NAME_MAX: usize = 24;

// ECMAScript whitespace helpers from ../lairlink.
fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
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

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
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

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    s.get(lo..hi).unwrap_or("")
}
fn trim(s: &str) -> &str {
    let lo: usize = trim_start(s, 0, s.len());
    return part(s, lo, trim_end(s, lo, s.len()));
}

pub fn tag_name(value: &str) -> Option<String> {
    for ch in value.chars() {
        let c = ch as i64;
        if c < 32 || (127..=159).contains(&c) || c == 8232 || c == 8233 {
            return None;
        }
    }
    let name = trim(value);
    if name.is_empty() || name.encode_utf16().count() > NAME_MAX {
        return None;
    }
    Some(name.to_owned())
}

fn hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

pub fn valid_id(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    for i in 0..36 {
        if matches!(i, 8 | 13 | 18 | 23) {
            if s.as_bytes()[i] != b'-' {
                return false;
            }
        } else if !hex(s.as_bytes()[i]) {
            return false;
        }
    }
    true
}

pub fn normalize_color(s: &str) -> Option<String> {
    if s.len() == 7 && s.starts_with('#') {
        for i in 1..7 {
            if !hex(s.as_bytes()[i]) {
                return None;
            }
        }
        return Some(s.to_lowercase());
    }
    if matches!(
        s,
        "red"
            | "orange"
            | "amber"
            | "yellow"
            | "lime"
            | "green"
            | "emerald"
            | "teal"
            | "sky"
            | "blue"
            | "indigo"
            | "violet"
            | "purple"
            | "pink"
            | "brown"
            | "gray"
            | "sand"
            | "moss"
            | "slate"
            | "lavender"
            | "rose"
            | "stone"
            | "clay"
            | "olive"
            | "plum"
    ) {
        return Some(s.to_owned());
    }
    None
}

fn find(fields: &[Field], key: &str) -> Option<usize> {
    let mut i = fields.len();
    while i > 0 {
        i -= 1;
        if fields[i].key == key {
            return Some(i);
        }
    }
    None
}

pub fn create_tag(r: &Json) -> Reply {
    let Json::Object(fields) = r else {
        return Reply::Reject;
    };
    let Some(n) = find(fields, "name") else {
        return Reply::Reject;
    };
    let Json::Text(raw) = fields[n].value.as_ref() else {
        return Reply::Reject;
    };
    let Some(c) = find(fields, "color") else {
        return Reply::Reject;
    };
    let Json::Text(paint) = fields[c].value.as_ref() else {
        return Reply::Reject;
    };
    let Some(color) = normalize_color(paint) else {
        return Reply::Reject;
    };
    let mut session = None;
    if let Some(i) = find(fields, "sessionId") {
        let Json::Text(id) = fields[i].value.as_ref() else {
            return Reply::Reject;
        };
        if !valid_id(id) {
            return Reply::Reject;
        }
        session = Some(id.to_owned());
    }
    let Some(name) = tag_name(raw) else {
        return Reply::TagName(NAME_MAX as i64);
    };
    Reply::Create(name, color, session)
}

pub fn update_tag(r: &Json) -> Reply {
    let Json::Object(fields) = r else {
        return Reply::Reject;
    };
    let Some(i) = find(fields, "tagId") else {
        return Reply::Reject;
    };
    let Json::Text(id) = fields[i].value.as_ref() else {
        return Reply::Reject;
    };
    if !valid_id(id) {
        return Reply::Reject;
    }
    let mut color = None;
    let color_index = find(fields, "color");
    if let Some(c) = color_index {
        let Json::Text(paint) = fields[c].value.as_ref() else {
            return Reply::Reject;
        };
        let Some(valid) = normalize_color(paint) else {
            return Reply::Reject;
        };
        color = Some(valid);
    }
    let mut name = Name::Missing;
    if let Some(n) = find(fields, "name") {
        match fields[n].value.as_ref() {
            Json::Null => name = Name::Null,
            Json::Text(raw) => {
                let Some(clean) = tag_name(raw) else {
                    return Reply::TagName(NAME_MAX as i64);
                };
                name = Name::Text(clean);
            }
            _ => return Reply::Reject,
        }
    } else if color_index.is_none() {
        return Reply::TagChange;
    }
    Reply::Update(id.to_owned(), name, color)
}

pub fn delete_tag(r: &Json) -> Reply {
    let Json::Object(fields) = r else {
        return Reply::Reject;
    };
    let Some(i) = find(fields, "tagId") else {
        return Reply::Reject;
    };
    let Json::Text(id) = fields[i].value.as_ref() else {
        return Reply::Reject;
    };
    if !valid_id(id) {
        return Reply::Reject;
    }
    Reply::Delete(id.to_owned())
}

pub fn set_session_tag(r: &Json) -> Reply {
    let Json::Object(fields) = r else {
        return Reply::Reject;
    };
    let Some(s) = find(fields, "sessionId") else {
        return Reply::Reject;
    };
    let Json::Text(id) = fields[s].value.as_ref() else {
        return Reply::Reject;
    };
    if !valid_id(id) {
        return Reply::Reject;
    }
    let Some(t) = find(fields, "tagId") else {
        return Reply::Reject;
    };
    match fields[t].value.as_ref() {
        Json::Null => Reply::SetSession(id.to_owned(), None),
        Json::Text(tag) => {
            if !valid_id(tag) {
                return Reply::Reject;
            }
            Reply::SetSession(id.to_owned(), Some(tag.to_owned()))
        }
        _ => Reply::Reject,
    }
}
