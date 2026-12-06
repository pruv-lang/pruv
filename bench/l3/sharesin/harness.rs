#[path = "hand/sharesin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

#[cfg(not(hand_only))]
use std::{hint::black_box, time::Instant};

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }

    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn strings(&mut self) -> Vec<String> {
        (0..self.int()).map(|_| self.string()).collect()
    }

    fn ints(&mut self) -> Vec<i64> {
        (0..self.int()).map(|_| self.int()).collect()
    }
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "audit-id-ok" => {
                let s = $wire.string();
                let verdict = $lane::audit_id_ok(&s);
                println!("{}", verdict);
            },
            "share-preview" => {
                let object = $wire.flag();
                let session = $wire.string();
                let turn_count = $wire.int();
                let turns = $wire.strings();
                let file_count = $wire.int();
                let file_turns = $wire.strings();
                let paths = $wire.strings();
                let objects = $wire.ints();
                let now = $wire.ints();
                let verdict = $lane::share_preview(object, &session, turn_count, &turns, file_count, &file_turns, &paths, &objects, &now);
                println!("{}", verdict);
            },
            "share-create" => {
                let object = $wire.flag();
                let draft = $wire.string();
                let days = $wire.int();
                let mask = $wire.flag();
                let confirm = $wire.flag();
                let verdict = $lane::share_create(object, &draft, days, mask, confirm);
                let device = $wire.string();
                println!("[{},{}]", verdict, verdict == 0 && $lane::audit_id_ok(&device));
            },
            "share-list" => {
                let object = $wire.flag();
                let present = $wire.flag();
                let session = $wire.string();
                let verdict = $lane::share_list(object, present, &session);
                println!("{}", verdict);
            },
            "share-revoke" => {
                let object = $wire.flag();
                let id = $wire.string();
                let verdict = $lane::share_revoke(object, &id);
                let device = $wire.string();
                println!("[{},{}]", verdict, verdict == 0 && $lane::audit_id_ok(&device));
            },
            "pane-sets-read" => {
                let verdict = $lane::pane_sets_read();
                println!("{}", verdict);
            },
            "pane-copy" => {
                let object = $wire.flag();
                let base = $wire.int();
                let depth = $wire.flag();
                let verdict = $lane::pane_copy(object, base, depth);
                println!("{}", verdict);
            },
            "pane-sets-import" => {
                let object = $wire.flag();
                let count = $wire.int();
                let ids = $wire.strings();
                let objects = $wire.ints();
                let names = $wire.ints();
                let layouts = $wire.ints();
                let autos = $wire.ints();
                let copies = $wire.ints();
                let bases = $wire.ints();
                let depths = $wire.ints();
                let verdict = $lane::pane_sets_import(object, count, &ids, &objects, &names, &layouts, &autos, &copies, &bases, &depths);
                println!("{}", verdict);
            },
            "pane-sets-save" => {
                let object = $wire.flag();
                let count = $wire.int();
                let ids = $wire.strings();
                let objects = $wire.ints();
                let names = $wire.ints();
                let layouts = $wire.ints();
                let autos = $wire.ints();
                let copies = $wire.ints();
                let bases = $wire.ints();
                let depths = $wire.ints();
                let removed_count = $wire.int();
                let removed = $wire.strings();
                let order_count = $wire.int();
                let order = $wire.strings();
                let revision = $wire.flag();
                let verdict = $lane::pane_sets_save(object, count, &ids, &objects, &names, &layouts, &autos, &copies, &bases, &depths, removed_count, &removed, order_count, &order, revision);
                println!("{}", verdict);
            },
            "transfer-export" => {
                let object = $wire.flag();
                let selection = $wire.int();
                let all = $wire.flag();
                let count = $wire.int();
                let items = $wire.strings();
                let primary = $wire.string();
                let git = $wire.flag();
                let export_present = $wire.flag();
                let export_id = $wire.string();
                let children = $wire.flag();
                let verdict = $lane::transfer_export(object, selection, all, count, &items, &primary, git, export_present, &export_id, children);
                println!("{}", verdict);
            },
            "transfer-inspect" => {
                let object = $wire.flag();
                let package = $wire.string();
                let target_present = $wire.flag();
                let target = $wire.string();
                let verdict = $lane::transfer_inspect(object, &package, target_present, &target);
                println!("{}", verdict);
            },
            "transfer-discard" => {
                let object = $wire.flag();
                let package = $wire.string();
                let side = $wire.int();
                let verdict = $lane::transfer_discard(object, &package, side);
                println!("{}", verdict);
            },
            "transfer-export-cancel" => {
                let object = $wire.flag();
                let id = $wire.string();
                let verdict = $lane::transfer_export_cancel(object, &id);
                println!("{}", verdict);
            },
            "transfer-undo" => {
                let object = $wire.flag();
                let id = $wire.string();
                let verdict = $lane::transfer_undo(object, &id);
                println!("{}", verdict);
            },
            "transfer-skill-candidates" => {
                let object = $wire.flag();
                let query_type = $wire.int();
                let query = $wire.string();
                let verdict = $lane::transfer_skill_candidates(object, query_type, &query);
                println!("{}", verdict);
            },
            "transfer-apply" => {
                let object = $wire.flag();
                let package = $wire.string();
                let count = $wire.int();
                let keys = $wire.strings();
                let objects = $wire.ints();
                let types = $wire.ints();
                let picks = $wire.ints();
                let confirmed = $wire.flag();
                let board_present = $wire.flag();
                let board = $wire.string();
                let project_present = $wire.flag();
                let project = $wire.string();
                let target_present = $wire.flag();
                let target = $wire.string();
                let verdict = $lane::transfer_apply(object, &package, count, &keys, &objects, &types, &picks, confirmed, board_present, &board, project_present, &project, target_present, &target);
                println!("{}", verdict);
            },
            _ => panic!("unknown operation {}", $op),
        }
    };
}

