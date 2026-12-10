// LMAP-PG / LMAP-ABZ hand Rust: deliveryRequestId and deliveryText of src/backend/automation/deliver.ts at Lair
// dc75b4738. An empty title or content type omits its line (the TS rule is string truthiness).

pub enum Event {
    Tick(String, String),                       // task id, event id
    Delegation(String, String, String, String), // delegation id, state, title, excerpt
    Task(String, String, String),               // task id, event id, result
    Webhook(String, String),                    // content type, body
    Connector(String, String),                  // connector id, JSON text
}

struct Trim {
    start: usize,
    end: usize,
}

fn ascii_space(byte: u8) -> bool {
    byte == b' ' || (9 <= byte && byte <= 13)
}

fn trim_bounds(text: &str) -> Trim {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && ascii_space(bytes[start]) {
        start += 1;
    }
    while start < end && ascii_space(bytes[end - 1]) {
        end -= 1;
    }
    Trim { start, end }
}

fn cut_offset(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            let width = if byte >= 240 { 2 } else { 1 };
            if units + width > 40_000 {
                return i;
            }
            units += width;
        }
        i += 1;
    }
    i
}

pub fn request_id_shape(hex: &str) -> String {
    let mut out = String::with_capacity(36);
    out.push_str(&hex[..8]);
    out.push_str("-");
    out.push_str(&hex[8..12]);
    out.push_str("-");
    out.push_str(&hex[12..16]);
    out.push_str("-");
    out.push_str(&hex[16..20]);
    out.push_str("-");
    out.push_str(&hex[20..32]);
    out
}

pub fn payload_len(event: &Event) -> i64 {
    match event {
        Event::Tick(task, id) => {
            return (task.len() + id.len()) as i64;
        }
        Event::Delegation(id, state, title, excerpt) => {
            return (id.len() + state.len() + title.len() + excerpt.len()) as i64;
        }
        Event::Task(task, id, outcome) => {
            return (task.len() + id.len() + outcome.len()) as i64;
        }
        Event::Webhook(content_type, body) => {
            return (content_type.len() + body.len()) as i64;
        }
        Event::Connector(id, json) => {
            return (id.len() + json.len()) as i64;
        }
    }
}

// the text length when every payload and the prefix are empty
pub fn base_len(event: &Event) -> i64 {
    match event {
        Event::Tick(..) => {
            return 38;
        }
        Event::Delegation(..) => {
            return 47;
        }
        Event::Task(..) => {
            return 47;
        }
        Event::Webhook(..) => {
            return 28;
        }
        Event::Connector(..) => {
            return 35;
        }
    }
}

pub fn delivery_text(event: &Event, prefix: &str) -> String {
    let trim = trim_bounds(prefix);
    let head = if trim.start < trim.end { trim.end - trim.start + 2 } else { 0 };
    let body = match event {
        Event::Tick(task, id) => 38 + task.len() + id.len(),
        Event::Delegation(id, state, title, excerpt) => {
            47 + id.len() + state.len() + (if title.is_empty() { 0 } else { 8 + title.len() }) + excerpt.len()
        }
        Event::Task(task, id, outcome) => 47 + task.len() + id.len() + outcome.len(),
        Event::Webhook(content_type, content) => {
            28 + (if content_type.is_empty() { 0 } else { 15 + content_type.len() }) + content.len()
        }
        Event::Connector(id, json) => 35 + id.len() + json.len(),
    };

    let mut out = String::with_capacity(head + body);
    if trim.start < trim.end {
        out.push_str(&prefix[trim.start..trim.end]);
        out.push_str("\n\n");
    }
    match event {
        Event::Tick(task, id) => {
            out.push_str("[lair task event: tick]\ntask: ");
            out.push_str(task);
            out.push_str("\nevent: ");
            out.push_str(id);
        }
        Event::Delegation(id, state, title, excerpt) => {
            out.push_str("[lair task event: delegation]\ndelegation: ");
            out.push_str(id);
            out.push_str(" (");
            out.push_str(state);
            out.push_str(")");
            if !title.is_empty() {
                out.push_str("\ntitle: ");
                out.push_str(title);
            }
            out.push_str("\n\n");
            out.push_str(excerpt);
        }
        Event::Task(task, id, outcome) => {
            out.push_str("[lair task event: task]\ntask: ");
            out.push_str(task);
            out.push_str("\nevent: ");
            out.push_str(id);
            out.push_str("\nresult: ");
            out.push_str(outcome);
        }
        Event::Webhook(content_type, content) => {
            out.push_str("[lair task event: webhook]");
            if !content_type.is_empty() {
                out.push_str("\ncontent-type: ");
                out.push_str(content_type);
            }
            out.push_str("\n\n");
            out.push_str(content);
        }
        Event::Connector(id, json) => {
            out.push_str("[lair task event: connector]\nid: ");
            out.push_str(id);
            out.push_str("\n\n");
            out.push_str(json);
        }
    }
    if out.len() > 40_000 {
        let end = cut_offset(&out);
        out.truncate(end);
    }
    out
}
