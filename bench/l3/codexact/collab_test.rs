#[path = "collab.rs"]
mod hand;
#[path = "work/collab.rs"]
mod sol;
include!("codec.rs");

mod generated {
    pub use super::sol::{
        collab, pruv_m_t_2_4_root_13_ActivityState as ActivityState, Event, Method, Wire,
    };
}
macro_rules! runner {
    ($name:ident,$m:ident) => {
        mod $name {
            use super::$m::*;
            use super::{quote, Input, Write};
            fn wire(w: &Wire) -> String {
                let args = w
                    .args
                    .iter()
                    .map(|a| format!("{}:{}", quote(&a.key), quote(&a.value)))
                    .collect::<Vec<_>>();
                format!(
                    r#"{{"key":{},"args":{{{}}}}}"#,
                    quote(&w.key),
                    args.join(",")
                )
            }
            fn time(r: &mut Input) -> Option<i64> {
                match r.0.next().unwrap() {
                    "-" => None,
                    x => Some(x.parse().unwrap()),
                }
            }
            pub fn decode(line: &str) -> Vec<Event> {
                let mut input = Input(line.split(' '));
                let events = input.rows(|r| {
                    let method = match r.0.next().unwrap() {
                        "collabAgentToolCall" => Method::Call,
                        "subAgentActivity" => Method::Sub,
                        "child" => Method::Child,
                        "close" => Method::Close,
                        _ => unreachable!(),
                    };
                    Event {
                        method,
                        id: r.string(),
                        done: r.flag(),
                        status: r.string(),
                        now: r.number(),
                        start: time(r),
                        end: time(r),
                        tool: r.string(),
                        prompt: r.string(),
                        model: r.string(),
                        effort: r.string(),
                        receivers: r.rows(|v| v.string()),
                        thread: r.string(),
                        path: r.string(),
                        kind: r.string(),
                    }
                });
                assert!(input.0.next().is_none());
                events
            }
            pub fn measure(events: &Vec<Event>) {
                std::hint::black_box(collab(events));
            }
            pub fn run(line: &str) -> String {
                let events = decode(line);
                let mut rows = Vec::new();
                for row in collab(&events) {
                    if row.dropped {
                        rows.push(r#"{"kind":"activity-dropped"}"#.to_owned());
                        continue;
                    }
                    let status = match row.status.unwrap() {
                        ActivityState::Running => "running",
                        ActivityState::Completed => "completed",
                        ActivityState::Failed => "failed",
                        ActivityState::Declined => "declined",
                        _ => unreachable!(),
                    };
                    let mut text = String::from(r#"{"kind":"activity","activity":{"kind":"agent""#);
                    write!(
                        text,
                        r#","id":{},"status":"{}","title":{},"startedAt":{},"titleI18n":{}"#,
                        quote(&row.id),
                        status,
                        quote(&row.title),
                        row.start,
                        wire(&row.title_wire)
                    )
                    .unwrap();
                    if let Some(n) = row.end {
                        write!(text, r#","completedAt":{}"#, n).unwrap();
                    }
                    if !row.detail.is_empty() {
                        write!(text, r#","detail":{}"#, quote(&row.detail)).unwrap();
                    }
                    if !row.detail_wire.key.is_empty() {
                        write!(text, r#","detailI18n":{}"#, wire(&row.detail_wire)).unwrap();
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
include!("timing.rs");
