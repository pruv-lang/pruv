use std::collections::{HashMap, HashSet};
use std::fmt::Display;
#[cfg(pruv)]
use std::hint::black_box;
#[cfg(pruv)]
use std::time::Instant;

#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

// Normalize nominal record types at the call site.
macro_rules! call {
    ($lane:expr, $name:ident($($arg:expr),*); $consume:ident) => {
        match $lane {
            Lane::Hand => $consume(hand::$name($($arg),*).as_slice()),
            #[cfg(pruv)]
            Lane::Pruv => $consume(sol::$name($($arg),*).as_slice()),
        }
    };
    (@fields $value:expr) => { $value };
    (@fields $value:expr, $($field:ident),+) => {{
        let result = $value;
        ($(result.$field),+)
    }};
    ($lane:expr, $name:ident($($arg:expr),*) $(=> $($field:ident),+)?) => {
        match $lane {
            Lane::Hand => call!(@fields hand::$name($($arg),*) $(, $($field),+)?),
            #[cfg(pruv)]
            Lane::Pruv => call!(@fields sol::$name($($arg),*) $(, $($field),+)?),
        }
    };
}

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str {
        self.0.next().unwrap()
    }

    fn string(&mut self) -> &'a str {
        self.word().strip_prefix('s').unwrap()
    }

    fn number(&mut self) -> i64 {
        self.word().parse().unwrap()
    }

    fn bit(&mut self) -> bool {
        self.number() != 0
    }
}

fn push(out: &mut Vec<String>, value: impl Display) {
    out.push(value.to_string());
}

fn shown(occupancy: &HashMap<&str, (bool, &str)>, elsewhere: &HashSet<&str>, pane: &str, session: &str) -> bool {
    elsewhere.contains(session) ||
        occupancy.iter().any(|(&other, &(_, value))| other != pane && value == session)
}

fn world(lane: Lane, input: &mut Input<'_>) -> Vec<String> {
    let base = input.number();
    let cursor = input.number();
    let target = input.number();
    let set = input.string();
    let mut occupancy = HashMap::new();
    for _ in 0..input.number() {
        occupancy.insert(input.string(), (input.bit(), input.string()));
    }
    let elsewhere: HashSet<_> = (0..input.number()).map(|_| input.string()).collect();
    let closing: HashMap<_, _> = (0..input.number())
        .map(|_| (input.string(), input.string()))
        .collect();

    let mut panes = Vec::new();
    let mut from = Vec::new();
    let mut to = Vec::new();
    let mut back_flags = Vec::new();
    let mut forward_flags = Vec::new();
    let mut backward_viable = Vec::new();
    let mut forward_viable = Vec::new();
    let mut flags = Vec::new();
    let n = input.number();
    for _ in 0..n {
        panes.push(input.string().to_owned());
        from.push(input.string().to_owned());
        to.push(input.string().to_owned());
        let entry_set = input.string();
        let exists = input.bit();
        let chat = input.bit();
        for (play_flags, viable_flags) in [
            (&mut back_flags, &mut backward_viable),
            (&mut forward_flags, &mut forward_viable),
        ] {
            let live = input.bit();
            let shown_elsewhere = input.bit();
            // Python precomputes probe facts from the same initial world.
            let play = call!(lane, playable(entry_set, set, exists, chat, live, shown_elsewhere));
            let viable = call!(lane, viable(entry_set, set, exists, chat, live));
            play_flags.push(play);
            viable_flags.push(viable);
            push(&mut flags, i64::from(play));
            push(&mut flags, i64::from(viable));
        }
    }

    let back = call!(lane, back_target(base, cursor, &back_flags));
    let forward = call!(lane, forward_target(base, cursor, &forward_flags));
    let append_ids = |ids: &[i64]| {
        let mut out = vec![back.to_string(), forward.to_string(), ids.len().to_string()];
        out.extend(ids.iter().map(ToString::to_string));
        out
    };
    let mut out = call!(lane, nav_ids(&from, &to); append_ids);
    out.extend(flags);

    let target = call!(lane, seek_clamp(target, base, n));
    let mut applied = 0;
    let mut focus = -1;
    let mut log = Vec::new();
    let mut candidates = Vec::new();
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    if target != cursor {
        let (sessions, viable) = if target < cursor {
            (&from, &backward_viable)
        } else {
            (&to, &forward_viable)
        };
        let mut group_wants = |wants: &[i64]| {
            for group in wants.chunk_by(|a, b| panes[*a as usize] == panes[*b as usize]) {
                candidates.extend(group.iter().rev().copied());
                let pane = panes[group[0] as usize].as_str();
                let choices = group.iter().map(|&pos| sessions[pos as usize].as_str()).collect();
                groups.push((pane, choices));
            }
        };
        call!(lane, collect_wants(&panes, viable, base, cursor, target); group_wants);
        let mut waiting: Vec<i64> = (0..groups.len() as i64).collect();
        let mut pos = 0;
        let mut kept = 0;
        let mut count = waiting.len() as i64;
        let mut done = count == 0;
        let mut steps = 0;
        while !done {
            steps += 1;
            assert!(steps <= groups.len() * (groups.len() + 1), "seek did not converge");
            let (pane, candidates) = &groups[waiting[pos as usize] as usize];
            let alive = occupancy.get(pane).is_some_and(|&(chat, _)| chat);
            let shown_flags: Vec<_> = if alive {
                candidates.iter().map(|session| shown(&occupancy, &elsewhere, pane, session)).collect()
            } else {
                Vec::new()
            };
            let selected;
            (selected, pos, kept, count, applied, focus, done) =
                call!(lane, apply_step(&mut waiting, pos, kept, count, applied, focus, alive, &shown_flags)
                      => pick, pos, kept, count, applied, focus, done);
            if selected >= 0 {
                let session = candidates[selected as usize];
                occupancy.get_mut(pane).unwrap().1 = session;
                if let Some(closed) = closing.get(pane) {
                    occupancy.remove(closed);
                }
                log.push(format!("{pane}:{session}"));
            }
        }
    }
    push(&mut out, candidates.len());
    out.extend(candidates.iter().map(ToString::to_string));
    push(&mut out, applied);
    push(&mut out, target);
    out.push(if focus < 0 { "-" } else { groups[focus as usize].0 }.to_owned());
    out.extend(log);
    out
}

