// Harness for the worktree / branch / copy input readers. `hand|pruv <wire file>` prints one `[code, keep_step,
// keep_turn, keep_from]` line per case; `perf <rounds>` times both lanes with allocation count and peak heap per call;
// `rss <cell> <hand|pruv>` runs one cell of one lane (run.py reads its max RSS). Packets exist only here.
#![allow(dead_code)]
#[path = "hand/worktreein.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn word(&mut self) -> &str {
        self.0.next().unwrap()
    }

    fn string(&mut self) -> String {
        let word = self.word();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    // `0 -` is not a string, `1 <hex>` is.
    fn optional(&mut self) -> Option<String> {
        let present = self.word() == "1";
        let text = self.string();
        present.then_some(text)
    }

    // `0` not a boolean, `1` false, `2` true.
    fn boolean(&mut self) -> Option<bool> {
        match self.word() {
            "1" => Some(false),
            "2" => Some(true),
            _ => None,
        }
    }
}

type Answer = (i64, bool, bool, bool);

macro_rules! lane {
    ($name:ident, $lane:ident) => {
        fn $name(op: &str, wire: &mut Wire) -> Answer {
            use $lane::*;
            let field = |wire: &mut Wire| {
                let kind = wire.word().to_string();
                let text = wire.string();
                match kind.as_str() {
                    "0" => TextField::Absent,
                    "1" => TextField::Text(text),
                    _ => TextField::Other,
                }
            };
            let flat = |code: i64| (code, false, false, false);
            match op {
                "worktree-status" => flat(i64::from(worktree_status(&wire.string()))),
                "worktree-prep-view" => {
                    let (action, source, id, cwd) = (wire.string(), wire.string(), wire.string(), wire.string());
                    flat(match worktree_prep_view(&action, &source, &id, &cwd) {
                        None => 0,
                        Some(PrepView::Source) => 1,
                        Some(PrepView::Output) => 2,
                        Some(PrepView::Env) => 3,
                    })
                }
                "worktree-prep" => {
                    let (action, source) = (wire.string(), wire.string());
                    let command = wire.optional();
                    let (hash, id) = (wire.string(), wire.string());
                    flat(match worktree_prep(&action, &source, &command, &hash, &id) {
                        None => 0,
                        Some(PrepRead::SaveCommand) => 1,
                        Some(PrepRead::Approve) => 2,
                        Some(PrepRead::Rerun) => 3,
                    })
                }
                "worktree-merge-view" => {
                    let (action, id) = (wire.string(), wire.string());
                    flat(i64::from(worktree_merge_view(&action, &id)))
                }
                "worktree-merge" => {
                    let (action, id, method) = (wire.string(), wire.string(), wire.string());
                    let message = wire.optional();
                    let head = wire.string();
                    let (discard, delete_branch) = (wire.boolean(), wire.boolean());
                    let step = wire.optional();
                    match worktree_merge(&action, &id, &method, &message, &head, discard, delete_branch, &step) {
                        None => flat(0),
                        Some(MergeRead::Merge(keep)) => (1, keep, false, false),
                        Some(MergeRead::Sync(keep)) => (2, keep, false, false),
                        Some(MergeRead::Clean(keep)) => (3, keep, false, false),
                    }
                }
                "copy-view" => {
                    let (action, id) = (wire.string(), wire.string());
                    flat(i64::from(copy_view(&action, &id)))
                }
                "copy-change" => {
                    let (action, id, expect) = (wire.string(), wire.string(), wire.string());
                    flat(match copy_change(&action, &id, &expect, wire.boolean()) {
                        None => 0,
                        Some(CopyRead::Apply) => 1,
                        Some(CopyRead::Clean) => 2,
                    })
                }
                "branch-view" => {
                    let (action, folder, id, file, session) =
                        (wire.string(), wire.string(), wire.string(), wire.string(), wire.string());
                    let turn = field(wire);
                    let (after, delegation, attempt) = (wire.string(), wire.string(), wire.string());
                    match branch_view(&action, &folder, &id, &file, &session, &turn, &after, &delegation, &attempt) {
                        None => flat(0),
                        Some(BranchView::List) => flat(1),
                        Some(BranchView::BaseFiles) => flat(2),
                        Some(BranchView::BaseFile) => flat(3),
                        Some(BranchView::CompareFiles(keep)) => (4, false, keep, false),
                        Some(BranchView::CompareFile) => flat(5),
                        Some(BranchView::DelegationFiles) => flat(6),
                        Some(BranchView::DelegationFile) => flat(7),
                    }
                }
                "branch-change" => {
                    let (action, folder) = (wire.string(), wire.string());
                    let name = wire.optional();
                    let from = field(wire);
                    match branch_change(&action, &folder, &name, &from) {
                        None => flat(0),
                        Some(BranchChange::Switch) => flat(1),
                        Some(BranchChange::Rename(keep)) => (2, false, false, keep),
                    }
                }
                _ => panic!("unknown reader: {op}"),
            }
        }
    };
}
lane!(hand_lane, hand);
#[cfg(not(hand_only))]
lane!(pruv_lane, pruv);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    {
        if args[1] == "perf" {
            perf::run(args[2].parse().unwrap(), None);
            return;
        }
        if args[1] == "rss" {
            perf::run(1, Some((&args[2], &args[3])));
            return;
        }
    }
    let content = std::fs::read_to_string(&args[2]).unwrap();
    for line in content.lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        let answer = if args[1] == "hand" {
            hand_lane(op, &mut wire)
        } else {
            #[cfg(not(hand_only))]
            {
                pruv_lane(op, &mut wire)
            }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_none());
        println!("[{},{},{},{}]", answer.0, answer.1, answer.2, answer.3);
    }
}

