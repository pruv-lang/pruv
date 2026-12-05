#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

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

trait KeyBytes {
    fn key_bytes(&self) -> &[u8];
}

impl KeyBytes for String {
    fn key_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(llvm_backend)]
impl KeyBytes for pruv::pruv_owned::PruvOwned<u8> {
    fn key_bytes(&self) -> &[u8] { self.as_slice() }
}

fn hex(value: &impl KeyBytes) -> String {
    let bytes = value.key_bytes();
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn list<T>(items: impl IntoIterator<Item = T>, format: impl Fn(T) -> String) -> String {
    let row = items.into_iter().map(format).collect::<Vec<_>>().join(",");
    if row.is_empty() { "-".into() } else { row }
}

fn model(values: &[i64], session: bool) -> String {
    let (header, mut payload) = values.split_at(6);
    let n = if session { 5 } else { 6 };
    let mut fields = Vec::new();
    for &count in &header[..n] {
        let (col, remaining) = payload.split_at(usize::try_from(count).unwrap());
        fields.push(list(col, |i| i.to_string()));
        payload = remaining;
    }
    assert!(payload.is_empty());
    if session { fields.push(header[5].to_string()); }
    fields.join(":")
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let mut a = Args($args);
        let output = match $op {
            "inside" => i64::from($lane::inside_folder(&a.text(), &a.text(), a.flag())).to_string(),
            "deepest" => $lane::deepest_project(&a.text(), &a.column(Args::text), a.flag()).to_string(),
            "home" => $lane::home_project(&a.text(), &a.text(), &a.text(), &a.text(),
                &a.column(Args::text), &a.column(Args::text), &a.column(Args::text),
                &a.column(Args::text), &a.column(Args::text), a.flag(), a.flag()).to_string(),
            "fold" => hex(&$lane::fold_key(&a.text())),
            "offset" => $lane::group_id_of_key(&a.text()).to_string(),
            "virtual" => i64::from($lane::is_virtual_fold_key(&a.text())).to_string(),
            "folds" => {
                let out = $lane::session_fold_groups(a.num(), &a.column(Args::num), a.flag(), a.num());
                list(out.as_slice(), |i| i.to_string())
            }
            "sessions" => {
                let out = $lane::session_list_model(&a.column(Args::flag), &a.column(Args::text),
                    &a.column(Args::text), &a.column(Args::text), a.flag());
                model(out.as_slice(), true)
            }
            "projects" => {
                let out = $lane::project_list_model(&a.column(Args::text), &a.column(Args::text),
                    &a.column(Args::text), &a.column(Args::flag), a.flag());
                model(out.as_slice(), false)
            }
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
    let project_ids: Vec<_> = (0..1000).map(|i| format!("p-{i}")).collect();
    let project_paths: Vec<_> = (0..1000).map(|i| format!("/code/p-{i}")).collect();
    let no_worktrees = Vec::new();
    let session_paths: Vec<_> = project_paths.iter().map(|p| format!("{p}/src")).collect();
    let folders: Vec<_> = (0..200).map(|i| format!("folder-{i}")).collect();
    let session_folders: Vec<_> = (0..10000).map(|i| folders[i % 200].clone()).collect();
    let pinned: Vec<_> = (0..10000).map(|i| i % 17 == 0).collect();
    let groups: Vec<_> = (0..32).map(|i| format!("group-{i}")).collect();
    let project_groups: Vec<_> = (0..500).map(|i| groups[i % 32].clone()).collect();
    let matches: Vec<_> = (0..500).map(|i| i % 3 != 0).collect();

    macro_rules! lane {
        ($module:ident) => {{
            let name = stringify!($module);
            time(name, "home_L", || {
                for path in &session_paths {
                    black_box($module::home_project("", black_box(path), "", "",
                        black_box(&project_ids), black_box(&project_paths), &no_worktrees, &no_worktrees, &no_worktrees, false, false));
                }
            });
            time(name, "sessions_L", || {
                black_box($module::session_list_model(black_box(&pinned), black_box(&session_folders),
                    black_box(&session_folders), black_box(&folders), true));
            });
            time(name, "projects_M", || {
                black_box($module::project_list_model(black_box(&project_groups), black_box(&groups),
                    black_box(&groups), black_box(&matches), true));
            });
        }};
    }
    for round in 0..rounds {
        if round % 2 == 0 { lane!(hand); lane!(pruv); }
        else { lane!(pruv); lane!(hand); }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap()),
        other => panic!("Unknown mode: {other}"),
    }
}
