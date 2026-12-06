#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod pruv;

use hand::{Actor, Anchor, Author, Origin, RawAccess, RawDocument, RawQuote, Reject, Role, Version};
use serde_json::{json, Value};
use std::io::{self, BufRead};

fn number(v: &Value) -> Option<usize> { v.as_u64().and_then(|n| n.try_into().ok()) }
fn n(v: &Value) -> usize { number(v).unwrap() }

fn error(reason: Reject) -> Value {
    json!({"error": match reason {
        Reject::OriginUnknown => "originUnknown",
        Reject::AnchorUnknown => "anchorUnknown",
        Reject::BodyEmpty => "bodyEmpty",
        Reject::BodyTooLong => "bodyTooLong",
        Reject::ViewOnlyDevice => "viewOnlyDevice",
        Reject::PolicyViewer => "policyViewer",
    }})
}
fn result<T>(r: Result<T, Reject>, project: impl FnOnce(T) -> Value) -> Value {
    match r { Ok(x) => project(x), Err(e) => error(e) }
}

fn actor<'a>(value: &'a Value, access: &'a [RawAccess<'a>]) -> Result<Actor<'a>, Reject> {
    let origin = match value["kind"].as_str() {
        Some("owner") => Some(Origin::Owner { place: value["place"].as_str(), read_only: value["readOnly"] == true }),
        Some("participant") => Some(Origin::Participant {
            person_id: value["personId"].as_str(), name: value["name"].as_str(),
            access: value["access"].is_array().then_some(access),
        }),
        _ => None,
    };
    hand::actor_check(value["key"].as_str(), origin)
}
fn raw_access(value: &Value) -> Vec<RawAccess<'_>> {
    value["access"].as_array().into_iter().flatten().map(|item| RawAccess {
        project_id: item["projectId"].as_str(),
        role: match item["role"].as_str() {
            Some("viewer") => Some(Role::Viewer),
            Some("editor") => Some(Role::Editor),
            _ => None,
        },
    }).collect()
}
fn actor_json(actor: Actor<'_>) -> Value {
    match actor {
        Actor::Owner { key, place, read_only } => {
            let mut value = json!({"kind":"owner", "key": key, "place": place});
            if read_only { value["readOnly"] = json!(true); }
            value
        }
        Actor::Participant { key, person_id, name, access } => json!({
            "kind": "participant", "key": key, "personId": person_id, "name": name,
            "access": access.into_iter().map(|item| json!({"projectId": item.project_id, "role":
                if item.role == Role::Editor { "editor" } else { "viewer" }})).collect::<Vec<_>>(),
        }),
    }
}
fn raw_quote(value: &Value) -> RawQuote<'_> {
    RawQuote { quote: value["quote"].as_str(), prefix: value["prefix"].as_str(), suffix: value["suffix"].as_str() }
}
fn anchor_json(anchor: Option<Anchor<'_>>) -> Value {
    match anchor {
        None => Value::Null,
        Some(Anchor::Message(q)) => json!({"quote": q.quote, "prefix": q.prefix, "suffix": q.suffix}),
        Some(Anchor::Document { version, from, to, quote: q, line, buffer_version }) => {
            let version = match version { Version::Null => Value::Null, Version::Hash(hash) => json!(hash) };
            let mut value = json!({"version":version, "from":from, "to":to, "line":line,
                "quote":q.quote, "prefix":q.prefix, "suffix":q.suffix});
            if let Some(v) = buffer_version { value["bufferVersion"] = json!(v); }
            value
        }
    }
}
fn read_count(total: usize, offset: usize, size: usize, budget: usize,
              more: impl Fn(usize, usize, usize, usize) -> bool) -> usize {
    let mut used = 0;
    let mut index = offset;
    while more(index, total, used, budget) {
        index += 1;
        used += size + 1;
    }
    index - offset
}
fn author(value: &Value) -> Author<'_> {
    if value["kind"] == "owner" { Author::Owner }
    else { Author::Participant(value["personId"].as_str().unwrap()) }
}

fn clip_utf16(text: &str, cap: usize) -> &str {
    let mut units = 0;
    for (index, c) in text.char_indices() {
        units += c.len_utf16();
        if units > cap { return &text[..index]; }
    }
    text
}

