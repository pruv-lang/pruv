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
#[cfg(native)]
type Strings = pruv_owned::PruvOwned<pruv_owned::PruvText>;
#[cfg(not(native))]
type Strings = Vec<String>;

struct Reader<'a>(std::str::SplitAsciiWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn number(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn text(&mut self) -> String {
        let h = self.token().strip_prefix('s').unwrap();
        assert_eq!(h.len() % 2, 0);
        let bytes = (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Strings {
        let n = self.number();
        let mut out = Strings::with_capacity(n);
        for _ in 0..n {
            out.push(self.text().into());
        }
        out
    }
    fn changes(&mut self) -> Vec<FileChange> {
        (0..self.number())
            .map(|_| FileChange {
                path: self.text(),
                kind: match self.token() {
                    "added" => Kind::Added,
                    "deleted" => Kind::Deleted,
                    "renamed" => Kind::Renamed,
                    "modified" => Kind::Modified,
                    _ => panic!(),
                },
                added: self.number(),
                removed: self.number(),
            })
            .collect()
    }
}

fn print_rows(mut out: String, changes: &[FileChange]) {
    write!(out, " {}", changes.len()).unwrap();
    for c in changes {
        out.push_str(" s");
        for b in c.path.bytes() {
            write!(out, "{b:02x}").unwrap();
        }
        let kind = match c.kind {
            Kind::Modified => "modified",
            Kind::Deleted => "deleted",
            Kind::Added => "added",
            Kind::Renamed => "renamed",
        };
        write!(out, " {kind} {} {}", c.added, c.removed).unwrap();
    }
    println!("{out}");
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut r = Reader(line.split_ascii_whitespace());
        if r.token() == "-" && smoke {
            continue;
        }
        match r.token() {
            "S" => {
                let limit = r.token().parse().unwrap();
                let diff = r.text();
                if smoke {
                    let start = Instant::now();
                    for _ in 0..5 {
                        black_box(summarize_diff(black_box(&diff), limit));
                    }
                    println!("{}", start.elapsed().as_nanos());
                } else {
                    let result = summarize_diff(&diff, limit);
                    print_rows(format!("S {}", result.dropped), &result.changes);
                }
            }
            "P" => {
                let changes = r.changes();
                let patched = r.strings();
                let roots = r.strings();
                if smoke {
                    let mut ns = 0;
                    for _ in 0..10 {
                        let input = changes
                            .iter()
                            .map(|c| FileChange {
                                path: c.path.clone(),
                                kind: c.kind,
                                added: c.added,
                                removed: c.removed,
                            })
                            .collect();
                        let start = Instant::now();
                        black_box(with_patch_paths(black_box(input), &patched, &roots));
                        ns += start.elapsed().as_nanos();
                    }
                    println!("{ns}");
                } else {
                    print_rows("P".into(), &with_patch_paths(changes, &patched, &roots));
                }
            }
            _ => panic!(),
        }
        assert!(r.0.next().is_none());
    }
}
