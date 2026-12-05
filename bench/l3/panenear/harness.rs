#[allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[allow(dead_code)]
#[path = "@SOL@"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::{FromStr, SplitWhitespace};
use std::time::Instant;

struct Input<'a>(SplitWhitespace<'a>);
impl Input<'_> {
    fn word(&mut self) -> &str { self.0.next().expect("missing input field") }
    fn get<T: FromStr>(&mut self) -> T { self.word().parse().ok().expect("invalid input field") }
    fn flag(&mut self) -> bool { self.get::<i64>() != 0 }
    fn text(&mut self) -> String {
        let hex = self.word().as_bytes();
        if hex == b"-" { return String::new(); }
        assert_eq!(hex.len() % 2, 0);
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn hex(id: &str) -> String {
    if id.is_empty() { return "-".to_owned(); }
    let mut out = String::new();
    for byte in id.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn exercise<T>(rounds: usize, mut case: impl FnMut() -> T) -> T {
    if rounds == 0 { return case(); }
    let start = Instant::now();
    for _ in 1..rounds { black_box(case()); }
    let result = black_box(case());
    eprintln!("{}", start.elapsed().as_secs_f64() * 1e9 / rounds as f64);
    result
}

macro_rules! lane {
    ($module:ident, $input:ident, $op:ident, $rounds:ident) => {{
        let input = &mut $input;
        match $op {
            "constants" => format!("{} {} {}", $module::edge_tolerance(), $module::tie(), $module::unit()),
            "tables" => {
                let code = input.text();
                format!("{} {}", $module::dir_by_code(&code), $module::nth_by_letter(&code))
            }
            "leader" => {
                let code = input.text();
                let (leader, ctrl, meta, alt, shift, many, set) =
                    (input.flag(), input.flag(), input.flag(), input.flag(), input.flag(), input.flag(), input.get());
                let r = exercise($rounds, || $module::leader_action(black_box(&code), leader, ctrl, meta, alt, shift, many, set));
                format!("{} {}", r.kind, r.arg)
            }
            "nearest" => {
                let (dir, tolerance, target, len) = (input.get(), input.get(), input.text(), input.get::<usize>());
                let (mut l, mut t, mut r, mut b, mut ids) = (vec![], vec![], vec![], vec![], vec![]);
                for _ in 0..len {
                    ids.push(input.text());
                    l.push(input.get()); t.push(input.get()); r.push(input.get()); b.push(input.get());
                }
                exercise($rounds, || $module::nearest_pane(black_box(&l), &t, &r, &b, &ids, &target, dir, tolerance)).to_string()
            }
            "order" => {
                let (n, len) = (input.get(), input.get::<usize>());
                let (mut l, mut t) = (vec![], vec![]);
                for _ in 0..len { l.push(input.get()); t.push(input.get()); }
                $module::reading_order(&l, &t, n).to_string()
            }
            "tree" | "path" => {
                let target = if $op == "path" { input.text() } else { String::new() };
                let len = input.get::<usize>();
                let (mut kinds, mut dirs, mut sizes, mut a, mut b, mut ids) =
                    (vec![], vec![], vec![], vec![], vec![], vec![]);
                for _ in 0..len {
                    kinds.push(input.get()); dirs.push(input.get()); sizes.push(input.get());
                    a.push(input.get()); b.push(input.get()); ids.push(input.text());
                }
                if $op == "path" {
                    let mut path = vec![-1; len];
                    let depth = $module::path_to_leaf(&kinds, &a, &b, &ids, &target, &mut path);
                    let mut out = depth.to_string();
                    for side in &path[..depth.max(0) as usize] { write!(out, " {side}").unwrap(); }
                    out
                } else {
                    let (mut l, mut t, mut r, mut bottom, mut nodes) =
                        (vec![0.0; len], vec![0.0; len], vec![0.0; len], vec![0.0; len], vec![-1; len]);
                    let count = exercise($rounds, || {
                        let count = $module::tree_boxes(black_box(&kinds), &dirs, &sizes, &a, &b,
                            &mut nodes, &mut l, &mut t, &mut r, &mut bottom);
                        black_box((&nodes, &l, &t, &r, &bottom));
                        count
                    });
                    let mut out = count.to_string();
                    for i in 0..count as usize {
                        let id = &ids[nodes[i] as usize];
                        write!(out, " {} {} {} {} {} {}", nodes[i], hex(id), l[i], t[i], r[i], bottom[i]).unwrap();
                    }
                    out
                }
            }
            "segment" => {
                let r = $module::segment_specs(input.get(), input.flag(), input.flag(), input.get(), input.get());
                format!("{} {} {}", r.kind, r.cut, r.rest)
            }
            "share" => {
                let (axis, gesture, tree, found, visible, range) =
                    (input.get(), input.flag(), input.flag(), input.flag(), input.flag(), input.flag());
                let (percent, previous, now, width, height, left, top, thick, min, max) =
                    (input.get(), input.get(), input.get(), input.get(), input.get(),
                     input.get(), input.get(), input.get(), input.get(), input.get());
                let len = input.get::<usize>();
                let dirs: Vec<i64> = (0..len).map(|_| input.get()).collect();
                let sides: Vec<bool> = (0..len).map(|_| input.flag()).collect();
                let (status, split, abs, current, previous) = exercise($rounds, || {
                    let status = $module::share_begin(black_box(gesture), tree, found);
                    if status != 0 { return (status, -1, 0.0, 0.0, 0.0); }
                    let split = $module::share_split(axis, &dirs);
                    let status = $module::share_ready(split, visible, range);
                    if status != 0 { return (status, split, 0.0, 0.0, 0.0); }
                    let second = sides[split as usize];
                    let abs = $module::share_abs(axis, second, percent, width, height, left, top, thick, min, max);
                    (0, split, abs, $module::share_percent(second, now), $module::share_percent(second, previous))
                });
                if status != 0 { status.to_string() }
                else { format!("0 {split} {abs} {current} {previous}") }
            }
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn run(line: &str, pruv: bool, rounds: usize) -> String {
    let mut input = Input(line.split_whitespace());
    let op = input.0.next().expect("missing operation");
    // Stubs preserve the harness shape for entries without a host ABI.
    if pruv {
        if (cfg!(off_tree) && op == "tree")
            || (cfg!(off_nearest) && op == "nearest")
            || (cfg!(off_path) && op == "path")
        {
            return "off".to_owned();
        }
        lane!(solution, input, op, rounds)
    } else {
        lane!(hand, input, op, rounds)
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        if args.len() == 3 {
            println!("{}", run(&line, args[1] == "pruv", args[2].parse().unwrap()));
        } else {
            println!("{}|{}", run(&line, false, 0), run(&line, true, 0));
        }
    }
}
