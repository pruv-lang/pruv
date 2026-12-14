#[path = "media.rs"]
mod hand;
#[path = "work/media.rs"]
mod sol;
include!("codec.rs");
mod generated {
    pub use super::sol::{
        media_stream, pruv_m_t_2_4_root_13_ActivityState as ActivityState,
        pruv_m_t_2_4_root_7_WebKind as WebKind, pruv_m_t_2_4_root_9_WebStatus as WebStatus, Change,
        Event, Hit, Method,
    };
}
fn time(input: &mut Input) -> Option<i64> {
    match input.0.next().unwrap() {
        "-" => None,
        n => Some(n.parse().unwrap()),
    }
}
fn optional(fields: &mut Vec<String>, key: &str, s: &str) {
    if !s.is_empty() {
        fields.push(format!(r#""{}":{}"#, key, quote(s)));
    }
}
macro_rules! lane {
    ($name:ident,$m:ident) => {
        fn $name(line: &str) -> String {
            use $m::*;
            let mut input = Input(line.split('\t'));
            let events = input.rows(|r| Event {
                method: match r.0.next().unwrap() {
                    "item/started" => Method::Start,
                    "item/completed" => Method::Complete,
                    "close" => Method::Close,
                    _ => panic!(),
                },
                id: r.string(),
                ty: r.string(),
                status: r.string(),
                started: time(r),
                completed: time(r),
                query: r.string(),
                action: r.string(),
                action_query: r.string(),
                queries: r.rows(|r| r.string()),
                url: r.string(),
                pattern: r.string(),
                results: r.rows(|r| Hit {
                    url: r.string(),
                    title: r.string(),
                    snippet: r.string(),
                }),
                path: r.string(),
                revised: r.opt(),
                old_prompt: r.string(),
                saved: r.opt(),
                old_saved: r.string(),
                changes: r.rows(|r| Change {
                    path: r.string(),
                    moved: r.string(),
                    kind: r.string(),
                    diff: r.string(),
                }),
            });
            assert!(input.0.next().is_none());
            let mut out = Vec::new();
            for f in media_stream(&events, 1700000000000) {
                if f.dropped {
                    out.push(r#"{"kind":"activity-dropped"}"#.to_owned());
                }
                if let Some(a) = f.activity {
                    let status = match a.status.unwrap() {
                        ActivityState::Running => "running",
                        ActivityState::Completed => "completed",
                        ActivityState::Failed => "failed",
                        ActivityState::Declined => "declined",
                        _ => unreachable!(),
                    };
                    let mut fields = vec![format!(
                        r#""id":{},"kind":{},"startedAt":{},"title":{},"status":"{}""#,
                        quote(&a.id),
                        quote(&a.kind),
                        a.started,
                        quote(&a.title),
                        status
                    )];
                    if let Some(t) = a.completed {
                        fields.push(format!(r#""completedAt":{}"#, t));
                    }
                    optional(&mut fields, "imagePath", &a.image_path);
                    optional(&mut fields, "detail", &a.detail);
                    if a.truncated {
                        fields.push(r#""truncated":true"#.into());
                    }
                    if let Some(s) = a.stat {
                        fields.push(format!(
                            r#""diffStat":{{"added":{},"removed":{}}}"#,
                            s.added, s.removed
                        ));
                    }
                    if let Some(w) = a.wire {
                        let args = if w.prompt.is_empty() {
                            String::new()
                        } else {
                            format!(r#","args":{{"prompt":{}}}"#, quote(&w.prompt))
                        };
                        fields.push(format!(
                            r#""titleI18n":{{"key":{}{}}}"#,
                            quote(&w.key),
                            args
                        ));
                    }
                    out.push(format!(
                        r#"{{"kind":"activity","activity":{{{}}}}}"#,
                        fields.join(",")
                    ));
                }
                if let Some(w) = f.web {
                    let action = match w.action {
                        WebKind::Search => "search",
                        WebKind::Open => "open",
                        WebKind::Find => "find",
                    };
                    let status = match w.status {
                        WebStatus::Failed => "failed",
                        WebStatus::Ok => "ok",
                        WebStatus::Empty => "empty",
                        WebStatus::Unknown => "unknown",
                    };
                    let mut fields = vec![format!(
                        r#""kind":"web","itemId":{},"action":"{}","status":"{}""#,
                        quote(&w.id),
                        action,
                        status
                    )];
                    optional(&mut fields, "url", &w.url);
                    optional(&mut fields, "query", &w.query);
                    if !w.results.is_empty() {
                        let hits = w
                            .results
                            .iter()
                            .map(|r| {
                                let mut h = vec![format!(r#""url":{}"#, quote(&r.url))];
                                optional(&mut h, "title", &r.title);
                                optional(&mut h, "snippet", &r.snippet);
                                format!("{{{}}}", h.join(","))
                            })
                            .collect::<Vec<_>>();
                        fields.push(format!(r#""results":[{}]"#, hits.join(",")));
                    }
                    out.push(format!("{{{}}}", fields.join(",")));
                }
                if let Some(i) = f.image {
                    let mut fields = vec![format!(
                        r#""kind":"generated-image","path":{},"callId":{}"#,
                        quote(&i.path),
                        quote(&i.id)
                    )];
                    optional(&mut fields, "prompt", &i.prompt);
                    out.push(format!("{{{}}}", fields.join(",")));
                }
            }
            format!("[{}]", out.join(","))
        }
    };
}
lane!(baseline, hand);
lane!(actual, generated);
fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}\t{}", baseline(&line), actual(&line));
    }
}
