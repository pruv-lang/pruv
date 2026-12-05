#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn text(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Vec<String> { (0..self.int()).map(|_| self.text()).collect() }
    fn ints(&mut self) -> Vec<i64> { (0..self.int()).map(|_| self.int()).collect() }
}

// The LLVM binding takes an owned ABI buffer for Vec<i64>. Prepare it on
// the host before timing the port.
#[cfg(llvm)]
fn solution_roles(roles: Vec<i64>) -> solution::pruv_owned::PruvOwned<i64> {
    solution::pruv_owned::PruvOwned::from_slice(&roles)
}

#[cfg(not(any(llvm, hand_only)))]
use std::convert::identity as solution_roles;

macro_rules! call {
    ($port:ident, $roles:path, $line:expr) => {{
        use $port as p;
        let mut x = Input($line.split_whitespace());
        let op = x.0.next().unwrap();
        let out = match op {
            "guest_may_change" => i64::from(p::guest_may_change(x.flag(), x.int(), x.int())),
            "block_reason" => p::block_reason(x.flag(), x.int(), x.int(), x.flag()),
            "guest_connected" => i64::from(p::guest_connected(x.flag(), x.flag(), x.int())),
            "guest_linked" => i64::from(p::guest_linked(x.flag(), x.flag(), x.int(), x.int())),
            "input_open" => i64::from(p::input_open(x.flag(), x.flag(), x.int(), x.int())),
            "input_block_reason" => p::input_block_reason(x.flag(), x.flag(), x.int(), x.int(), x.flag()),
            "participant_mode" => i64::from(p::participant_mode(x.flag(), x.flag())),
            "participant_role" => p::participant_role(&x.text(), &x.strings(), &$roles(x.ints())),
            "project_editable" => i64::from(p::project_editable(x.flag(), x.flag(), x.int(), x.int(),
                x.flag(), x.flag(), &x.text(), &x.strings(), &$roles(x.ints()))),
            "folder_editable" => i64::from(p::folder_editable(x.flag(), x.flag(), x.int(), x.int(),
                x.flag(), x.flag(), &x.text(), &x.strings(), &x.strings(), &x.strings(), &$roles(x.ints()))),
            "host_features_known" => i64::from(p::host_features_known(x.flag(), x.flag())),
            "host_supports" => i64::from(p::host_supports(x.flag(), &x.text(), &x.strings())),
            "org_settings_allowed" => i64::from(p::org_settings_allowed(x.flag(), x.flag(), x.flag(),
                x.flag(), &x.strings())),
            _ => panic!("unknown operation {op}"),
        };
        assert!(x.0.next().is_none(), "extra case input");
        out
    }};
}

fn time(repeats: u32, mut body: impl FnMut()) -> f64 {
    body();
    let start = Instant::now();
    for _ in 0..repeats { body(); }
    start.elapsed().as_nanos() as f64 / f64::from(repeats)
}

macro_rules! bench {
    ($port:ident, $roles:path, $cell:expr) => {{
        use $port as p;
        let n = if $cell == "participant_role-L" { 4096 } else { 128 };
        let ids: Vec<_> = (0..n).map(|i| format!("project-{i:04}")).collect();
        let paths: Vec<_> = (0..n).map(|i| format!("/workspace/{i:04}")).collect();
        let roles = $roles(vec![1; n]);
        let last = &ids[n - 1];
        match $cell {
            "participant_role-M" | "participant_role-L" => time(5000, || {
                black_box(p::participant_role(black_box(last), black_box(&ids), black_box(&roles)));
            }),
            "folder_editable-M" => time(5000, || {
                black_box(p::folder_editable(true, true, 2, 1, true, false,
                    black_box(&paths[n - 1]), black_box(&paths), black_box(&ids),
                    black_box(&ids), black_box(&roles)));
            }),
            "host_supports-M" => time(5000, || {
                black_box(p::host_supports(false, black_box(last), black_box(&ids)));
            }),
            "block_reason-tiny" => time(200000, || {
                black_box(p::block_reason(black_box(true), black_box(0), black_box(3), black_box(false)));
            }),
            _ => panic!("unknown smoke cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("bench") {
        let cell = args[3].as_str();
        let ns = match args[2].as_str() {
            "hand" => bench!(hand, std::convert::identity, cell),
            #[cfg(not(hand_only))]
            "pruv" => bench!(solution, solution_roles, cell),
            _ => panic!("unknown smoke lane"),
        };
        println!("{ns}");
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = call!(hand, std::convert::identity, line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", call!(solution, solution_roles, line));
    }
}