fn hand_case(op: &str, a: &Value) -> Value {
    match op {
        "id" => json!(a[0].as_str().is_some_and(hand::id_ok)),
        "hash" => json!(hand::hash_ok(a[0].as_str().unwrap())),
        "text" => json!(a[0].as_str().is_some_and(|s| hand::text_ok(s, n(&a[1])))),
        "count" => json!(number(&a[0]).is_some_and(hand::count_ok)),
        "body" => result(hand::body_check(a[0].as_str()), |s| json!(s)),
        "actor" => result(actor(&a[0], &raw_access(&a[0])), actor_json),
        "message" => result(hand::message_anchor((a[0] == true).then(|| raw_quote(&a[1]))), anchor_json),
        "document" | "line" => {
            let fixture = json!({"version":null,"from":0,"to":1,"line":a[0],"quote":"x","prefix":"","suffix":""});
            let v = if op == "line" { &fixture } else { &a[1] };
            let version = v.get("version").and_then(|v| {
                if v.is_null() { Some(Version::Null) } else { v.as_str().map(Version::Hash) }
            });
            let raw = (op == "line" || a[0] == true).then(|| RawDocument {
                version, from: number(&v["from"]), to: number(&v["to"]), quote: raw_quote(v),
                line: number(&v["line"]), buffer_version: v.get("bufferVersion").map(number),
            });
            result(hand::document_anchor(raw), |anchor| {
                let value = anchor_json(anchor);
                if op == "line" { value["line"].clone() } else { value }
            })
        }
        "write" => result(hand::need_write(a[0] == true), |_| json!(true)),
        "viewer" | "policy" | "author" => {
            let raw = raw_access(&a[0]);
            let actor = match actor(&a[0], &raw) {
                Ok(actor) => actor,
                Err(reason) => return error(reason),
            };
            if op == "author" { return json!(hand::same_author(&actor, author(&a[1]))); }
            let project = a[1].as_str();
            let policy = a[2].as_bool();
            if op == "viewer" { json!(hand::viewer_blocked(&actor, project, policy)) }
            else { result(hand::need_policy(&actor, project, policy), |_| json!(true)) }
        }
        "next" => json!(hand::next_offset(n(&a[0]), n(&a[1]), n(&a[2]))),
        "reads" => json!(read_count(n(&a[0]), n(&a[1]), n(&a[2]), n(&a[3]), hand::summary_read_more)),
        "clip" => json!(hand::needs_body_clip(n(&a[0]), n(&a[1]))),
        "rename" => json!(hand::renamed_path(a[0].as_str().unwrap(), a[1].as_str().unwrap())),
        "summary" => {
            let facts: Vec<_> = a[2].as_array().unwrap().iter().map(|row| hand::CommentFact {
                created: row["createdAt"].as_str().unwrap(),
                edited: row["editedAt"].as_str(),
                deleted: row["deletedAt"].as_str(),
            }).collect();
            let shown: Vec<_> = a[3].as_array().unwrap().iter().map(|row| hand::VisibleComment {
                body: row["body"].as_str().unwrap(), deleted: row["deleted"] == true,
            }).collect();
            let s = hand::summary(a[0].as_str().unwrap(), a[1].as_str(), &facts, &shown);
            json!({"updatedAt":s.updated_at, "preview":clip_utf16(s.preview_body, 120), "commentCount":s.comment_count})
        }
        _ => panic!("unknown operation {op}"),
    }
}

#[cfg(pruv)]
fn pruv_case(op: &str, a: &Value) -> Value {
    use pruv::*;
    let s = |i: usize| a[i].as_str().unwrap();
    let int = |i: usize| a[i].as_i64().unwrap();
    match op {
        "id" => json!(id_ok(s(0))),
        "hash" => json!(hash_ok(s(0))),
        "text" => json!(text_ok(s(0), int(1))),
        "count" => json!(count_ok(int(0))),
        "body" => {
            let Some(body) = a[0].as_str().filter(|body| has_body(body)) else { return error(Reject::BodyEmpty) };
            if body_size_ok(body) { json!(body) } else { error(Reject::BodyTooLong) }
        }
        "line" => json!(anchor_line(int(0))),
        "write" => if need_write(a[0] == true) { json!(true) } else { error(Reject::ViewOnlyDevice) },
        "author" => json!(same_author(a[0]["kind"] == "owner", a[1]["kind"] == "owner",
            a[0]["personId"].as_str().unwrap_or(""), a[1]["personId"].as_str().unwrap_or(""))),
        "next" => json!(next_offset(int(0), int(1), int(2))),
        "reads" => json!(read_count(n(&a[0]), n(&a[1]), n(&a[2]), n(&a[3]), |i, t, u, b| {
            summary_read_more(i as i64, t as i64, u as i64, b as i64)
        })),
        "clip" => json!(needs_body_clip(int(0), int(1))),
        "rename" => {
            let path = renamed_path(s(0), s(1));
            #[cfg(llvm)]
            let path = std::str::from_utf8(path.as_slice()).expect("Pruv string is UTF-8");
            json!(path)
        }
        _ => panic!("no Pruv entry for {op}"),
    }
}

fn smoke(cell: &str, iterations: usize) {
    use std::hint::black_box;
    let id = "01234567-89ab-cdef-ABCD-0123456789ab";
    let body = " ".repeat(1_048_576);
    let access: Vec<_> = (0..1000).map(|_| RawAccess { project_id: Some(id), role: Some(Role::Viewer) }).collect();
    let start = std::time::Instant::now();
    for _ in 0..iterations {
        #[cfg(pruv)]
        match cell {
            "id" => { black_box(pruv::id_ok(black_box(id))); }
            "body" => {
                let value = black_box(body.as_str());
                black_box(pruv::has_body(value) && pruv::body_size_ok(value));
            }
            "page" => { black_box(pruv::next_offset(black_box(100), 2, 4)); }
            _ => panic!("unknown Pruv smoke cell"),
        }
        #[cfg(not(pruv))]
        match cell {
            "id" => { black_box(hand::id_ok(black_box(id))); }
            "body" => { let _ = black_box(hand::body_check(Some(black_box(body.as_str())))); }
            "page" => { black_box(hand::next_offset(black_box(100), 2, 4)); }
            "actor" => {
                let _ = black_box(hand::actor_check(Some("key"), Some(Origin::Participant {
                    person_id: Some("p"), name: Some("name"), access: Some(black_box(&access)),
                })));
            }
            _ => panic!("unknown hand smoke cell"),
        }
    }
    println!("{}", start.elapsed().as_nanos());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "perf") {
        smoke(&args[2], args[3].parse().unwrap());
        return;
    }
    for line in io::stdin().lock().lines() {
        let case: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let op = case["op"].as_str().unwrap();
        #[cfg(not(pruv))]
        let value = hand_case(op, &case["args"]);
        #[cfg(pruv)]
        let value = pruv_case(op, &case["args"]);
        println!("{value}");
    }
}
