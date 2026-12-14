#[path = "../asyncdisp/hand/asyncdisp.rs"]
mod asyncdisp;
#[path = "../keyredact/hand/keyredact.rs"]
mod keyredact;
struct Display {
    hide: bool,
    english: bool,
    keys: Vec<String>,
    escaped: Vec<String>,
}
#[path = "../searchmatch/hand/searchmatch.rs"]
mod searchmatch;
mod snippet;
pub struct Action {
    action: String,
    code: String,
    summary: String,
    detail: String,
}
pub struct Named {
    id: String,
    text: String,
}
pub struct Task {
    id: String,
    turn: String,
    description: String,
    task: String,
    archived: bool,
    full: Option<String>,
}
pub struct Turn {
    id: String,
    created: String,
    prompt: String,
    reply: String,
    kept: bool,
    attachments: Vec<String>,
    steers: Vec<Named>,
    files: Vec<String>,
    actions: Vec<Action>,
    delivery: bool,
    chars: i64,
    delivered: String,
    ids: Vec<String>,
    children: Vec<String>,
}
pub struct Child {
    id: String,
    session: String,
    title: String,
}
pub struct Session {
    id: String,
    title: String,
    path: String,
    updated: String,
    engine: String,
    temporary: bool,
    allowed: bool,
    alive: bool,
    turns: Vec<Turn>,
    tasks: Vec<Task>,
    results: Vec<Child>,
}
pub struct Hit {
    turn: String,
    target: String,
    area: String,
    snippet: String,
    at: String,
}
pub struct Group {
    id: String,
    title: String,
    updated: String,
    engine: String,
    title_match: bool,
    hits: Vec<Hit>,
    more: i64,
}
pub struct Results {
    query: String,
    sessions: Vec<Group>,
    truncated: bool,
    skipped: i64,
}
struct Scan {
    hits: Vec<Hit>,
    count: i64,
    first: String,
}
pub struct Detail {
    turn: String,
    areas: Vec<String>,
    delivery: bool,
    chars: i64,
    task_count: i64,
    child_count: i64,
    tasks: Vec<Named>,
    children: Vec<Named>,
}
pub struct Score {
    tokens: Vec<String>,
    matched: Option<i64>,
    path: Option<f64>,
}
fn trim_query(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() && c != '\u{85}' || c == '\u{feff}')
}
fn nfc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    if s.is_ascii() {
        s.to_owned()
    } else {
        s.nfc().collect::<String>()
    }
}
fn fold(c: u8) -> u8 {
    c.to_ascii_lowercase()
}
fn spot(s: &str, q: &str) -> Option<usize> {
    for (i, _) in s.char_indices() {
        if i + q.len() > s.len() {
            break;
        }
        let mut k = 0;
        while k < q.len() && fold(s.as_bytes()[i + k]) == fold(q.as_bytes()[k]) {
            k += 1
        }
        if k == q.len() && s.is_char_boundary(i + k) {
            return Some(i);
        }
    }
    None
}
fn found_path(path: &str, q: &str) -> bool {
    let key = nfc(path);
    found(&key, q)
}
fn found(s: &str, q: &str) -> bool {
    spot(s, q).is_some()
}
fn field(
    p: &Display,
    t: &Turn,
    q: &str,
    area: &str,
    id: &str,
    value: &str,
    first: bool,
    a: &mut Scan,
) {
    if first && a.count > 0 {
        return;
    }
    if let Some(i) = spot(value, q) {
        a.count += 1;
        if first {
            a.first = area.into();
            return;
        }
        if a.hits.len() >= 3 {
            return;
        }
        let mut target = String::new();
        if area == "steer" {
            target = "steer:".into()
        }
        if area == "delegation" {
            target = "delegation:".into()
        }
        target.push_str(id);
        if matches!(area, "reply" | "result" | "tool") {
            target.push_str(":reply")
        }
        a.hits.push(Hit {
            turn: t.id.clone(),
            target,
            area: area.into(),
            snippet: if p.hide {
                hidden(&redact(p, value), q)
            } else {
                snippet::snippet(value, i, i + q.len(), false)
            },
            at: t.created.clone(),
        });
    }
}
fn fields(
    p: &Display,
    s: &Session,
    t: &Turn,
    q: &str,
    participant: bool,
    first: bool,
    code: bool,
    a: &mut Scan,
) {
    display(p, t, q, "prompt", &t.id, &t.prompt, first, a);
    if !participant {
        for f in &t.attachments {
            let name = nfc(f);
            field(p, t, q, "attachment", &t.id, &name, first, a)
        }
        for r in &t.steers {
            display(p, t, q, "steer", &r.id, &r.text, first, a)
        }
    }
    field(p, t, q, "reply", &t.id, &t.reply, first, a);
    if participant {
        return;
    }
    for f in &t.files {
        let name = nfc(f);
        field(p, t, q, "result", &t.id, &name, first, a)
    }
    for r in &t.actions {
        if first && a.count > 0 {
            return;
        }
        let mut line = r.action.clone();
        line.push(' ');
        if code {
            line.push_str(&r.code)
        }
        line.push(' ');
        line.push_str(&r.summary);
        line.push(' ');
        line.push_str(&r.detail);
        field(p, t, q, "tool", &t.id, &line, first, a)
    }
    for d in &s.tasks {
        if first && a.count > 0 {
            return;
        }
        if d.turn != t.id {
            continue;
        }
        let v = if d.archived {
            d.full.as_ref().unwrap_or(&d.task)
        } else {
            &d.task
        };
        field(p, t, q, "delegation", &d.id, v, first, a)
    }
}
fn newest(a: &Session, b: &Session) -> std::cmp::Ordering {
    b.updated.cmp(&a.updated)
}
fn search(p: &Display, list: &Vec<Session>, query: &str, participant: bool, skip: i64) -> Results {
    let pattern = nfc(query);
    let q = trim_query(&pattern);
    let mut rows = Vec::new();
    if q.is_empty() || q.encode_utf16().count() > 200 {
        return Results {
            query: String::new(),
            sessions: rows,
            truncated: false,
            skipped: 0,
        };
    }
    let mut cut = false;
    let mut skipped = 0;
    let mut order = Vec::new();
    for s in list {
        if !s.temporary && (!participant || s.allowed) {
            order.push(s)
        }
    }
    order.sort_by(|a, b| newest(a, b));
    let mut accepted = 0;
    for s in order {
        let title = found(&s.title, q) || (!participant && found_path(&s.path, q));
        if skipped < skip && title {
            skipped += 1;
            continue;
        }
        let mut a = Scan {
            hits: vec![],
            count: 0,
            first: String::new(),
        };
        for t in s.turns.iter().rev() {
            if !t.kept {
                fields(p, s, t, q, participant, skipped < skip, true, &mut a)
            }
            if skipped < skip && a.count > 0 {
                break;
            }
        }
        if a.count == 0 && !title {
            continue;
        }
        if skipped < skip {
            skipped += 1;
            continue;
        }
        if accepted >= 50 {
            cut = true;
            break;
        }
        accepted += 1;
        if !s.alive {
            continue;
        }
        let engine = if s.engine.is_empty() {
            "codex".into()
        } else {
            s.engine.clone()
        };
        let more = (a.count - a.hits.len() as i64).max(0);
        rows.push(Group {
            id: s.id.clone(),
            title: if p.hide {
                redact(p, &s.title)
            } else {
                s.title.clone()
            },
            updated: s.updated.clone(),
            engine,
            title_match: title,
            hits: a.hits,
            more,
        })
    }
    Results {
        query: q.into(),
        sessions: rows,
        truncated: cut,
        skipped: skip,
    }
}
fn clip(s: &str) -> String {
    let mut left = 40;
    for (i, c) in s.char_indices() {
        if c.len_utf16() > left {
            return s[..i].into();
        }
        left -= c.len_utf16()
    }
    s.into()
}
fn member(ids: &Vec<String>, id: &str) -> bool {
    ids.iter().any(|k| k == id)
}
fn name(s: &Session, id: &str) -> String {
    for d in &s.tasks {
        if d.id == id {
            if !d.description.is_empty() {
                return clip(&d.description);
            }
            if !d.task.is_empty() {
                return clip(&d.task);
            }
            break;
        }
    }
    clip(id)
}
fn find(p: &Display, s: &Session, query: &str, participant: bool, detail: bool) -> Vec<Detail> {
    let pattern = nfc(query);
    let q = trim_query(&pattern);
    let mut items = vec![];
    if (!detail && q.is_empty()) || q.encode_utf16().count() > 200 || (participant && !s.allowed) {
        return items;
    }
    for t in &s.turns {
        let mut a = Scan {
            hits: vec![],
            count: 0,
            first: String::new(),
        };
        if !q.is_empty() {
            fields(p, s, t, q, participant, true, detail, &mut a)
        }
        let show = detail && t.delivery;
        let matched = show && (q.is_empty() || found(&t.delivered, q));
        if a.count == 0 && !matched {
            continue;
        }
        let mut tasks = vec![];
        let mut children = vec![];
        if show {
            for id in &t.ids {
                if tasks.len() >= 3 {
                    break;
                }
                if !member(&t.children, id) {
                    tasks.push(Named {
                        id: id.clone(),
                        text: name(s, id),
                    })
                }
            }
            for id in &t.children {
                if children.len() >= 3 {
                    break;
                }
                for r in &s.results {
                    if r.id == *id {
                        children.push(Named {
                            id: r.session.clone(),
                            text: clip(&r.title),
                        });
                        break;
                    }
                }
            }
        }
        let mut areas = vec![];
        if detail && !a.first.is_empty() {
            areas.push(a.first)
        }
        if matched {
            areas.push("delivery".into())
        }
        items.push(Detail {
            turn: t.id.clone(),
            areas,
            delivery: show,
            chars: t.chars,
            task_count: t.ids.len() as i64 - t.children.len() as i64,
            child_count: t.children.len() as i64,
            tasks,
            children,
        })
    }
    items
}
fn normalized(s: &str) -> String {
    for i in 0..s.len() {
        if s.as_bytes()[i] >= 128 {
            let canonical = nfc(s);
            return canonical.to_lowercase();
        }
    }
    s.to_lowercase()
}
fn score(query: &str, target: &str) -> Score {
    let lower = normalized(query);
    let text = normalized(target);
    evaluate(split_words(&lower), &text)
}
fn split_words(lower: &str) -> Vec<String> {
    let mut tokens = vec![];
    let mut start = 0;
    for (i, c) in lower.char_indices() {
        if (c.is_whitespace() && c as u32 != 133) || c as u32 == 65279 {
            if start < i {
                tokens.push(lower[start..i].into())
            }
            start = i + c.len_utf8()
        }
    }
    if start < lower.len() {
        tokens.push(lower[start..].into())
    }
    tokens
}
fn evaluate(tokens: Vec<String>, text: &str) -> Score {
    if tokens.len() > 1000 || text.len() > 1048576 {
        return Score {
            tokens,
            matched: None,
            path: None,
        };
    }
    Score {
        matched: searchmatch::match_score(&tokens, text),
        path: searchmatch::path_match_score(&tokens, text),
        tokens,
    }
}

fn redact(p: &Display, s: &str) -> String {
    keyredact::redact_provider_keys(s, &p.keys, &p.escaped)
}
fn hidden(shown: &str, q: &str) -> String {
    if let Some(i) = spot(shown, q) {
        snippet::snippet(shown, i, i + q.len(), true)
    } else {
        snippet::snippet(shown, 0, 0, true)
    }
}
fn display(
    p: &Display,
    t: &Turn,
    q: &str,
    area: &str,
    id: &str,
    value: &str,
    first: bool,
    a: &mut Scan,
) {
    if first && a.count > 0 {
        return;
    }
    if value.contains("<send_user_message_question_reply>") {
        let lang = if p.english {
            asyncdisp::Lang::En
        } else {
            asyncdisp::Lang::Ko
        };
        let shown = asyncdisp::async_reply_display(value, lang);
        field(p, t, q, area, id, &shown, first, a)
    } else {
        field(p, t, q, area, id, value, first, a)
    }
}
