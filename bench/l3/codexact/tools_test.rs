// Decode synthetic inputs and serialize the completed activity rows only.
#[path = "tools.rs"]
mod hand;
#[path = "work/tools.rs"]
mod sol;
include!("codec.rs");

mod generated {
    pub use super::sol::*;
    pub use super::sol::{
        pruv_m_t_2_4_root_11_ContentPart as ContentPart,
        pruv_m_t_2_4_root_13_ActivityState as ActivityState, pruv_p_t_2_7_display_5_Field as Field,
        pruv_p_t_2_7_display_5_Input as Input, pruv_p_t_2_7_display_5_Label as Label,
        pruv_p_t_2_7_display_5_Value as Value, pruv_p_t_2_7_display_6_Member as Member,
        pruv_p_t_2_7_display_6_Object as Object, pruv_p_t_2_7_display_8_Argument as Argument,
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
                        1 => Method::Complete,
                        2 => Method::Close,
                        _ => panic!(),
                    },
                    endpoint: if r.flag() {
                        Endpoint::Dynamic
                    } else {
                        Endpoint::Mcp
                    },
                    id: r.string(),
                    started: r.flag().then(|| r.number()),
                    completed: r.flag().then(|| r.number()),
                    duration: r.flag().then(|| r.number()),
                    status: r.string(),
                    server: r.string(),
                    namespace: r.flag().then(|| r.string()),
                    tool: r.string(),
                    success: r.flag().then(|| r.flag()),
                    input: args(r),
                    result_parts: r.rows(part),
                    items: r.rows(part),
                    error: r.flag().then(|| r.string()),
                    failure: r.flag().then(|| Failure {
                        ko: r.string(),
                        en: r.string(),
                    }),
                });
                assert!(r.0.next().is_none());
                let mut rows = Vec::new();
                for a in tools_stream(&events, &labels, 1700000000000) {
                    let status = match a.status.unwrap() {
                        ActivityState::Running => "running",
                        ActivityState::Failed => "failed",
                        ActivityState::Completed => "completed",
                        ActivityState::Declined => "declined",
                        _ => panic!(),
                    };
                    let mut fields = vec![
                        format!("\"id\":{}", quote(&a.id)),
                        format!("\"title\":{}", quote(&a.title)),
                        format!("\"startedAt\":{}", a.started),
                        format!("\"status\":{}", quote(status)),
                        "\"kind\":\"tool\"".into(),
                    ];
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
                    if let Some(d) = a.detail_wire {
                        fields.push(format!(
                            r#""detailI18n":{{"key":{},"args":{{"ko":{},"en":{}}}}}"#,
                            quote(&d.key),
                            quote(&d.ko),
                            quote(&d.en)
                        ));
                    }
                    if let Some(t) = a.title_wire {
                        fields.push(format!(
                            r#""titleI18n":{{"key":{},"args":{{"suffixKo":{},"suffixEn":{}}}}}"#,
                            quote(&t.key),
                            quote(&t.suffix_ko),
                            quote(&t.suffix_en)
                        ));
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