#[cfg(not(hand_only))]
mod perf {
    use super::{hand, pruv, ALLOCS, LIVE, PEAK};
    use std::sync::atomic::Ordering;
    use std::{hint::black_box, time::Instant};

    const ID: &str = "abcdef00-1234-abcd-5678-0123456789ab";

    fn timed<F: FnMut(usize) -> i64>(count: usize, f: &mut F) -> (f64, u64, u64) {
        let (allocs, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
        PEAK.store(live, Ordering::Relaxed);
        let start = Instant::now();
        let mut sum = 0;
        for i in 0..count {
            sum += black_box(f(black_box(i)));
        }
        black_box(sum);
        let seconds = start.elapsed().as_secs_f64();
        (seconds, ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live)
    }

    pub fn run(rounds: usize, only: Option<(&str, &str)>) {
        let command = "x".repeat(10000);
        let path = "😀".repeat(4096);
        let file = "😀".repeat(2048);
        let message = Some("m".repeat(400));
        let steps = [Some("A0-".repeat(12)), Some("g".repeat(36)), None, Some("A0-".repeat(11))];
        let head = "f".repeat(40);
        let folder = path.clone();

        macro_rules! cell {
            ($label:expr, $count:expr, |$lane:ident, $i:ident| $body:expr) => {{
                let mut hand_f = |$i: usize| {
                    use hand as $lane;
                    $body
                };
                let mut pruv_f = |$i: usize| {
                    use pruv as $lane;
                    $body
                };
                match only {
                    Some((cell, lane)) if cell == $label => {
                        if lane == "hand" { timed($count, &mut hand_f); } else { timed($count, &mut pruv_f); }
                    }
                    Some(_) => {}
                    None => {
                        for round in 0..rounds {
                            let (h, p) = if round % 2 == 0 {
                                let h = timed($count, &mut hand_f);
                                (h, timed($count, &mut pruv_f))
                            } else {
                                let p = timed($count, &mut pruv_f);
                                (timed($count, &mut hand_f), p)
                            };
                            println!("{} round {}: hand {:.6}s Pruv {:.6}s {:.3}x allocs {}/{} peak {}/{}", $label,
                                     round + 1, h.0, p.0, p.0 / h.0, p.1, h.1, p.2, h.2);
                        }
                    }
                }
            }};
        }

        cell!("command_ok L", 20_000, |lane, _i| i64::from(lane::command_ok(black_box(&command))));
        cell!("path_ok L", 10_000, |lane, _i| i64::from(lane::path_ok(black_box(&path))));
        cell!("branch_view M", 100_000, |lane, i| {
            let action = ["list", "base-files", "base-file", "compare-files", "compare-file", "delegation-files",
                          "delegation-file", "nothing"][i % 8];
            let turn = lane::TextField::Absent;
            lane::branch_view(black_box(action), &folder, ID, &file, ID, &turn, ID, ID, ID).is_some() as i64
        });
        cell!("worktree_status tiny", 2_000_000, |lane, _i| i64::from(lane::worktree_status(black_box(ID))));
        cell!("worktree_merge M", 200_000, |lane, i| {
            let action = ["merge", "sync-base", "recheck", "clean", "nothing"][i % 5];
            lane::worktree_merge(black_box(action), ID, "squash", &message, &head, Some(false), Some(true),
                                 black_box(&steps[i % 4])).is_some() as i64
        });
    }
}
