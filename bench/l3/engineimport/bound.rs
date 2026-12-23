use crate::{
    data::*,
    json::{self, JsonDocument},
};
use std::collections::HashSet;
pub struct Binding {
    pub key: String,
    pub session: String,
}
struct Index {
    seen: HashSet<String>,
    entries: Vec<Binding>,
}
fn add(out: &mut Index, engine: &str, thread: &str, session: &str) {
    let key = format!("{engine}:{thread}");
    if out.seen.insert(key.clone()) {
        out.entries.push(Binding {
            key,
            session: copy(session),
        })
    }
}
fn threads(d: &JsonDocument, s: i64, id: &str, out: &mut Index) {
    let origin = field(d, s, "externalThread");
    if kind(d, origin) == 6 {
        let engine = get(d, origin, "engine");
        add(out, &engine, &get(d, origin, "thread"), id);
        let mut f = first(d, field(d, origin, "forks"));
        while f >= 0 {
            add(out, &engine, &text(d, f), id);
            f = next(d, f)
        }
    }
    let cli = get(d, field(d, s, "terminal"), "cliSession");
    if !cli.is_empty() {
        let engine = field(d, s, "engine");
        if kind(d, engine) == 4 {
            add(out, &text(d, engine), &cli, id)
        } else {
            add(out, "codex", &cli, id)
        }
    }
    let slots = field(d, s, "engineThreads");
    if kind(d, slots) != 6 {
        return;
    }
    let mut k = slots + 1;
    while k < d.record(slots)[3] {
        let t = get(d, k + 1, "threadId");
        if !t.is_empty() {
            let slot: String = char::decode_utf16(json::units(d.span(d.record(k))))
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect();
            add(out, slot.split(':').next().unwrap(), &t, id);
        }
        k = d.record(k + 1)[3];
    }
}
pub fn index(input: &[u8], temporary_prefix: &str) -> Vec<Binding> {
    let mut out = Index {
        seen: HashSet::new(),
        entries: vec![],
    };
    if let Some(d) = json::parse_json(input) {
        let mut s = first(&d, 0);
        while s >= 0 {
            let id = get(&d, s, "id");
            if !flag(&d, s, "temporary") && !id.starts_with(temporary_prefix) {
                threads(&d, s, &id, &mut out)
            }
            s = next(&d, s);
        }
    }
    out.entries
}
