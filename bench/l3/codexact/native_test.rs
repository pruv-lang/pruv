// Test-only codec for native_cases.mjs. Product functions never see the line encoding.
#[path = "native.rs"]
mod hand;
#[path = "work/native.rs"]
mod sol;
use std::fmt::Write;
use std::io::BufRead;

struct Input<'a>(std::str::Split<'a, char>);
impl Input<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number::<u8>() != 0
    }
    fn opt(&mut self) -> Option<String> {
        let hex = self.0.next().unwrap();
        if hex == "-" {
            return None;
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        Some(String::from_utf8(bytes).unwrap())
    }
    fn string(&mut self) -> String {
        self.opt().unwrap()
    }
    fn rows<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number::<usize>()).map(|_| read(self)).collect()
    }
}
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 32 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

macro_rules! harness {
    ($name:ident, $implementation:ident) => {
        mod $name {
            use super::$implementation::*;
            use super::{quote, Input, Write};
            fn spawn(r: &mut Input) -> Spawn {
                Spawn {
                    present: r.flag(),
                    parent_snake: r.opt(),
                    parent_camel: r.string(),
                    path_snake: r.opt(),
                    path_camel: r.opt(),
                }
            }
            pub fn decode(line: &str) -> Vec<Event> {
                let mut input = Input(line.split('\t'));
                let events = input.rows(|r| Event {
                    method: r.string(),
                    thread_id: r.string(),
                    id: r.string(),
                    ty: r.string(),
                    kind: r.string(),
                    tool: r.string(),
                    text: r.string(),
                    phase: r.string(),
                    status: r.string(),
                    done: r.flag(),
                    model: r.string(),
                    effort: r.string(),
                    path: r.string(),
                    to_model: r.string(),
                    parent: r.opt(),
                    camel: spawn(r),
                    snake: spawn(r),
                    start: r.number(),
                    end: r.number(),
                    data: r.rows(|r| Turn {
                        items: r.rows(|r| Message {
                            ty: r.string(),
                            phase: r.string(),
                            text: r.string(),
                        }),
                    }),
                    receivers: r.rows(|r| r.string()),
                    states: r.rows(|r| Receiver {
                        id: r.string(),
                        status: r.string(),
                        message: r.string(),
                    }),
                });
                assert!(input.0.next().is_none());
                events
            }
            pub fn process(events: &Vec<Event>) -> Vec<Notice> {
                native_stream(events, "root", 1700000000000)
            }
            pub fn run(line: &str) -> String {
                dump(process(&decode(line)))
            }
            pub fn measure(events: &Vec<Event>) {
                std::hint::black_box(process(events));
            }
            pub fn dump(rows: Vec<Notice>) -> String {
                let mut out = String::from("[");
                for row in rows {
                    let a = row.agent;
                    let id = quote(&a.id);
                    if out.len() > 1 {
                        out.push(',');
                    }
                    write!(
                        out,
                        r#"{{"kind":"native-agent","agent":{{"id":{},"state":"{}","startedAt":{}"#,
                        id,
                        format!("{:?}", a.state).to_ascii_lowercase(),
                        a.started
                    )
                    .unwrap();
                    if a.completed != 0 {
                        write!(out, r#","completedAt":{}"#, a.completed).unwrap();
                    }
                    if a.cut {
                        out.push_str(r#","resultTruncated":true"#);
                    }
                    for (key, value) in [
                        ("task", a.task),
                        ("requestedModel", a.requested_model),
                        ("requestedEffort", a.requested_effort),
                        ("callId", a.call_id),
                        ("path", a.path),
                        ("parentThreadId", a.parent),
                        ("configuredModel", a.configured_model),
                        ("configuredEffort", a.configured_effort),
                        ("model", a.model),
                        ("result", a.answer),
                        ("error", a.error),
                    ] {
                        if !value.is_empty() {
                            write!(out, r#","{}":{}"#, key, quote(&value)).unwrap();
                        }
                    }
                    out.push_str("}}");
                    for (emit, phase) in [(row.first, "start"), (row.ended, "end")] {
                        if emit {
                            write!(
                                out,
                                r#",{{"kind":"observe","id":{},"phase":"{}"}}"#,
                                id, phase
                            )
                            .unwrap();
                        }
                    }
                }
                out.push(']');
                out
            }
        }
    };
}
harness!(reference, hand);
harness!(compiled, sol);

include!("timing.rs");
