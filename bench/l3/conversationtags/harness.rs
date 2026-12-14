#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

#[cfg(not(hand))]
use sol::{pruv_m_t_2_4_tags_4_Name as Name, pruv_m_t_2_4_tags_5_Reply as Reply};

#[cfg(hand)]
struct Node {
    parent: i64,
    key: String,
    kind: i64,
    text: String,
    bits: u64,
}

#[cfg(hand)]
fn tree(nodes: &[Node], i: usize) -> Json {
    let n = &nodes[i];
    match n.kind {
        0 => Json::Null,
        1 => Json::Bool(n.bits != 0),
        2 => Json::Num(f64::from_bits(n.bits)),
        3 => Json::Text(n.text.clone()),
        4 => {
            let mut items = Vec::new();
            for j in i + 1..nodes.len() {
                if nodes[j].parent == i as i64 {
                    items.push(tree(nodes, j));
                }
            }
            Json::Array(items)
        }
        5 => {
            let mut fields = Vec::new();
            for j in i + 1..nodes.len() {
                if nodes[j].parent == i as i64 {
                    fields.push(Field {
                        key: nodes[j].key.clone(),
                        value: Box::new(tree(nodes, j)),
                    });
                }
            }
            Json::Object(fields)
        }
        _ => unreachable!(),
    }
}

#[cfg(hand)]
fn judge(op: i64, nodes: &[Node], rounds: i64) -> Reply {
    let r = tree(nodes, 0);
    let mut out = Reply::Reject;
    for _ in 0..rounds {
        out = match op {
            0 => create_tag(&r),
            1 => update_tag(&r),
            2 => delete_tag(&r),
            3 => set_session_tag(&r),
            _ => unreachable!(),
        };
    }
    out
}

// JSON.stringify for the returned scalar strings.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn output(reply: Reply) -> String {
    match reply {
        Reply::Reject => "undefined".into(),
        Reply::TagChange => r#"{"key":"wireWork.request.tagChange"}"#.into(),
        Reply::TagName(max) => {
            format!(r#"{{"key":"wireWork.request.tagName","args":{{"max":{max}}}}}"#)
        }
        Reply::Create(name, color, session) => {
            let mut out = format!(
                r#"{{"kind":"create-tag","name":{},"color":{}"#,
                quoted(&name),
                quoted(&color)
            );
            if let Some(s) = session {
                write!(out, r#","sessionId":{}"#, quoted(&s)).unwrap();
            }
            out.push('}');
            out
        }
        Reply::Update(id, name, color) => {
            let mut out = format!(r#"{{"kind":"update-tag","tagId":{}"#, quoted(&id));
            match name {
                Name::Missing => (),
                Name::Null => out.push_str(r#","name":null"#),
                Name::Text(s) => write!(out, r#","name":{}"#, quoted(&s)).unwrap(),
            }
            if let Some(s) = color {
                write!(out, r#","color":{}"#, quoted(&s)).unwrap();
            }
            out.push('}');
            out
        }
        Reply::Delete(id) => format!(r#"{{"kind":"delete-tag","tagId":{}}}"#, quoted(&id)),
        Reply::SetSession(id, tag) => format!(
            r#"{{"kind":"set-session-tag","sessionId":{},"tagId":{}}}"#,
            quoted(&id),
            tag.as_deref().map(quoted).unwrap_or_else(|| "null".into())
        ),
    }
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap().parse().unwrap();
        let mut nodes = Vec::new();
        while let Some(parent) = words.next() {
            nodes.push(Node {
                parent: parent.parse().unwrap(),
                key: unhex(words.next().unwrap()),
                kind: words.next().unwrap().parse().unwrap(),
                text: unhex(words.next().unwrap()),
                bits: words.next().unwrap().parse().unwrap(),
            });
        }
        if smoke {
            black_box(judge(op, &nodes, 500));
            let start = Instant::now();
            black_box(judge(black_box(op), black_box(&nodes), black_box(20000)));
            println!("{}", start.elapsed().as_nanos());
        } else {
            println!("{}", output(judge(op, &nodes, 1)));
        }
    }
}
