#[path = "activity.rs"]
mod hand;
#[path = "work/activity.rs"]
mod sol;
include!("../codexact/codec.rs");
macro_rules! lane {
    ($name:ident,$m:ident) => {
        mod $name {
            use super::{quote, $m::*, Input};
            pub fn decode(line: &str) -> Vec<Event> {
                Input(line.split(' ')).rows(|r| {
                    let method = match r.0.next().unwrap() {
                        "thinking" => Method::Thinking,
                        "note" => Method::Note,
                        "notice" => Method::Notice,
                        "toolUse" => Method::Use,
                        "toolStart" => Method::Start,
                        "toolResult" => Method::Result,
                        "close" => Method::Close,
                        _ => panic!(),
                    };
                    Event {
                        method,
                        id: r.string(),
                        now: r.number(),
                        done: r.flag(),
                        body: r.string(),
                        wire: Wire {
                            key: r.string(),
                            args: r.rows(|a| Arg {
                                name: a.string(),
                                text: a.string(),
                                number: a.0.next().unwrap().parse().ok(),
                            }),
                        },
                        name: r.string(),
                        note: r.string(),
                        query: r.string(),
                        url: r.string(),
                        failed: r.flag(),
                        declined: r.flag(),
                        content: r.rows(|p| Content {
                            text: p.opt(),
                            kind: p.opt(),
                        }),
                        detail: r.flag(),
                        results: r.flag(),
                        groups: r.rows(|g| Group {
                            content: g.rows(|h| Hit {
                                url: h.string(),
                                title: h.string(),
                            }),
                        }),
                        code: r.0.next().unwrap().parse().ok(),
                        label: r.string(),
                        final_url: r.string(),
                    }
                })
            }
            pub fn process(events: &Vec<Event>) -> Vec<Frame> {
                activity_stream(events)
            }
            fn optional(f: &mut Vec<String>, name: &str, s: &str) {
                if !s.is_empty() {
                    f.push(format!("{}:{}", quote(name), quote(s)));
                }
            }
            pub fn run(line: &str) -> String {
                dump(process(&decode(line)))
            }
            pub fn measure(events: &Vec<Event>) {
                std::hint::black_box(process(events));
            }
            pub fn dump(frames: Vec<Frame>) -> String {
                let mut rows = Vec::new();
                for frame in frames {
                    if let Some(w) = frame.web {
                        let mut f = vec![
                            r#""kind":"web""#.into(),
                            format!("\"itemId\":{}", quote(&w.id)),
                        ];
                        for (name, value) in [
                            ("query", w.query),
                            ("url", w.url),
                            ("finalUrl", w.final_url),
                            ("action", w.action),
                            ("status", w.status),
                            ("error", w.error),
                        ] {
                            optional(&mut f, name, &value);
                        }
                        if let Some(n) = w.code {
                            f.push(format!("\"code\":{}", n));
                        }
                        if !w.hits.is_empty() {
                            let hits = w
                                .hits
                                .iter()
                                .map(|h| {
                                    let mut data = vec![format!("\"url\":{}", quote(&h.url))];
                                    optional(&mut data, "title", &h.title);
                                    format!("{{{}}}", data.join(","))
                                })
                                .collect::<Vec<_>>();
                            f.push(format!("\"results\":[{}]", hits.join(",")));
                        }
                        rows.push(format!("{{{}}}", f.join(",")));
                    }
                    if frame.dropped {
                        rows.push(r#"{"kind":"activity-dropped"}"#.into());
                    }
                    if let Some(a) = frame.activity {
                        let mut f = vec![format!(
                            r#""id":{},"kind":{},"status":{},"startedAt":{},"title":{}"#,
                            quote(&a.id),
                            quote(&a.kind),
                            quote(&a.status),
                            a.start,
                            quote(&a.title)
                        )];
                        if a.end != 0 {
                            f.push(format!("\"completedAt\":{}", a.end));
                        }
                        if let Some(n) = a.duration {
                            f.push(format!("\"durationMs\":{}", n));
                        }
                        if let Some(b) = a.asks {
                            f.push(format!("\"asksUser\":{}", b));
                        }
                        optional(&mut f, "detail", &a.detail);
                        optional(&mut f, "noteId", &a.note);
                        if a.truncated {
                            f.push("\"truncated\":true".into());
                        }
                        if !a.wire.key.is_empty() {
                            let mut wire = vec![format!("\"key\":{}", quote(&a.wire.key))];
                            if !a.wire.args.is_empty() {
                                let args = a
                                    .wire
                                    .args
                                    .iter()
                                    .map(|arg| {
                                        format!(
                                            "{}:{}",
                                            quote(&arg.name),
                                            arg.number
                                                .map(|n| n.to_string())
                                                .unwrap_or_else(|| quote(&arg.text))
                                        )
                                    })
                                    .collect::<Vec<_>>();
                                wire.push(format!("\"args\":{{{}}}", args.join(",")));
                            }
                            f.push(format!("\"titleI18n\":{{{}}}", wire.join(",")));
                        }
                        rows.push(format!(
                            r#"{{"kind":"activity","activity":{{{}}}}}"#,
                            f.join(",")
                        ));
                    }
                }
                format!("[{}]", rows.join(","))
            }
        }
    };
}
lane!(reference, hand);
lane!(compiled, sol);
include!("../codexact/timing.rs");
