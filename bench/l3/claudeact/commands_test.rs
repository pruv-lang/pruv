#[path = "commands.rs"]
mod hand;
#[path = "work/commands.rs"]
mod sol;
include!("../codexact/codec.rs");

mod generated {
    pub use super::sol::{
        commands, pruv_p_t_2_8_codexact_11_ContentPart as ContentPart, Action, Event, Method,
        Status,
    };
}
macro_rules! runner {
    ($name:ident,$m:ident) => {
        mod $name {
            use super::$m::*;
            use super::{quote, Input, Write};
            pub fn decode(line: &str) -> Vec<Event> {
                let mut input = Input(line.split(' '));
                let events = input.rows(|r| {
                    let method = match r.0.next().unwrap() {
                        "toolStart" => Method::Start,
                        "toolUse" => Method::Use,
                        "toolResult" => Method::Result,
                        "close" => Method::Close,
                        _ => unreachable!(),
                    };
                    Event {
                        method,
                        id: r.string(),
                        now: r.number(),
                        note: r.string(),
                        name: r.string(),
                        command: r.opt(),
                        file: r.opt(),
                        notebook: r.opt(),
                        pattern: r.string(),
                        path: r.string(),
                        content: r.opt(),
                        parts: r.rows(|p| ContentPart {
                            text: p.opt(),
                            kind: p.opt(),
                        }),
                        stdout: r.opt(),
                        stderr: r.opt(),
                        failed: r.flag(),
                        declined: r.flag(),
                    }
                });
                assert!(input.0.next().is_none());
                events
            }
            pub fn measure(events: &Vec<Event>) {
                std::hint::black_box(commands(events, &Vec::new()));
            }
            pub fn run(line: &str) -> String {
                let events = decode(line);
                let mut rows = Vec::new();
                for row in commands(&events, &Vec::new()) {
                    if row.dropped {
                        rows.push(r#"{"kind":"activity-dropped"}"#.to_owned());
                        continue;
                    }
                    let status = match row.status {
                        Status::Running => "running",
                        Status::Completed => "completed",
                        Status::Failed => "failed",
                        Status::Declined => "declined",
                    };
                    let mut text =
                        String::from(r#"{"kind":"activity","activity":{"kind":"command""#);
                    write!(
                        text,
                        r#","id":{},"status":"{}","title":{},"startedAt":{},"asksUser":{}"#,
                        quote(&row.id),
                        status,
                        quote(&row.title),
                        row.start,
                        row.asks
                    )
                    .unwrap();
                    if let Some(n) = row.end {
                        write!(text, r#","completedAt":{}"#, n).unwrap();
                    }
                    if let Some(n) = row.duration {
                        write!(text, r#","durationMs":{}"#, n).unwrap();
                    }
                    if let Some(n) = row.cut {
                        write!(text, r#","titleCut":{}"#, n).unwrap();
                    }
                    if let Some(action) = row.action {
                        let tag = match action {
                            Action::Read => "read",
                            Action::Search => "search",
                            Action::List => "list",
                        };
                        write!(text, r#","action":"{}""#, tag).unwrap();
                    }
                    if !row.wire.is_empty() {
                        write!(
                            text,
                            r#","titleI18n":{{"key":{},"args":{{"kind":{},"kindEn":{}}}}}"#,
                            quote(&row.wire),
                            quote(&row.label),
                            quote(&row.english)
                        )
                        .unwrap();
                    }
                    if let Some(v) = &row.delegation {
                        write!(text, r#","shellDelegation":{}"#, quote(v)).unwrap();
                    }
                    if !row.image.is_empty() {
                        write!(text, r#","imagePath":{}"#, quote(&row.image)).unwrap();
                    }
                    if !row.read_path.is_empty() {
                        write!(text, r#","readPaths":[{}]"#, quote(&row.read_path)).unwrap();
                    }
                    if !row.note.is_empty() {
                        write!(text, r#","noteId":{}"#, quote(&row.note)).unwrap();
                    }
                    if !row.detail.is_empty() {
                        write!(text, r#","detail":{}"#, quote(&row.detail)).unwrap();
                    }
                    if row.truncated {
                        text.push_str(r#","truncated":true"#);
                    }
                    text.push_str("}}");
                    rows.push(text);
                }
                format!("[{}]", rows.join(","))
            }
        }
    };
}
runner!(reference, hand);
runner!(compiled, generated);
include!("../codexact/timing.rs");