fn run(lane: Lane, line: &str) -> String {
    let mut input = Input(line.split_whitespace());
    let out = match input.word() {
        "limits" => vec![call!(lane, limit()).to_string(), call!(lane, duplicate_ms()).to_string()],
        "duplicate" | "integer_clock" => {
            let (last_dir, last_origin, last_at) = (input.number(), input.number(), input.number());
            let (dir, origin, now) = (input.number(), input.number(), input.number());
            vec![i64::from(call!(lane, is_duplicate(last_dir, last_origin, last_at, dir, origin, now))).to_string()]
        }
        "record" => {
            let (from, to, replaying) = (input.string(), input.string(), input.bit());
            let (n, base, cursor) = (input.number(), input.number(), input.number());
            let (skip, keep, shift, base, cursor) =
                call!(lane, record(from, to, replaying, n, base, cursor) => skip, keep, shift, base, cursor);
            [i64::from(skip), keep, i64::from(shift), base, cursor].map(|x| x.to_string()).to_vec()
        }
        "world" => world(lane, &mut input),
        op => panic!("unknown operation {op}"),
    };
    assert!(input.0.next().is_none());
    out.join(" ")
}

#[cfg(pruv)]
fn time_cell(lane: Lane, cell: &str) -> f64 {
    let flags = vec![false; 50];
    let viable = vec![true; 50];
    let panes: Vec<_> = (0..50).map(|i| format!("p{}", i % 5)).collect();
    let from: Vec<_> = (0..50).map(|i| format!("s{i}")).collect();
    let to: Vec<_> = (1..=50).map(|i| format!("s{i}")).collect();
    let observe = |items: &[i64]| { black_box(items); };
    const RUNS: u32 = 5000;
    let start = Instant::now();
    for _ in 0..RUNS {
        match cell {
            "back_target" => { black_box(call!(lane, back_target(4, 54, black_box(&flags)))); }
            "forward_target" => { black_box(call!(lane, forward_target(4, 4, black_box(&flags)))); }
            "collect_wants" => { call!(lane, collect_wants(black_box(&panes), black_box(&viable), 4, 54, 4); observe); }
            "record" => {
                let (from, to, replaying, n, base, cursor) = black_box(("a", "b", false, 50, 4, 54));
                black_box(call!(lane, record(from, to, replaying, n, base, cursor)
                                => skip, keep, shift, base, cursor));
            }
            "nav_ids" => { call!(lane, nav_ids(black_box(&from), black_box(&to)); observe); }
            _ => unreachable!(),
        }
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(RUNS)
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    for cell in ["back_target", "forward_target", "collect_wants", "record", "nav_ids"] {
        for round in 0..rounds {
            let (hand, pruv) = if round % 2 == 0 {
                (time_cell(Lane::Hand, cell), time_cell(Lane::Pruv, cell))
            } else {
                let pruv = time_cell(Lane::Pruv, cell);
                (time_cell(Lane::Hand, cell), pruv)
            };
            println!("{cell} round {} hand {hand:.1} ns/op pruv {pruv:.1} ns/op", round + 1);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    let payload = std::fs::read_to_string(&args[2]).unwrap();
    for line in payload.lines() {
        print!("{}", run(Lane::Hand, line));
        #[cfg(pruv)]
        print!("|{}", run(Lane::Pruv, line));
        println!();
    }
}
