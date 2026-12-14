#[cfg(hand)]
include!("hand.rs");
#[cfg(generated)]
include!("work/gen.rs");
#[cfg(native)]
include!("work/llvm.rs");
use serde_json::{json, Value as V};
fn text(x: &V) -> String {
    x.as_str().unwrap_or_default().to_owned()
}
fn flag(x: &V) -> bool {
    x.as_bool().unwrap_or_default()
}
fn rows(x: &V) -> std::slice::Iter<'_, V> {
    x.as_array().map(Vec::as_slice).unwrap_or_default().iter()
}
fn session(s: &V) -> Session {
    Session {
        id: text(&s["id"]),
        title: text(&s["title"]),
        path: text(&s["projectPath"]),
        updated: text(&s["updatedAt"]),
        engine: text(&s["engine"]),
        temporary: flag(&s["temporary"]),
        allowed: flag(&s["allowed"]),
        alive: s["alive"] != false,
        tasks: rows(&s["delegations"])
            .map(|d| Task {
                id: text(&d["id"]),
                turn: text(&d["turnId"]),
                description: text(&d["description"]),
                task: text(&d["task"]),
                archived: flag(&d["archived"]["task"]),
                full: d["full"].as_str().map(String::from),
            })
            .collect(),
        results: rows(&s["childResults"])
            .map(|r| Child {
                id: text(&r["id"]),
                session: text(&r["childSessionId"]),
                title: text(&r["childTitle"]),
            })
            .collect(),
        turns: rows(&s["turns"])
            .map(|t| {
                let d = &t["delivery"];
                Turn {
                    id: text(&t["id"]),
                    created: text(&t["createdAt"]),
                    prompt: text(&t["prompt"]),
                    reply: text(&t["reply"]),
                    kept: flag(&t["kept"]),
                    attachments: rows(&t["attachments"]).map(|x| text(&x["name"])).collect(),
                    steers: rows(&t["steers"])
                        .map(|x| Named {
                            id: text(&x["id"]),
                            text: text(&x["text"]),
                        })
                        .collect(),
                    files: rows(&t["resultFiles"]).map(|x| text(&x["path"])).collect(),
                    actions: rows(&t["appActions"])
                        .map(|x| Action {
                            action: text(&x["action"]),
                            code: text(&x["code"]),
                            summary: text(&x["summary"]),
                            detail: text(&x["display"]["detail"]),
                        })
                        .collect(),
                    delivery: !d.is_null(),
                    chars: d["chars"].as_i64().unwrap_or_default(),
                    delivered: text(&d["text"]),
                    ids: rows(&d["delegationIds"]).map(text).collect(),
                    children: rows(&d["childIds"]).map(text).collect(),
                }
            })
            .collect(),
    }
}
fn result(r: Results) -> V {
    if r.query.is_empty() {
        return V::Null;
    }
    let sessions:Vec<_>=r.sessions.iter().map(|g|{
 let hits:Vec<_>=g.hits.iter().map(|h|json!({"turnId":h.turn,"target":h.target,"where":h.area,"snippet":h.snippet,"at":h.at})).collect();
 json!({"sessionId":g.id,"title":g.title,"updatedAt":g.updated,"engine":g.engine,"titleMatch":g.title_match,"hits":hits,"more":g.more})
 }).collect();
    let mut v = json!({"query":r.query,"sessions":sessions,"truncated":r.truncated});
    if r.skipped > 0 {
        v["skipped"] = json!(r.skipped)
    }
    v
}
fn item(d: Detail) -> V {
    let mut areas = vec![];
    if !d.area.is_empty() {
        areas.push(d.area)
    }
    if d.delivery_match {
        areas.push("delivery".into())
    }
    let mut v = json!({"turnId":d.turn,"where":areas});
    if d.delivery {
        let tasks: Vec<_> = d
            .tasks
            .iter()
            .map(|t| json!({"id":t.id,"name":t.text}))
            .collect();
        let children: Vec<_> = d
            .children
            .iter()
            .map(|t| json!({"id":t.id,"title":t.text}))
            .collect();
        v["delivery"] = json!({"chars":d.chars,"delegationCount":d.task_count,"childCount":d.child_count,"delegations":tasks,"children":children});
    }
    v
}
fn main() {
    let input: V = serde_json::from_slice(&std::fs::read("work/cases.json").unwrap()).unwrap();
    if std::env::args().len() > 1 {
        let t = "경로/패치.rs";
        let now = std::time::Instant::now();
        for _ in 0..20000 {
            std::hint::black_box(score(std::hint::black_box("팿"), t));
        }
        println!("{}", now.elapsed().as_nanos() / 20000);
        return;
    }
    for c in rows(&input) {
        let q = text(&c["q"]);
        if c["text"].is_string() {
            let r = score(&q, &text(&c["text"]));
            println!(
                "{}",
                json!([
                    r.tokens,
                    r.matched.unwrap_or(-1),
                    format!("{:016x}", r.path.unwrap_or(-1.).to_bits())
                ])
            );
            continue;
        }
        let list: Vec<_> = rows(&c["list"]).map(session).collect();
        let p = flag(&c["participant"]);
        let display = Display {
            hide: flag(&c["hide"]),
            english: flag(&c["english"]),
            keys: rows(&c["keys"]).map(text).collect(),
            escaped: rows(&c["escaped"]).map(text).collect(),
        };
        let r = search(&display, &list, &q, p, c["skip"].as_i64().unwrap());
        let ids: Vec<_> = find(&display, &list[0], &q, p, false)
            .into_iter()
            .map(|d| d.turn)
            .collect();
        let detail: Vec<_> = if p {
            vec![]
        } else {
            find(&display, &list[0], &q, false, true)
                .into_iter()
                .map(item)
                .collect()
        };
        println!("{}", json!([result(r), ids, detail]));
    }
}
