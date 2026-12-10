// Harness for projgroupin: `hand <wire>` / `pruv <wire>` print one result per case, `perf <rounds>` times both lanes,
// `mem <cell> <lane>` prints allocations and peak heap of one cell. Numeric codes exist only here (the judge's protocol).
#[path = "hand/projgroupin.rs"]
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
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn field(&mut self) -> (i64, String) {
        let tag = self.int();
        let word = self.0.next().unwrap();
        let bytes = if word == "-" { Vec::new() } else {
            (0..word.len()).step_by(2)
                .map(|i| u8::from_str_radix(&word[i..i+2], 16).unwrap()).collect()
        };
        (tag, String::from_utf8(bytes).unwrap())
    }
    fn array(&mut self) -> (i64, Vec<(i64, String)>) {
        let shape = self.int();
        let count = self.int();
        (shape, (0..count).map(|_| self.field()).collect())
    }
}

macro_rules! lane {
    ($lane:ident, $port:ident) => {
        pub mod $lane {
            use super::{Wire, $port as port};

            fn given((tag, value): (i64, String)) -> Option<String> {
                if tag == 2 { Some(value) } else { None }
            }
            fn text((tag, value): (i64, String)) -> port::TextField {
                match tag {
                    0 => port::TextField::Absent,
                    2 => port::TextField::Text(value),
                    _ => port::TextField::Wrong,
                }
            }
            // A list with a non-string item is Wrong: the items are only strings.
            fn list((shape, items): (i64, Vec<(i64, String)>)) -> (port::ListShape, Vec<String>) {
                if shape == 0 { return (port::ListShape::Absent, Vec::new()); }
                if shape < 0 || items.iter().any(|(tag, _)| *tag != 2) { return (port::ListShape::Wrong, Vec::new()); }
                (port::ListShape::Items, items.into_iter().map(|(_, value)| value).collect())
            }
            pub fn name(raw: &str) -> (bool, usize, usize) {
                let lo = port::trim_lo(raw);
                let hi = port::trim_hi(raw, lo);
                (port::name_ok(raw, &raw[lo..hi]), lo, hi)
            }
            fn code(verdict: port::GroupVerdict) -> i64 {
                match verdict {
                    port::GroupVerdict::Reject => 0,
                    port::GroupVerdict::Accept => 1,
                    port::GroupVerdict::NameError => 2,
                    port::GroupVerdict::GroupChangeError => 3,
                    port::GroupVerdict::FilterChangeError => 4,
                }
            }
            fn state_code(state: port::FilterState) -> i64 {
                match state {
                    port::FilterState::Attention => 1,
                    port::FilterState::Running => 2,
                    port::FilterState::Unread => 3,
                    port::FilterState::Failed => 4,
                }
            }
            fn activity_code(activity: &port::TextField) -> i64 {
                let port::TextField::Text(value) = activity else { return 0; };
                match port::activity_of(value) {
                    None => 0,
                    Some(port::Activity::Today) => 1,
                    Some(port::Activity::Week) => 2,
                    Some(port::Activity::Month) => 3,
                }
            }
            pub fn eval(w: &mut Wire) -> Vec<i64> {
                let kind = w.int();
                let (name_tag, raw) = w.field();
                let (mut name_fine, mut lo, mut hi) = (false, 0, 0);
                if name_tag == 2 { (name_fine, lo, hi) = name(&raw); }
                if kind == 8 {
                    let named = if name_tag == 2 { if name_fine { 1 } else { 2 } } else { 0 };
                    return vec![named, lo as i64, hi as i64, i64::from(port::has_control(&raw))];
                }
                let name = match name_tag {
                    0 => port::NameField::Absent,
                    2 => port::NameField::Read(name_fine),
                    _ => port::NameField::Wrong,
                };

                let project = w.field();
                let project_present = project.0 != 0;
                let group = w.field();
                let group_key = w.int() == 1;
                let filter_id = given(w.field());
                let move_code = w.int();
                let mv = match move_code {
                    0 => port::MoveField::Absent,
                    -1 => port::MoveField::Up,
                    1 => port::MoveField::Down,
                    _ => port::MoveField::Wrong,
                };
                let rule_present = w.int() == 1;
                let object = w.int() == 1;
                let rule_field = if !rule_present { port::RuleField::Absent }
                    else if object { port::RuleField::Object }
                    else { port::RuleField::Wrong };
                let (states, state_items) = list(w.array());
                let activity = text(w.field());
                let (ids, id_items) = list(w.array());
                let rule = if rule_present {
                    Some(port::rule_ok(rule_field, states, &state_items, &activity, ids, &id_items))
                } else { None };

                let group_id = given(group.clone());
                let group_null = group.0 == 1;
                let code = match kind {
                    1 => code(port::create_group(name, &text(project))),
                    2 => code(port::update_group(&group_id, name, mv)),
                    3 => i64::from(port::delete_group(&group_id)),
                    4 => {
                        let field = match group {
                            _ if !group_key => port::GroupField::Absent,
                            (0, _) => port::GroupField::Absent,
                            (1, _) => port::GroupField::Null,
                            (2, value) => port::GroupField::Id(value),
                            _ => port::GroupField::Wrong,
                        };
                        i64::from(port::set_group(&given(project), &field))
                    }
                    5 => code(port::create_filter(name, rule)),
                    6 => code(port::update_filter(&filter_id, name, rule)),
                    7 => i64::from(port::delete_filter(&filter_id)),
                    _ => 0,
                };
                let mut out = vec![code];
                if code != 1 { return out; }
                if matches!(kind, 1 | 2 | 5 | 6) && name_tag == 2 { out.extend([lo as i64, hi as i64]); }
                match kind {
                    1 => out.push(i64::from(project_present)),
                    2 => out.push(move_code),
                    4 => out.push(if group_null { 1 } else { 2 }),
                    5 | 6 if rule_present => {
                        let kept = port::read_states(&state_items).unwrap();
                        let indices = port::dedupe_ids(&id_items);
                        out.push(if kept.is_empty() { -1 } else { kept.len() as i64 });
                        out.extend(kept.iter().map(|&state| state_code(state)));
                        out.push(activity_code(&activity));
                        out.push(if indices.is_empty() { -1 } else { indices.len() as i64 });
                        out.extend(indices.iter().map(|&i| i as i64));
                    }
                    _ => {}
                }
                out
            }
            pub fn ids(ids: &Vec<String>) -> usize {
                let kept = port::dedupe_ids(ids);
                kept.len() * 1_000_000 + kept.last().copied().unwrap_or(0)
            }
            pub fn states(raw: &Vec<String>) -> usize {
                let kept = port::read_states(raw).unwrap();
                kept.iter().fold(kept.len(), |sum, &state| sum * 8 + state_code(state) as usize)
            }
            pub fn tiny(project: &Option<String>, null: bool) -> usize {
                let group = if null { port::GroupField::Null } else { port::GroupField::Absent };
                usize::from(port::set_group(project, std::hint::black_box(&group)))
            }
        }
    };
}

