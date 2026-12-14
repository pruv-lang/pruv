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
    fmt::Write,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};
struct Reader<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn n(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn b(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            _ => panic!(),
        }
    }
    fn s(&mut self) -> String {
        let hex = self.token().strip_prefix('s').unwrap();
        String::from_utf8(
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect(),
        )
        .unwrap()
    }
    fn doc(&mut self) -> Vec<Node> {
        (0..self.n())
            .map(|_| Node {
                key: self.s(),
                value: match self.token() {
                    "N" => Value::Null,
                    "B" => Value::Flag(self.b()),
                    "D" => Value::Number(f64::from_bits(
                        u64::from_str_radix(self.token(), 16).unwrap(),
                    )),
                    "T" => Value::Text(self.s()),
                    "A" => Value::Array(self.n(), self.n()),
                    "O" => Value::Object(self.n(), self.n()),
                    _ => panic!(),
                },
            })
            .collect()
    }
    fn answers(&mut self) -> Option<Vec<Answer>> {
        if !self.b() {
            return None;
        }
        Some(
            (0..self.n())
                .map(|_| Answer {
                    key: self.s(),
                    value: self.s(),
                })
                .collect(),
        )
    }
    fn questions(&mut self) -> Vec<Question> {
        (0..self.n())
            .map(|_| Question {
                question: self.s(),
                header: self.s(),
                multi_select: self.b(),
                options: (0..self.n())
                    .map(|_| QuestionOption {
                        label: self.s(),
                        description: self.s(),
                    })
                    .collect(),
            })
            .collect()
    }
}
fn string(s: &str) -> String {
    let mut out = String::from("s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
fn number(n: f64) -> String {
    format!("{:016x}", n.to_bits())
}
fn fields(v: Option<Vec<Field>>) -> String {
    let Some(rows) = v else { return "-".into() };
    let mut out = vec![rows.len().to_string()];
    for f in rows {
        out.extend([
            string(&f.name),
            string(&f.label),
            f.description.as_deref().map_or("-".into(), string),
            (f.required as u8).to_string(),
            string(&f.kind),
            f.options.len().to_string(),
        ]);
        for o in f.options {
            out.extend([string(&o.value), string(&o.label)]);
        }
        out.push(f.format.as_deref().map_or("-".into(), string));
        for n in [
            f.min_length,
            f.max_length,
            f.minimum,
            f.maximum,
            f.min_items,
            f.max_items,
        ] {
            out.push(n.map_or("-".into(), number));
        }
        match f.initial {
            DefaultValue::Missing => out.push("-".into()),
            DefaultValue::Flag(b) => out.extend(["B".into(), (b as u8).to_string()]),
            DefaultValue::Number(n) => out.extend(["D".into(), number(n)]),
            DefaultValue::Text(s) => out.extend(["T".into(), string(&s)]),
            DefaultValue::Many(xs) => {
                out.extend(["A".into(), xs.len().to_string()]);
                for x in xs {
                    out.push(string(&x))
                }
            }
        }
    }
    out.join(" ")
}
enum Case {
    Plain(Vec<Node>),
    Questions(Vec<Node>),
    Answers(Vec<Node>, Vec<Question>),
    Same(Option<Vec<Answer>>, Option<Vec<Answer>>),
    Schema(Vec<Node>),
    Elicitation(Vec<Node>),
}
fn read(line: &str) -> Case {
    let mut r = Reader(line.split_whitespace());
    let case = match r.token() {
        "P" => Case::Plain(r.doc()),
        "Q" => Case::Questions(r.doc()),
        "A" => Case::Answers(r.doc(), r.questions()),
        "M" => Case::Same(r.answers(), r.answers()),
        "S" => Case::Schema(r.doc()),
        "E" => Case::Elicitation(r.doc()),
        _ => panic!(),
    };
    assert!(r.0.next().is_none());
    case
}
fn time<T>(mut f: impl FnMut() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..2000 {
        black_box(f());
    }
    start.elapsed().as_nanos()
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let case = read(&line);
        if smoke {
            let ns = match &case {
                Case::Questions(d) => time(|| valid_questions(black_box(d))),
                Case::Answers(d, q) => time(|| valid_answers(black_box(q), black_box(d))),
                Case::Same(a, b) => time(|| same_answers(black_box(a), black_box(b))),
                Case::Schema(d) => time(|| parse_schema(black_box(d))),
                Case::Elicitation(d) => time(|| valid_elicitation(black_box(d))),
                Case::Plain(d) => time(|| plain(black_box(d), 0)),
            };
            println!("{ns}");
        } else {
            match &case {
                Case::Plain(d) => println!("P {}", plain(d, 0) as u8),
                Case::Questions(d) => println!("Q {}", valid_questions(d) as u8),
                Case::Answers(d, q) => println!("A {}", valid_answers(q, d) as u8),
                Case::Same(a, b) => println!("M {}", same_answers(a, b) as u8),
                Case::Schema(d) => println!("S {}", fields(parse_schema(d))),
                Case::Elicitation(d) => println!("E {}", valid_elicitation(d) as u8),
            }
        }
    }
}
