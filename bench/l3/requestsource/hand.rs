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

const REQUEST_TITLE_MAX: i64 = 120;
#[derive(Clone, Copy)]
struct Run {
    start: usize,
    end: usize,
}

fn failure_table(pattern: &str) -> Vec<usize> {
    let p = pattern.as_bytes();
    let mut fail = Vec::with_capacity(p.len());
    fail.push(0);
    let mut k = 0usize;
    for i in 1..p.len() {
        while k > 0 && p[i] != p[k] {
            k = fail[k - 1];
        }
        if p[i] == p[k] {
            k += 1;
        }
        fail.push(k);
    }
    fail
}

fn occurrence_runs(text: &str, form: &str, start: usize) -> Vec<Run> {
    let fail = failure_table(form);
    let mut runs = Vec::new();
    let mut pending = Run { start: 0, end: 0 };
    let mut k = 0usize;
    let (t, p) = (text.as_bytes(), form.as_bytes());
    for i in start..t.len() {
        while k > 0 && t[i] != p[k] {
            k = fail[k - 1];
        }
        if t[i] == p[k] {
            k += 1;
        }
        if k == p.len() {
            let lo = i + 1 - p.len();
            if pending.end > 0 && pending.end < lo {
                runs.push(pending);
            }
            if pending.end == 0 || pending.end < lo {
                pending.start = lo;
            }
            pending.end = i + 1;
            k = fail[k - 1];
        }
    }
    if pending.end > 0 {
        runs.push(pending);
    }
    runs
}

fn merge_runs(a: &[Run], b: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let (mut x, mut y) = (0, 0);
    while x < a.len() || y < b.len() {
        let next = if y == b.len() || (x < a.len() && a[x].start <= b[y].start) {
            x += 1;
            a[x - 1]
        } else {
            y += 1;
            b[y - 1]
        };
        if let Some(last) = out.last_mut() {
            if last.end >= next.start {
                last.end = last.end.max(next.end);
                continue;
            }
        }
        out.push(next);
    }
    out
}

