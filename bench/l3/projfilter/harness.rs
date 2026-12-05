#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::collections::HashMap;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitAsciiWhitespace;
use std::time::Instant;

struct Args<'a>(SplitAsciiWhitespace<'a>);

impl Args<'_> {
    fn num(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.num() != 0
    }

    fn text(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }

    fn column<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}

fn hex(value: &str) -> String {
    if value.is_empty() { return "-".into(); }
    value.bytes().map(|b| format!("{b:02x}")).collect()
}

fn list<T>(items: impl IntoIterator<Item = T>, format: impl Fn(T) -> String) -> String {
    let row = items.into_iter().map(format).collect::<Vec<_>>().join(",");
    if row.is_empty() { "-".into() } else { row }
}

struct Columns {
    session_ids: Vec<String>,
    home_ids: Vec<String>,
    temporary: Vec<bool>,
    busy: Vec<bool>,
    unread: Vec<bool>,
    failed: Vec<bool>,
    updated: Vec<i64>,
    updated_ok: Vec<bool>,
    att_sessions: Vec<String>,
    att_is_result: Vec<bool>,
    project_ids: Vec<String>,
    created: Vec<i64>,
    created_ok: Vec<bool>,
}

impl Columns {
    fn read(a: &mut Args<'_>) -> Self {
        Self {
            session_ids: a.column(Args::text),
            home_ids: a.column(Args::text),
            temporary: a.column(Args::flag),
            busy: a.column(Args::flag),
            unread: a.column(Args::flag),
            failed: a.column(Args::flag),
            updated: a.column(Args::num),
            updated_ok: a.column(Args::flag),
            att_sessions: a.column(Args::text),
            att_is_result: a.column(Args::flag),
            project_ids: a.column(Args::text),
            created: a.column(Args::num),
            created_ok: a.column(Args::flag),
        }
    }

    fn malformed(&self) -> bool {
        let n = self.session_ids.len();
        let p = self.project_ids.len();
        [self.home_ids.len(), self.temporary.len(), self.busy.len(), self.unread.len(),
         self.failed.len(), self.updated.len(), self.updated_ok.len()].iter().any(|&len| len != n)
            || self.att_sessions.len() != self.att_is_result.len()
            || p != self.created.len() || p != self.created_ok.len()
    }
}

macro_rules! stats {
    ($lane:ident, $c:expr) => {{
        let c = $c;
        $lane::stats(&c.session_ids, &c.home_ids, &c.temporary, &c.busy, &c.unread,
            &c.failed, &c.updated, &c.updated_ok, &c.att_sessions, &c.att_is_result,
            &c.project_ids, &c.created, &c.created_ok)
    }};
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let mut a = Args($args);
        let output = match $op {
            "stats" => {
                let c = Columns::read(&mut a);
                let out = stats!($lane, &c);
                let rows = out.as_slice();
                assert_eq!(rows.len() % 7, 0);
                if c.malformed() {
                    assert!(rows.is_empty());
                    "!".to_owned()
                } else {
                    list(rows.chunks(7), |row| {
                        let at = row[0] as usize;
                        let key = if at < c.home_ids.len() {
                            &c.home_ids[at]
                        } else {
                            &c.project_ids[at - c.home_ids.len()]
                        };
                        format!("{}:{}:{}:{}:{}:{}:{}",
                            hex(key), row[1], row[2], row[3], row[4], row[5], row[6])
                    })
                }
            }
            "group_code" => $lane::group_code(a.flag(), a.flag()).to_string(),
            "rule_empty" => i64::from($lane::rule_empty(a.num(), a.num(), a.num())).to_string(),
            "kept_groups" => {
                let groups = a.column(Args::text);
                let ids: HashMap<_, _> = a.column(Args::text).into_iter().map(|id| (id, true)).collect();
                list($lane::kept_groups(&groups, &ids).as_slice().iter(), |i| i.to_string())
            }
            "since" => $lane::since(a.num(), a.num(), a.num()).to_string(),
            "group_listed" => i64::from($lane::group_listed(
                &a.column(Args::text), &a.text(), a.flag(), a.flag(),
            )).to_string(),
            "matches" => i64::from($lane::matches(
                &a.column(Args::num), a.flag(), a.num(), a.num(), a.num(), a.num(),
                a.num(), a.num(), a.num(), a.num(), a.num(), a.flag(),
            )).to_string(),
            op => panic!("Unknown operation: {op}"),
        };
        assert!(a.0.next().is_none(), "unexpected fixture arguments");
        output
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        println!("{}|{}", dispatch!(hand, op, words.clone()), dispatch!(pruv, op, words));
    }
}

fn time(lane: &str, cell: &str, call: impl FnOnce()) {
    let start = Instant::now();
    call();
    println!("perf {lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize) {
    let n = 100_000;
    let p = 1_000;
    let c = Columns {
        session_ids: (0..n).map(|i| format!("session-{i}")).collect(),
        home_ids: (0..n).map(|i| format!("project-{}", i % p)).collect(),
        temporary: vec![false; n],
        busy: vec![true; n],
        unread: vec![true; n],
        failed: vec![false; n],
        updated: (0..n as i64).collect(),
        updated_ok: vec![true; n],
        att_sessions: (0..n).step_by(10).map(|i| format!("session-{i}")).collect(),
        att_is_result: vec![false; n / 10],
        project_ids: (0..p).map(|i| format!("project-{i}")).collect(),
        created: vec![1; p],
        created_ok: vec![true; p],
    };
    let groups = (0..2048).map(|i| format!("group-{i}")).collect::<Vec<_>>();
    let ids = groups.iter().step_by(2).cloned().map(|id| (id, true)).collect::<HashMap<_, _>>();
    let states = [0, 1, 2, 3];

    macro_rules! lane {
        ($module:ident) => {{
            let name = stringify!($module);
            time(name, "stats", || {
                let rows = black_box(stats!($module, black_box(&c)));
                assert_eq!(rows.as_slice().len(), p * 7);
            });
            time(name, "kept_groups", || {
                let kept = black_box($module::kept_groups(black_box(&groups), black_box(&ids)));
                assert_eq!(kept.as_slice().len(), 1024);
            });
            time(name, "matches", || {
                for i in 0..1_000_000 {
                    black_box($module::matches(black_box(&states), black_box(true), 0, 0, 0, 1,
                        1, black_box(i), 1_000_000, 500_000, 1, true));
                }
            });
        }};
    }
    for round in 0..rounds {
        if round % 2 == 0 {
            lane!(hand);
            lane!(pruv);
        } else {
            lane!(pruv);
            lane!(hand);
        }
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap()),
        other => panic!("Unknown mode: {other}"),
    }
}
