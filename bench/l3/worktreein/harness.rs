#[path = "hand/worktreein.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {{
        match $op {
            "worktree-status" => {
                let id = $wire.string();
                $lane::worktree_status_verdict(&id)
            }
            "worktree-prep-view" => {
                let action = $lane::action_code(&$wire.string());
                let source = $wire.string();
                let id = $wire.string();
                let cwd = $wire.string();
                $lane::worktree_prep_view_verdict(action, &source, &id, &cwd)
            }
            "worktree-prep" => {
                let action = $lane::action_code(&$wire.string());
                let source = $wire.string();
                let command = $wire.string();
                let command_string = $wire.flag();
                let hash = $wire.string();
                let id = $wire.string();
                $lane::worktree_prep_verdict(action, &source, &command, command_string, &hash, &id)
            }
            "worktree-merge-view" => {
                let action = $lane::action_code(&$wire.string());
                let id = $wire.string();
                $lane::worktree_merge_view_verdict(action, &id)
            }
            "worktree-merge" => {
                let action = $lane::action_code(&$wire.string());
                let id = $wire.string();
                let method = $lane::method_code(&$wire.string());
                let message = $wire.string();
                let message_string = $wire.flag();
                let head = $wire.string();
                let discard = $wire.int();
                let delete_branch = $wire.int();
                let step = $wire.string();
                $lane::worktree_merge_verdict(action, &id, method, &message, message_string, &head, discard, delete_branch, &step)
            }
            "copy-view" => {
                let action = $lane::action_code(&$wire.string());
                let id = $wire.string();
                $lane::copy_view_verdict(action, &id)
            }
            "copy-change" => {
                let action = $lane::action_code(&$wire.string());
                let id = $wire.string();
                let expect = $wire.string();
                let discard = $wire.int();
                $lane::copy_change_verdict(action, &id, &expect, discard)
            }
            "branch-view" => {
                let action = $lane::action_code(&$wire.string());
                let folder = $wire.string();
                let id = $wire.string();
                let file = $wire.string();
                let session = $wire.string();
                let turn = $wire.string();
                let turn_type = $wire.int();
                let after = $wire.string();
                let delegation = $wire.string();
                let attempt = $wire.string();
                $lane::branch_view_verdict(action, &folder, &id, &file, &session, &turn, turn_type, &after, &delegation, &attempt)
            }
            "branch-change" => {
                let action = $lane::action_code(&$wire.string());
                let folder = $wire.string();
                let name = $wire.string();
                let name_string = $wire.flag();
                let from_name = $wire.string();
                let from_type = $wire.int();
                $lane::branch_change_verdict(action, &folder, &name, name_string, &from_name, from_type)
            }
            _ => panic!("unknown reader: {}", $op),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let content = std::fs::read_to_string(&args[2]).unwrap();
    for line in content.lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        let verdict = if args[1] == "hand" {
            let v = decide!(hand, op, wire);
            (v.code, v.keep_step, v.keep_turn, v.keep_from)
        } else {
            #[cfg(not(hand_only))]
            {
                let v = decide!(pruv, op, wire);
                (v.code, v.keep_step, v.keep_turn, v.keep_from)
            }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_none());
        println!("[{},{},{},{}]", verdict.0, verdict.1, verdict.2, verdict.3);
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    let command = "x".repeat(10000);
    let path = "😀".repeat(4096);
    let id = "abcdef00-1234-abcd-5678-0123456789ab";
    let file = "😀".repeat(2048);
    macro_rules! cell {
        ($label:expr, $count:expr, |$lane:ident, $i:ident| $body:expr) => {{
            fn time(count: usize, mut f: impl FnMut(usize) -> i64) -> f64 {
                let start = Instant::now();
                let mut sum = 0;
                for i in 0..count {
                    sum += black_box(f(black_box(i)));
                }
                black_box(sum);
                start.elapsed().as_secs_f64()
            }
            for round in 0..rounds {
                let hand = |$i| { use crate::hand as $lane; $body };
                let pruv = |$i| { use crate::pruv as $lane; $body };
                let (h, p) = if round % 2 == 0 {
                    let h = time($count, hand);
                    (h, time($count, pruv))
                } else {
                    let p = time($count, pruv);
                    (time($count, hand), p)
                };
                println!("{} round {}: hand {:.6}s Pruv {:.6}s {:.2}x", $label, round + 1, h, p, p / h);
            }
        }};
    }
    cell!("command_ok L", 20_000, |lane, _i| i64::from(lane::command_ok(black_box(&command))));
    cell!("path_ok L", 10_000, |lane, _i| i64::from(lane::path_ok(black_box(&path))));
    cell!("branch_view M", 100_000, |lane, i| {
        let action = [14, 15, 16, 17, 18, 19, 20, 0][i % 8];
        lane::branch_view_verdict(action, &path, id, &file, id, id, 1, id, id, id).code
    });
    cell!("worktree_status tiny", 2_000_000, |lane, _i| lane::worktree_status_verdict(black_box(id)).code);
}