pub fn redact_provider_keys(text: &str, keys: &[String]) -> String {
    let mut runs = Vec::new();
    for form in keys {
        if form.is_empty() {
            continue;
        }
        if let Some(start) = text.find(form) {
            let next = occurrence_runs(text, form, start);
            runs = if runs.is_empty() {
                next
            } else {
                merge_runs(&runs, &next)
            };
        }
    }
    if runs.is_empty() {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut last = 0;
    for run in &runs {
        out.push_str(part(text, last, run.start));
        out.push_str("<redacted>");
        last = run.end;
    }
    out.push_str(part(text, last, text.len()));
    out
}

fn first_line(s: &str) -> &str {
    if let Some(end) = s.find("\n") {
        if end > 0 && s.as_bytes()[end - 1] == 13 {
            return part(s, 0, end - 1);
        }
        return part(s, 0, end);
    }
    s
}

pub fn request_title(text: &str, keys: &[String]) -> String {
    let mut title = redact_provider_keys(first_line(trim(text)), keys);
    let mut units = 0;
    let mut cut = title.len();
    for (i, c) in title.char_indices() {
        units += c.len_utf16() as i64;
        if units > REQUEST_TITLE_MAX {
            cut = i;
            break;
        }
    }
    title.truncate(cut);
    title
}

fn first_sentence(s: &str) -> &str {
    let (mut ascii_stop, mut wide_stop) = (false, false);
    for (i, c) in s.char_indices() {
        if wide_stop || (ascii_stop && space_at(s, i) > 0) {
            return part(s, 0, i);
        }
        ascii_stop = matches!(c, '.' | '!' | '?');
        wide_stop = matches!(c, '。' | '！' | '？');
    }
    s
}

fn summary(text: &str, title: &Option<String>, keys: &[String]) -> String {
    if let Some(value) = title {
        let line = request_title(value, keys);
        if !line.is_empty() {
            return line;
        }
    }
    request_title(first_sentence(trim(text)), keys)
}

#[derive(Clone, Copy)]
pub enum Kind {
    Schedule,
    Parent,
    Session,
    DelegationResult,
}
#[derive(Clone)]
pub struct RequestSource {
    pub kind: Kind,
    pub id: String,
    pub session_id: Option<String>,
    pub sender_title: Option<String>,
    pub title: String,
}
pub struct RemoteAi {
    pub session_title: Option<String>,
    pub session_id: Option<String>,
}
pub struct Remote {
    pub device: String,
    pub name: Option<String>,
    pub ai: Option<RemoteAi>,
}
pub enum SentFrom {
    Unknown,
    Local,
    Ai(String, Option<String>),
    Remote(Remote),
}

fn sender_title(remote: &Remote, ai: &RemoteAi) -> String {
    let mut label = String::new();
    if let Some(name) = &remote.name {
        label.push_str(name);
    }
    if label.is_empty() {
        label.push_str(&remote.device);
    }
    if let Some(extra) = &ai.session_title {
        if !extra.is_empty() {
            if !label.is_empty() {
                label.push_str(" · ");
            }
            label.push_str(extra);
        }
    }
    label
}
fn remote_id(device: &str, ai: &RemoteAi) -> String {
    if let Some(id) = &ai.session_id {
        return id.clone();
    }
    device.to_owned()
}
fn copy_title(name: &Option<String>) -> Option<String> {
    name.clone()
}
fn remote_source(
    remote: &Remote,
    text: &str,
    title: &Option<String>,
    keys: &[String],
) -> Option<RequestSource> {
    let ai = remote.ai.as_ref()?;
    Some(RequestSource {
        kind: Kind::Session,
        id: remote_id(&remote.device, ai),
        session_id: None,
        sender_title: Some(sender_title(remote, ai)),
        title: summary(text, title, keys),
    })
}
pub fn incoming_request_source(
    parent: &Option<String>,
    sender: &SentFrom,
    text: &str,
    title: &Option<String>,
    scheduled: &Option<RequestSource>,
    keys: &[String],
) -> Option<RequestSource> {
    if scheduled.is_some() {
        return scheduled.clone();
    }
    match sender {
        SentFrom::Ai(id, name) => Some(RequestSource {
            kind: if parent.as_ref() == Some(id) {
                Kind::Parent
            } else {
                Kind::Session
            },
            id: id.clone(),
            session_id: Some(id.clone()),
            sender_title: copy_title(name),
            title: summary(text, title, keys),
        }),
        SentFrom::Remote(remote) => remote_source(remote, text, title, keys),
        _ => None,
    }
}

// Additional source records. Three entries still have repros under gaps/.
use std::collections::{HashMap, HashSet};
#[derive(Clone, Default)]
pub struct Sources {
    pub message: Option<RequestSource>,
    pub results: Option<Vec<RequestSource>>,
}
#[derive(Clone)]
pub struct Part {
    pub id: String,
    pub text: String,
    pub created_at: String,
    pub attachment_ids: Option<Vec<String>>,
    pub request_source: Option<Sources>,
}
#[derive(Clone)]
pub struct Delivery {
    pub delegation_ids: Vec<String>,
    pub chars: i64,
    pub text: Option<String>,
    pub child_ids: Option<Vec<String>>,
}
pub struct Turn {
    pub id: String,
    pub request_source: Option<Sources>,
    pub merged: Option<Vec<Part>>,
    pub delivery: Option<Delivery>,
}
pub struct BranchFirst {
    pub id: String,
    pub request_source: Option<Sources>,
    pub merged: Option<Vec<Part>>,
    pub delivery: Option<Delivery>,
}
pub struct Branch {
    pub first: Option<BranchFirst>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Pending,
    Held,
    Waiting,
}
pub struct Attachment {
    pub id: String,
}
pub struct Item {
    pub id: String,
    pub state: State,
    pub text: String,
    pub delivery: Option<Vec<String>>,
    pub attachments: Option<Vec<Attachment>>,
}
pub struct Session {
    pub parent: Option<String>,
    pub queue: Option<Vec<Item>>,
    pub branch: Option<Branch>,
    pub turns: Vec<Turn>,
}
pub struct Recovery {
    pub origin: String,
    pub redeliver: Option<Delivery>,
}
pub struct TurnStartSpec {
    pub id: String,
    pub merged: Option<Vec<Part>>,
    pub recovery: Option<Recovery>,
    pub from_queue: Option<Vec<Item>>,
    pub origin_approval: Option<String>,
}
pub struct IncomingDelivery {
    pub included: Vec<String>,
    pub text: String,
    pub child_ids: Vec<String>,
    pub sources: Vec<RequestSource>,
}
pub struct Reproduced {
    pub request_source: Option<Sources>,
    pub merged: Option<Vec<Part>>,
}
pub struct CopyOptions {
    pub id: String,
    pub copy_message: bool,
    pub copy_results: bool,
    pub files: HashMap<String, String>,
    pub uuids: Vec<String>,
}

pub fn reproduced_request_source(turn: &Turn, options: &CopyOptions) -> Reproduced {
    let old = turn.request_source.as_ref();
    let message = old
        .filter(|_| options.copy_message)
        .and_then(|s| s.message.clone());
    let results = old
        .filter(|_| options.copy_results)
        .and_then(|s| s.results.clone());
    let request_source =
        (message.is_some() || results.is_some()).then_some(Sources { message, results });
    let mut ids = options.uuids.iter();
    let merged = turn
        .merged
        .as_ref()
        .filter(|parts| {
            options.copy_message
                && parts.iter().any(|p| {
                    p.request_source
                        .as_ref()
                        .is_some_and(|s| s.message.is_some())
                })
        })
        .map(|parts| {
            parts
                .iter()
                .map(|p| {
                    let files: Vec<_> = p
                        .attachment_ids
                        .iter()
                        .flatten()
                        .filter_map(|id| options.files.get(id).cloned())
                        .collect();
                    Part {
                        id: if p.id == turn.id {
                            options.id.clone()
                        } else {
                            ids.next().expect("missing UUID").clone()
                        },
                        text: p.text.clone(),
                        created_at: p.created_at.clone(),
                        attachment_ids: (!files.is_empty()).then_some(files),
                        request_source: p.request_source.clone(),
                    }
                })
                .collect()
        });
    Reproduced {
        request_source,
        merged,
    }
}
pub fn queued_deliveries_for_start<'a>(
    session: &'a Session,
    spec: &TurnStartSpec,
) -> Vec<&'a Item> {
    if spec.from_queue.is_some()
        || spec
            .recovery
            .as_ref()
            .and_then(|r| r.redeliver.as_ref())
            .is_some()
        || spec.origin_approval.is_some()
    {
        return Vec::new();
    }
    session
        .queue
        .iter()
        .flatten()
        .filter(|i| {
            i.state == State::Pending
                && i.delivery.is_some()
                && i.text.is_empty()
                && i.attachments.as_ref().is_none_or(Vec::is_empty)
        })
        .collect()
}
pub fn clear_branch_source(first: &mut Option<BranchFirst>, carried: bool) {
    if let Some(f) = first {
        if carried {
            f.delivery = None;
        }
        f.request_source = None;
        f.merged = None;
    }
}
pub fn apply_turn_delivery(
    session: &mut Session,
    turn: &mut Turn,
    spec: &TurnStartSpec,
    delivery: IncomingDelivery,
) -> bool {
    let first = session
        .branch
        .as_ref()
        .and_then(|b| b.first.as_ref())
        .filter(|f| f.id == spec.id);
    let carried = first.and_then(|f| f.delivery.as_ref());
    if let Some(s) = first.and_then(|f| f.request_source.as_ref()) {
        turn.request_source = Some(s.clone());
    }
    if let Some(m) = first
        .and_then(|f| f.merged.as_ref())
        .or(spec.merged.as_ref())
    {
        turn.merged = Some(m.clone());
    }
    if let Some(d) = carried {
        turn.delivery = Some(d.clone());
    } else if let Some((origin, d)) = spec
        .recovery
        .as_ref()
        .and_then(|r| r.redeliver.as_ref().map(|d| (&r.origin, d)))
    {
        turn.delivery = Some(d.clone());
        let mut ids: HashSet<&str> = d.delegation_ids.iter().map(String::as_str).collect();
        let start = session
            .turns
            .iter()
            .position(|t| &t.id == origin)
            .unwrap_or_else(|| session.turns.len().saturating_sub(1));
        let mut sources = Vec::new();
        for previous in &session.turns[start..] {
            if let Some(results) = previous
                .request_source
                .as_ref()
                .and_then(|s| s.results.as_ref())
            {
                for source in results {
                    if ids.remove(source.id.as_str()) {
                        sources.push(source.clone());
                    }
                }
            }
        }
        if !sources.is_empty() {
            turn.request_source
                .get_or_insert_with(Default::default)
                .results = Some(sources);
        }
    } else if !delivery.included.is_empty() {
        turn.delivery = Some(Delivery {
            delegation_ids: delivery.included,
            chars: delivery.text.encode_utf16().count() as i64,
            text: Some(delivery.text),
            child_ids: (!delivery.child_ids.is_empty()).then_some(delivery.child_ids),
        });
        turn.request_source
            .get_or_insert_with(Default::default)
            .results = Some(delivery.sources);
    }
    carried.is_some()
}
