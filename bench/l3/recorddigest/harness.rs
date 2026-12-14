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
fn hex(s: &str) -> String {
    let mut out = String::from("s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
fn list(xs: &[String]) -> String {
    let mut out = xs.len().to_string();
    for x in xs {
        write!(out, " {}", hex(x)).unwrap();
    }
    out
}
fn units(value: &JsText) -> String {
    let mut out = String::from("u");
    let mut units = value.units.iter().peekable();
    for (offset, c) in value.text.char_indices() {
        if units.peek().is_some_and(|unit| unit.offset == offset) {
            assert_eq!(c, '�');
            let code = units.next().unwrap().code;
            assert!((0xd800..=0xdfff).contains(&code));
            write!(out, "{code:04x}").unwrap();
        } else {
            for n in c.encode_utf16(&mut [0; 2]) {
                write!(out, "{n:04x}").unwrap();
            }
        }
    }
    assert!(units.next().is_none());
    out
}
fn number(x: f64) -> String {
    if x.is_nan() {
        "nan".into()
    } else {
        format!("{:016x}", x.to_bits())
    }
}
struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn next(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn count(&mut self) -> usize {
        self.next().parse().unwrap()
    }
    fn string(&mut self) -> String {
        unhex(self.next())
    }
    fn strings(&mut self) -> Vec<String> {
        (0..self.count()).map(|_| self.string()).collect()
    }
    fn records(&mut self) -> Vec<Record> {
        (0..self.count())
            .map(|_| Record {
                owner: self.string(),
                id: self.string(),
                record: self.string(),
            })
            .collect()
    }
    fn cell(&mut self) -> Cell {
        let token = self.next();
        let v = &token[1..];
        match token.as_bytes()[0] {
            b'n' => Cell::Null,
            b'd' => Cell::Num(f64::from_bits(u64::from_str_radix(v, 16).unwrap())),
            b's' => Cell::Text(unhex(token)),
            b'b' => Cell::Blob(
                (0..v.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&v[i..i + 2], 16).unwrap())
                    .collect(),
            ),
            _ => panic!("unknown cell"),
        }
    }
}
#[cfg(not(hand))]
struct Table {
    name: String,
    keys: Vec<String>,
    columns: Vec<String>,
    rows: Vec<Row>,
}
#[cfg(not(hand))]
fn test_table(t: Table) -> TableDigest {
    let cells = t
        .rows
        .into_iter()
        .flat_map(|r| r.cells)
        .map(|v| {
            let mut c = FixtureCell {
                kind: 0,
                s: String::new(),
                x: 0.0,
                bytes: Vec::new(),
            };
            match v {
                Cell::Null => {}
                Cell::Text(s) => {
                    c.kind = 1;
                    c.s = s
                }
                Cell::Num(x) => {
                    c.kind = 2;
                    c.x = x
                }
                Cell::Blob(b) => {
                    c.kind = 3;
                    c.bytes = b
                }
            }
            c
        })
        .collect::<Vec<_>>();
    fixture(&t.name, &t.columns, &cells)
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut r = Input(line.split_whitespace());
        let version: i64 = r.next().parse().unwrap();
        let defs = (0..r.count())
            .map(|_| Definition {
                kind: r.string(),
                name: r.string(),
                sql: match r.next() {
                    "n" => None,
                    t => Some(unhex(t)),
                },
            })
            .collect::<Vec<_>>();
        let tables = (0..r.count())
            .map(|_| {
                let name = r.string();
                let keys = r.strings();
                let columns = r.strings();
                let rows = (0..r.count())
                    .map(|_| Row {
                        cells: (0..columns.len()).map(|_| r.cell()).collect(),
                    })
                    .collect();
                Table {
                    name,
                    keys,
                    columns,
                    rows,
                }
            })
            .collect::<Vec<_>>();
        let sessions = r.records();
        let turns = r.records();
        let projects = r.records();
        assert!(r.0.next().is_none());
        if smoke {
            macro_rules! measure {
                ($expr:expr) => {{
                    let start = Instant::now();
                    for _ in 0..50 {
                        black_box($expr);
                    }
                    println!("{}", start.elapsed().as_nanos());
                }};
            }
            measure!(digest_schema(black_box(&defs)));
            measure!(find_copies(
                black_box(&defs),
                black_box(&sessions),
                black_box(&turns),
                black_box(&projects)
            ));
            continue;
        }
        let names = record_table_names(&defs);
        let queries = tables
            .iter()
            .map(|t| hex(&query(&t.name, &t.keys)))
            .collect::<Vec<_>>();
        #[cfg(hand)]
        let (version, schema, digests) = {
            let d = digest_records(version, &defs, &tables);
            (d.user_version, d.schema, d.tables)
        };
        #[cfg(not(hand))]
        let (schema, digests) = (
            digest_schema(&defs),
            tables.into_iter().map(test_table).collect::<Vec<_>>(),
        );
        let mut out = format!("{} {} {}", version, schema.as_str(), list(&names));
        assert_eq!(names.len(), digests.len());
        for (i, t) in digests.iter().enumerate() {
            assert_eq!(names[i], t.name);
            write!(out, " {} {} {}", queries[i], t.rows, t.sha256).unwrap();
        }
        let result = find_copies(&defs, &sessions, &turns, &projects);
        write!(out, " {}", result.copies.len()).unwrap();
        for c in result.copies {
            write!(
                out,
                " {} {} {} {} {}",
                hex(&c.session_id),
                units(&c.id),
                units(&c.name),
                number(c.size),
                units(&c.sha256)
            )
            .unwrap();
        }
        write!(out, " {}", result.project_copies.len()).unwrap();
        for c in result.project_copies {
            write!(
                out,
                " {} {} {} {} {}",
                hex(&c.project_id),
                hex(&c.id),
                units(&c.name),
                c.size.map(number).unwrap_or("-".into()),
                c.sha256.as_ref().map(units).unwrap_or("-".into())
            )
            .unwrap();
        }
        println!("{out}");
    }
}

#[cfg(native)]
enum Cell {
    Null,
    Text(String),
    Num(f64),
    Blob(Vec<u8>),
}
#[cfg(native)]
struct Row {
    cells: Vec<Cell>,
}
