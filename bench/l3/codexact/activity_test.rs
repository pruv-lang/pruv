#[path = "activity.rs"]
mod hand;
#[path = "work/activity.rs"]
mod sol;
include!("codec.rs");
macro_rules! lane {
    ($name:ident,$m:ident) => {
        fn $name(line: &str) -> String {
            use $m::{activity_stream, Event, Method};
            let mut input = Input(line.split(' '));
            let events = input.rows(|r| {
                let method = match r.0.next().unwrap() {
                    "note" => Method::Note,
                    "reason" => Method::Reason,
                    "messageDelta" => Method::Message,
                    "reasoningSummary" => Method::Summary,
                    "tick" => Method::Tick,
                    "close" => Method::Close,
                    _ => panic!(),
                };
                Event {
                    method,
                    id: r.string(),
                    phase: r.string(),
                    text: r.string(),
                    summary: r.rows(|x| x.string()),
                    index: r.number(),
                    done: r.flag(),
                    now: r.number(),
                    start: r.number(),
                    end: r.number(),
                }
            });
            let mut rows = Vec::new();
            for r in activity_stream(&events) {
                if r.dropped {
                    rows.push(r#"{"kind":"activity-dropped"}"#.to_owned());
                    continue;
                }
                let mut fields = vec![
                    format!("\"id\":{}", quote(&r.id)),
                    format!("\"title\":{}", quote(&r.title)),
                    format!("\"startedAt\":{}", r.start),
                    format!("\"kind\":\"{}\"", if r.note { "note" } else { "reasoning" }),
                    format!(
                        "\"status\":\"{}\"",
                        if r.end == 0 { "running" } else { "completed" }
                    ),
                ];
                if r.end != 0 {
                    fields.push(format!("\"completedAt\":{}", r.end));
                }
                if r.note {
                    fields.push("\"progressOnly\":true".into());
                }
                if !r.detail.is_empty() {
                    fields.push(format!("\"detail\":{}", quote(&r.detail)));
                }
                if r.truncated {
                    fields.push("\"truncated\":true".into());
                }
                rows.push(format!(
                    "{{\"kind\":\"activity\",\"activity\":{{{}}}}}",
                    fields.join(",")
                ));
            }
            format!("[{}]", rows.join(","))
        }
    };
}
lane!(baseline, hand);
lane!(generated, sol);
fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}\t{}", baseline(&line), generated(&line));
    }
}
