#![allow(dead_code)]
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn decode(word: &str) -> String {
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

const ENGINES: [&str; 10] =
    ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
const GROUPS: [&str; 7] = ["go", "chat", "pane", "view", "project", "settings", "help"];

fn list(items: &[usize]) -> String {
    if items.is_empty() {
        return "-".into();
    }
    items.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

/// One adapter per lane: calls the entries and prints the TypeScript spelling.
macro_rules! adapter {
    ($name:ident, $lib:ident) => {
        mod $name {
            use super::*;
            use super::$lib as lib;

            fn mode(word: &str) -> lib::Mode {
                if word == "1" { lib::Mode::Remote } else { lib::Mode::Local }
            }

            fn engine(e: lib::Engine) -> &'static str {
                use lib::Engine as E;
                match e {
                    E::Codex => "codex", E::Claude => "claude", E::Agy => "agy", E::Grok => "grok",
                    E::Opencode => "opencode", E::Kiro => "kiro", E::Qwen => "qwen", E::Gemini => "gemini",
                    E::Copilot => "copilot", E::Cursor => "cursor",
                }
            }

            fn group(g: lib::Group) -> &'static str {
                use lib::Group as G;
                GROUPS[match g {
                    G::Go => 0, G::Chat => 1, G::Pane => 2, G::View => 3, G::Project => 4, G::Settings => 5,
                    G::Help => 6,
                }]
            }

            fn phase(word: &str) -> lib::Phase {
                match word {
                    "receiving" => lib::Phase::Receiving,
                    "installing" => lib::Phase::Installing,
                    "checking" => lib::Phase::Checking,
                    "waiting" => lib::Phase::Waiting,
                    _ => panic!("unknown phase {word}"),
                }
            }

            pub fn case(line: &str) -> String {
                let w: Vec<_> = line.split_ascii_whitespace().collect();
                let index = || w[1].parse::<usize>().unwrap();
                let flag = |k: usize| w[k] == "1";
                match w[0] {
                    "T" => {
                        let i = index();
                        let id = lib::command_id(i);
                        let hex: String = id.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
                        let runs = match lib::command_runs(i) {
                            lib::Runs::Screen => "screen",
                            lib::Runs::Main => "main",
                        };
                        format!("{hex},{},{runs},{},{},{}", group(lib::command_group(i)),
                                u8::from(lib::command_web(i)), u8::from(lib::command_guest_hidden(i)),
                                lib::command_count())
                    }
                    "I" => lib::command_index(&decode(w[1])).map_or("undefined".into(), |i| i.to_string()),
                    "U" => u8::from(lib::command_usable(index(), flag(2), mode(w[3]))).to_string(),
                    "W" => u8::from(lib::needs_workspace(index())).to_string(),
                    "M" => list(&lib::menu_command_ids(mode(w[1]))),
                    "A" => list(&lib::usable_commands(flag(1), mode(w[2]))),
                    "E" => match lib::engine_name(&decode(w[1])) {
                        Some(lib::EngineName::Known(e)) => engine(e).into(),
                        Some(lib::EngineName::Empty) => "none".into(),
                        None => "undefined".into(),
                    },
                    "O" => match lib::origin(&decode(w[1])) {
                        lib::Origin::Engine(e) => engine(e).into(),
                        lib::Origin::Lair => "lair".into(),
                        lib::Origin::Verbatim => "verbatim".into(),
                    },
                    "B" => {
                        let install = (w[1] != "-")
                            .then(|| lib::Install { update: flag(1), phase: phase(w[2]) });
                        u8::from(lib::install_busy(install)).to_string()
                    }
                    "L" => match lib::login_label(&decode(w[1]), flag(2)) {
                        lib::LoginLabel::Alias => "alias".into(),
                        lib::LoginLabel::Local => "local".into(),
                        lib::LoginLabel::Remote => "remote".into(),
                    },
                    op => panic!("unknown case {op}"),
                }
            }

            /// Prints `perf <cell> <median ns per call batch> <allocations> <peak heap bytes>`.
            pub fn perf(rounds: usize) {
                let names = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini",
                             "copilot", "cursor", "none", "lair", "toString", "Codex", "codex\0", ""];
                let ids: Vec<String> = (0..lib::command_count()).map(|i| hand::command_id(i)).collect();
                let modes = |k: usize| {
                    black_box((k % 2 != 0, if k % 4 >= 2 { lib::Mode::Remote } else { lib::Mode::Local }))
                };
                let cell = |name: &str, sweeps: usize, f: &dyn Fn(usize) -> usize| {
                    let mut times = Vec::new();
                    let (mut allocs, mut peak) = (0, 0);
                    for _ in 0..rounds {
                        let before = ALLOCS.load(Ordering::Relaxed);
                        let live = LIVE.load(Ordering::Relaxed);
                        PEAK.store(live, Ordering::Relaxed);
                        let start = Instant::now();
                        let mut sum = 0;
                        for k in 0..sweeps {
                            sum += black_box(f(k));
                        }
                        times.push(start.elapsed().as_nanos());
                        black_box(sum);
                        allocs = ALLOCS.load(Ordering::Relaxed) - before;
                        peak = PEAK.load(Ordering::Relaxed) - live;
                    }
                    times.sort_unstable();
                    println!("perf {name} {} {allocs} {peak}", times[rounds / 2]);
                };
                for (size, sweeps) in [("M", 16), ("L", 256)] {
                    cell(&format!("usable_commands_{size}"), sweeps, &|k| {
                        let (web, mode) = modes(k);
                        lib::usable_commands(web, mode).iter().map(|i| i + 1).sum()
                    });
                    cell(&format!("needs_workspace_{size}"), sweeps, &|_| {
                        (0..180).map(|i| usize::from(lib::needs_workspace(black_box(i)))).sum()
                    });
                    cell(&format!("command_usable_{size}"), sweeps, &|k| {
                        let (web, mode) = modes(k);
                        (0..180).map(|i| usize::from(lib::command_usable(black_box(i), web, mode))).sum()
                    });
                    cell(&format!("origin_{size}"), sweeps, &|_| {
                        (0..180).map(|i| match lib::origin(black_box(names[i % names.len()])) {
                            lib::Origin::Engine(e) => e as usize + 1,
                            lib::Origin::Lair => 11,
                            lib::Origin::Verbatim => 0,
                        }).sum()
                    });
                    cell(&format!("command_index_{size}"), sweeps, &|_| {
                        ids.iter().map(|id| lib::command_index(black_box(id)).unwrap_or(0)).sum()
                    });
                }
            }
        }
    };
}

adapter!(on_hand, hand);
#[cfg(pruv)]
adapter!(on_pruv, sol);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        let rounds = args[3].parse().unwrap();
        if args[2] == "hand" { on_hand::perf(rounds) } else { on_pruv::perf(rounds) }
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = on_hand::case(line);
        #[cfg(pruv)]
        println!("{hand}|{}", on_pruv::case(line));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
