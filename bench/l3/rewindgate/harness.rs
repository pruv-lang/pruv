#![allow(dead_code, unused_parens)]

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct CountAlloc;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: CountAlloc = CountAlloc;

unsafe impl GlobalAlloc for CountAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
}

struct Words<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Words<'a> {
    fn next(&mut self) -> &'a str { self.0.next().unwrap() }
    fn n(&mut self) -> i64 { self.next().parse().unwrap() }
    fn b(&mut self) -> bool { self.n() == 1 }
    fn s(&mut self) -> String {
        let word = self.next();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn list(&mut self) -> Vec<String> {
        (0..self.n()).map(|_| self.s()).collect()
    }
}

fn flag(value: bool) -> u8 { u8::from(value) }

macro_rules! lane {
    ($cases:ident, $branch:ident, $overwrite:ident, $m:ident) => {
        fn $cases(line: &str) -> String {
            let mut w = Words(line.split_whitespace());
            match w.next() {
                "B" => {
                    let v: [i64; 15] = std::array::from_fn(|_| w.n());
                    let (session, turn, request) = (w.s(), w.s(), w.s());
                    let (start_state, start) = (w.n(), w.s());
                    let (engine, model, effort, whole) = (w.n(), w.n(), w.n(), w.n());
                    let ids = w.list();
                    let code = $m::branch_input_code(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7],
                        v[8], v[9], v[10], v[11], v[12], v[13], $m::attachment_ids_ok(&ids), v[14]);
                    let ok = $m::branch_create_ok(&session, &turn, v[0], &request, start_state, &start,
                        engine, model, effort, whole, v[1] != 0, code);
                    format!("{}:{code}", flag(ok))
                }
                "P" => {
                    let (session, has_turn, turn) = (w.s(), w.b(), w.s());
                    let (has_op, op, has_apply, apply) = (w.b(), w.s(), w.b(), w.s());
                    $m::restore_plan_ok(&session, has_turn, &turn, has_op, &op, has_apply, &apply).to_string()
                }
                kind @ ("R" | "U") => {
                    let (session, turn, op, apply) = (w.s(), w.s(), w.s(), w.n());
                    let (request, hash, is_array, paths) = (w.s(), w.s(), w.b(), w.list());
                    let ok = if kind == "R" {
                        $m::restore_run_ok(&session, &turn, apply, &request, &hash, is_array, &paths)
                    } else {
                        $m::restore_undo_ok(&session, &op, &request, &hash, is_array, &paths)
                    };
                    flag(ok).to_string()
                }
                "T" => {
                    let (op, is_array, count) = (w.s(), w.b(), w.n());
                    if !$m::restore_trashed_head_ok(&op, is_array, count) { return "0".into(); }
                    let mut out = String::from("1");
                    let mut paths = Vec::new();
                    for _ in 0..w.n() {
                        let (path, path_is_string, trashed_is_bool, trashed) = (w.s(), w.b(), w.b(), w.b());
                        let (unknown, reason_state, reason) = (w.n(), w.n(), w.s());
                        if !path_is_string || !$m::trashed_item_ok(&path, trashed_is_bool, unknown, reason_state) {
                            return "0".into();
                        }
                        paths.push(path);
                        let keep = flag($m::trashed_keep(trashed, unknown == 1));
                        let cut = if reason_state == 1 {
                            let cut = $m::reason_cut(&reason);
                            assert!(reason.is_char_boundary(cut as usize));
                            cut.to_string()
                        } else {
                            "-".into()
                        };
                        out.push_str(&format!(":{keep},{cut}"));
                    }
                    if $m::trashed_paths_ok(&paths) { out } else { "0".into() }
                }
                _ => panic!("unknown fixture"),
            }
        }

        fn $branch() -> i64 {
            let mut check = 0;
            for i in 0..1_000_000 {
                check += black_box($m::branch_input_code(black_box(1 + i % 3), 1, 0, 0, 0, 1,
                    1, 1, 0, 0, 0, 0, black_box(i % 2), black_box(i % 104), true, 1));
            }
            check
        }

        fn $overwrite(paths: &Vec<String>) -> i64 {
            i64::from(black_box($m::overwrite_ok(black_box(paths))))
        }
    };
}

lane!(hand_case, hand_branch, hand_overwrite, hand);
lane!(pruv_case, pruv_branch, pruv_overwrite, sol);

fn perf(rounds: usize, cell: &str) {
    let paths: Vec<String> = (0..5000).map(|i| format!("src/복원/{i}.ts")).collect();
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0, 0];
    let mut checks = [0, 0];
    let measure = |lane| match (cell, lane) {
        ("M", 0) => hand_branch(),
        ("M", 1) => pruv_branch(),
        ("L", 0) => hand_overwrite(&paths),
        ("L", 1) => pruv_overwrite(&paths),
        _ => unreachable!(),
    };
    for lane in 0..2 {
        black_box(measure(lane));
    }
    for round in 0..rounds {
        for lane in [round % 2, 1 - round % 2] {
            let before = ALLOCS.load(Relaxed);
            let start = Instant::now();
            let check = measure(lane);
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Relaxed) - before;
            times[lane].push(elapsed);
            checks[lane] += check;
        }
    }
    assert_eq!(checks[0], checks[1]);
    for lane in 0..2 {
        times[lane].sort_unstable();
        println!("{} {}", times[lane][rounds / 2], allocs[lane] as f64 / rounds as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "perf" {
        perf(args[2].parse().unwrap(), &args[3]);
    } else {
        for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
            let fields = line.split_once('\t').unwrap().0;
            println!("{}\t{}", hand_case(fields), pruv_case(fields));
        }
    }
}