lane!(baseline, hand);
#[cfg(not(hand_only))]
lane!(compiled, pruv);

#[cfg(not(hand_only))]
const CELLS: [(&str, usize); 5] =
    [("name_ok L", 500), ("dedupe_ids M", 2000), ("dedupe_ids L", 80), ("set_group tiny", 1000000), ("read_states M", 5000)];

/// One cell as a closure over prebuilt inputs; the sum keeps both lanes' results comparable.
#[cfg(not(hand_only))]
fn cell(label: &str, lane: &str) -> Box<dyn FnMut(usize) -> usize> {
    use std::hint::black_box;
    let hand = lane == "hand";
    match label {
        "name_ok L" => {
            let long = "前".repeat(32768);
            Box::new(move |_| {
                let (ok, lo, hi) = if hand { baseline::name(black_box(&long)) } else { compiled::name(black_box(&long)) };
                usize::from(ok) + lo + hi
            })
        }
        "dedupe_ids M" | "dedupe_ids L" => {
            let size = if label == "dedupe_ids M" { 256 } else { 8192 };
            let ids: Vec<_> = (0..size).map(|i| format!("00000000-0000-0000-0000-{:012x}", i % (size / 2))).collect();
            Box::new(move |_| if hand { baseline::ids(black_box(&ids)) } else { compiled::ids(black_box(&ids)) })
        }
        "set_group tiny" => {
            let project = Some("00000000-0000-0000-0000-000000000001".to_string());
            Box::new(move |i| {
                if hand { baseline::tiny(black_box(&project), black_box(i % 2 == 0)) }
                else { compiled::tiny(black_box(&project), black_box(i % 2 == 0)) }
            })
        }
        _ => {
            let raw: Vec<_> = (0..256).map(|i| ["unread", "running", "failed", "attention"][i % 4].to_string()).collect();
            Box::new(move |_| if hand { baseline::states(black_box(&raw)) } else { compiled::states(black_box(&raw)) })
        }
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    for (label, repeats) in CELLS {
        let mut hand = cell(label, "hand");
        let mut pruv = cell(label, "pruv");
        let (mut best_hand, mut best_pruv) = (f64::INFINITY, f64::INFINITY);
        // hand and Pruv alternate, one round each.
        for _ in 0..rounds {
            let mut sums = [0usize; 2];
            for (k, run) in [&mut hand, &mut pruv].into_iter().enumerate() {
                let start = Instant::now();
                for i in 0..repeats { sums[k] = sums[k].wrapping_add(black_box(run(i))); }
                let took = start.elapsed().as_secs_f64() / repeats as f64 * 1e9;
                let best = if k == 0 { &mut best_hand } else { &mut best_pruv };
                *best = best.min(took);
            }
            assert_eq!(sums[0], sums[1], "{label}: lanes disagree");
        }
        println!("{label:16} hand {best_hand:12.1} ns  pruv {best_pruv:12.1} ns  {:.2}x Pruv/hand", best_pruv / best_hand);
    }
}

#[cfg(not(hand_only))]
fn mem(label: &str, lane: &str) {
    let mut run = cell(label, lane);
    let (allocs, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
    PEAK.store(live, Ordering::Relaxed);
    for i in 0..10 { std::hint::black_box(run(i)); }
    println!("{} {}", ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    #[cfg(not(hand_only))]
    if args[1] == "mem" {
        mem(&args[2], &args[3]);
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let mut wire = Wire(line.split_whitespace());
        let out = match args[1].as_str() {
            "hand" => baseline::eval(&mut wire),
            #[cfg(not(hand_only))]
            "pruv" => compiled::eval(&mut wire),
            _ => panic!("Unknown lane"),
        };
        assert!(wire.0.next().is_none(), "Unread fixture fields");
        println!("{out:?}");
    }
}
