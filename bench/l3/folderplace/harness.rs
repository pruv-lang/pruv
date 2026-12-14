#![allow(
    dead_code,
    unused_imports,
    unused_assignments,
    non_camel_case_types,
    non_snake_case
)]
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
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Reader<'a>(std::str::SplitWhitespace<'a>);
impl Reader<'_> {
    fn token(&mut self) -> &str {
        self.0.next().unwrap()
    }
    fn number(&mut self) -> i64 {
        self.token().parse().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number() == 1
    }
    fn choice(&mut self) -> Option<bool> {
        match self.token() {
            "-" => None,
            "0" => Some(false),
            "1" => Some(true),
            _ => panic!("invalid optional boolean"),
        }
    }
    fn opt(&mut self) -> Option<String> {
        let token = self.token();
        if token == "-" {
            return None;
        }
        let s = token.strip_prefix('s').unwrap();
        Some(
            String::from_utf8(
                (0..s.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                    .collect(),
            )
            .unwrap(),
        )
    }
    fn text(&mut self) -> String {
        self.opt().unwrap()
    }
    fn stat(&mut self) -> Stat {
        Stat {
            canonical: self.text(),
            errno: self.text(),
            directory: self.flag(),
            link_errno: self.text(),
            linked: self.flag(),
            secret: self.flag(),
        }
    }
    fn fault(&mut self) -> Option<Fault> {
        if !self.flag() {
            return None;
        }
        Some(Fault {
            code: self.text(),
            key: self.text(),
            message: self.text(),
            args: (0..self.number())
                .map(|_| Arg {
                    name: self.text(),
                    value: if self.0.clone().next().unwrap().starts_with('n') {
                        WireValue::Number(self.token()[1..].parse().unwrap())
                    } else {
                        WireValue::Text(self.text())
                    },
                })
                .collect(),
        })
    }
    fn read(&mut self) -> (bool, FolderPlace, String, PlaceDeps) {
        let direct = self.flag();
        let p = FolderPlace {
            kind: if self.flag() {
                Kind::New
            } else {
                Kind::Existing
            },
            path: self.text(),
            trust: self.choice(),
            broad: self.choice(),
        };
        let name = self.text();
        let d = PlaceDeps {
            root: self.opt(),
            data: self.text(),
            home: self.text(),
            platform: self.number(),
            systems: (0..self.number()).map(|_| self.text()).collect(),
            workspace: self.stat(),
            target: self.stat(),
            inherited: self.stat(),
            owner: {
                let path = self.opt();
                let id = self.opt();
                path.map(|path| Owner { path, id })
            },
            project: self.opt().map(|id| Project { id }),
            created_path: self.text(),
            outside_error: self.fault(),
            lookup_error: self.fault(),
            create_error: self.fault(),
            verify_error: self.fault(),
        };
        assert!(self.0.next().is_none());
        (direct, p, name, d)
    }
}

fn hex(s: &str) -> String {
    let mut out = String::from("s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
fn opt(v: Option<String>) -> String {
    v.as_deref().map(hex).unwrap_or_else(|| "-".into())
}
fn render(r: Reply) -> String {
    let mut out = match r.outcome {
        Outcome::Placed(path, created, id) => {
            format!("ok {} {} {}", hex(&path), created as u8, opt(id))
        }
        Outcome::Failed(e) => {
            let mut s = format!(
                "err {} {} {} {}",
                hex(&e.code),
                hex(&e.key),
                hex(&e.message),
                e.args.len()
            );
            for a in e.args {
                let value = match a.value {
                    WireValue::Text(v) => hex(&v),
                    WireValue::Number(n) => format!("n{n}"),
                };
                write!(s, " {} {}", hex(&a.name), value).unwrap();
            }
            s
        }
    };
    write!(out, " {}", r.calls.len()).unwrap();
    for c in r.calls {
        let action = match c.action {
            Action::Create => "create",
            Action::Outside => "outside",
            Action::Lookup => "lookup",
            Action::Verify => "verify",
        };
        write!(out, " {} {} {}", action, hex(&c.arg), opt(c.project)).unwrap();
    }
    out
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (direct, p, name, d) = Reader(line.split_whitespace()).read();
        if smoke {
            let start = Instant::now();
            for _ in 0..3000 {
                black_box(judge(
                    black_box(direct),
                    black_box(&p),
                    black_box(&name),
                    black_box(&d),
                ));
            }
            println!("{}", start.elapsed().as_nanos());
        } else {
            println!("{}", render(judge(direct, &p, &name, &d)));
        }
    }
}
