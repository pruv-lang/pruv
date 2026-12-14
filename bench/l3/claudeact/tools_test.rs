// Decode synthetic inputs and serialize the completed activity rows only.
#[path = "tools.rs"]
mod hand;
#[path = "work/tools.rs"]
mod sol;
include!("../codexact/codec.rs");

mod generated {
    pub use super::sol::*;
    pub use super::sol::{
        pruv_m_t_2_4_root_4_Todo as Todo, pruv_p_t_2_7_display_5_Field as Field,
        pruv_p_t_2_7_display_5_Input as Input, pruv_p_t_2_7_display_5_Label as Label,
        pruv_p_t_2_7_display_5_Value as Value, pruv_p_t_2_7_display_6_Member as Member,
        pruv_p_t_2_7_display_6_Object as Object, pruv_p_t_2_7_display_8_Argument as Argument,
        pruv_p_t_2_8_codexact_11_ContentPart as ContentPart,
    };
}

macro_rules! runner {
    ($name:ident, $implementation:ident) => {
        mod $name {
            use super::$implementation::*;
            use super::{quote, Input as Reader};
            fn scalar(r: &mut Reader) -> Value {
                match r.number::<u8>() {
                    0 => Value::Null,
                    1 => Value::Text(r.string()),
                    2 => Value::Integer(r.number()),
                    3 => Value::Flag(r.flag()),
                    4 => Value::Strings(r.rows(|r| r.string())),
                    _ => panic!(),
                }
            }
            fn record(r: &mut Reader) -> Object {
                Object {
                    fields: r.rows(|r| Field {
                        key: r.string(),
                        value: scalar(r),
                    }),
                }
            }
            fn args(r: &mut Reader) -> Input {
                match r.number::<u8>() {
                    0 => Input::Absent,
                    1 => Input::Raw(scalar(r)),
                    2 => Input::Args(r.rows(|r| Member {
                        key: r.string(),
                        value: match r.number::<u8>() {
                            0 => Argument::Scalar(scalar(r)),
                            1 => Argument::Record(record(r)),
                            2 => Argument::List(r.rows(record)),
                            _ => panic!(),
                        },
                    })),
                    _ => panic!(),
                }
            }
            fn part(r: &mut Reader) -> ContentPart {
                ContentPart {
                    text: r.flag().then(|| r.string()),
                    kind: r.flag().then(|| r.string()),
                }
            }
            pub fn run(line: &str) -> String {
                let mut r = Reader(line.split(' '));
                let labels = r.rows(|r| Label {
                    key: r.string(),
                    ko: r.string(),
                    en: r.string(),
                });
                let events = r.rows(|r| ToolCall {
                    method: match r.number::<u8>() {
                        0 => Method::Start,
                        1 => Method::Use,
                        2 => Method::Result,
                        3 => Method::Close,
                        _ => panic!(),
                    },
                    id: r.string(),
                    name: r.string(),
                    note: r.string(),
                    now: r.number(),
                    fields: Fields {
                        prompt: r.string(),
                        description: r.flag().then(|| r.string()),
                        subject: r.flag().then(|| r.string()),
                        task_id: r.string(),
                        status: r.string(),
                        mode: r.string(),
                        command: r.string(),
                        task: r.string(),
                        reason: r.string(),
                        next: r.string(),
                        questions: r.rows(|r| Question {
                            question: r.string(),
                        }),
                        todos: r.rows(|r| Todo {
                            status: r.string(),
                            content: r.string(),
                        }),
                    },
                    input: args(r),
                    body: r.flag().then(|| r.string()),
                    parts: r.rows(part),
                    error: r.flag(),
                    declined: r.flag(),
                });
                assert!(r.0.next().is_none());
                let mut rows = Vec::new();
                for a in tools_stream(&events, &labels) {
                    let kind = match a.kind {
                        Kind::Tool => "tool",
                        Kind::Plan => "plan",
                        Kind::Agent => "agent",
                    };
                    let status = match a.status {
                        Status::Running => "running",
                        Status::Failed => "failed",
                        Status::Completed => "completed",
                        Status::Declined => "declined",
                    };
                    let mut fields = vec![
                        format!("\"id\":{}", quote(&a.id)),
                        format!("\"title\":{}", quote(&a.title)),
                        format!("\"startedAt\":{}", a.started),
                        format!("\"status\":{}", quote(status)),
                        format!("\"kind\":{}", quote(kind)),
                        format!("\"asksUser\":{}", a.asks),
                    ];
                    if !a.note.is_empty() {
                        fields.push(format!("\"noteId\":{}", quote(&a.note)));
                    }
                    if let Some(t) = a.completed {
                        fields.push(format!("\"completedAt\":{t}"));
                    }
                    if let Some(t) = a.duration {
                        fields.push(format!("\"durationMs\":{t}"));
                    }
                    if !a.detail.is_empty() {
                        fields.push(format!("\"detail\":{}", quote(&a.detail)));
                    }
                    if a.truncated {
                        fields.push("\"truncated\":true".into());
                    }
                    if let Some(d) = a.translated {
                        fields.push(format!(
                            r#""detailI18n":{{"key":{},"args":{{"ko":{},"en":{}}}}}"#,
                            quote(&d.key),
                            quote(&d.ko),
                            quote(&d.en)
                        ));
                    }
                    if let Some(w) = a.wire {
                        let wire = match w {
                            TitleWire::Plain(k) => format!(r#"{{"key":{}}}"#, quote(&k)),
                            TitleWire::Text(k, s) => format!(
                                r#"{{"key":{},"args":{{"text":{}}}}}"#,
                                quote(&k),
                                quote(&s)
                            ),
                            TitleWire::Counts(k, done, total) => format!(
                                r#"{{"key":{},"args":{{"done":{done},"total":{total}}}}}"#,
                                quote(&k)
                            ),
                            TitleWire::Preparing(k, ko, en) => format!(
                                r#"{{"key":{},"args":{{"kind":{},"kindEn":{}}}}}"#,
                                quote(&k),
                                quote(&ko),
                                quote(&en)
                            ),
                            TitleWire::Action(t) => format!(
                                r#"{{"key":{},"args":{{"suffixKo":{},"suffixEn":{}}}}}"#,
                                quote(&t.key),
                                quote(&t.suffix_ko),
                                quote(&t.suffix_en)
                            ),
                        };
                        fields.push(format!("\"titleI18n\":{wire}"));
                    }
                    rows.push(format!(
                        r#"{{"kind":"activity","activity":{{{}}}}}"#,
                        fields.join(",")
                    ));
                }
                format!("[{}]", rows.join(","))
            }
        }
    };
}
runner!(baseline, hand);
runner!(compiled, generated);
fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}\t{}", baseline::run(&line), compiled::run(&line));
    }
}