#[cfg(not(hand_only))]
fn measure(mut check: impl FnMut() -> i64, iterations: usize) -> f64 {
    assert_eq!(check(), 0);
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(check());
    }
    start.elapsed().as_secs_f64() * 1e9 / iterations as f64
}

#[cfg(not(hand_only))]
fn smoke(cell: &str, rounds: usize, iterations: usize, mut hand: impl FnMut() -> i64,
         mut pruv: impl FnMut() -> i64) {
    let mut max_ratio: f64 = 0.0;
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            let h = measure(&mut hand, iterations);
            (h, measure(&mut pruv, iterations))
        } else {
            let p = measure(&mut pruv, iterations);
            (measure(&mut hand, iterations), p)
        };
        max_ratio = max_ratio.max(p / h);
        println!("{cell} round={} hand={h:.2} ns pruv={p:.2} ns ratio={:.3}x", round + 1, p / h);
    }
    println!("{cell} max={max_ratio:.3}x");
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    for (cell, count, iterations) in [("choices-M", 1024, 2000), ("choices-L", 500_000, 12)] {
        let keys = vec!["share-key".to_owned(); count];
        let types = vec![1; count];
        let picks = vec![5; count];
        smoke(cell, rounds, iterations,
            || hand::choices_code(black_box(count as i64), black_box(&keys), black_box(&types), black_box(&types), black_box(&picks)),
            || pruv::choices_code(black_box(count as i64), black_box(&keys), black_box(&types), black_box(&types), black_box(&picks)));
    }
    let turns = vec!["abcdef00-0000-0000-0000-000000000000".to_owned(); 100];
    let empty = Vec::new();
    macro_rules! preview {
        ($lane:ident) => {
            $lane::share_preview(black_box(true), black_box(&turns[0]), black_box(100),
                black_box(&turns), 0, &empty, &empty, &[], &[])
        };
    }
    // Use one warmed fixture per lane and alternate timings.
    smoke("share-turns-M", rounds, 3000, || preview!(hand), || preview!(pruv));
    smoke("tiny-verdict", rounds, 1_000_000,
        || hand::share_list(black_box(true), black_box(false), black_box("")),
        || pruv::share_list(black_box(true), black_box(false), black_box("")));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        match args[1].as_str() {
            "hand" => decide!(hand, op, wire),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, op, wire),
            _ => panic!("unknown lane"),
        }
        assert!(wire.0.next().is_none());
    }
}
