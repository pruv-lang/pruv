#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn token(path: Option<&str>) -> String {
    let Some(path) = path else { return "-".into() };
    let mut result = String::from("x");
    for b in path.bytes() {
        write!(result, "{b:02x}").unwrap();
    }
    result
}

fn unhex(s: &str) -> String {
    let s = s.strip_prefix('x').unwrap();
    assert_eq!(s.len() % 2, 0);
    let bytes = (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(w: &mut std::str::SplitWhitespace<'_>) -> bool {
    match w.next().unwrap() {
        "0" => false,
        "1" => true,
        other => panic!("invalid flag {other}"),
    }
}

struct Facts {
    path: String,
    resolved: String,
    has_real: bool,
    real_is_file: bool,
    is_link: bool,
    script: bool,
    run: bool,
    is_file: bool,
}

impl Facts {
    fn read(w: &mut std::str::SplitWhitespace<'_>) -> Self {
        Self {
            path: unhex(w.next().unwrap()),
            resolved: unhex(w.next().unwrap()),
            has_real: flag(w),
            real_is_file: flag(w),
            is_link: flag(w),
            script: flag(w),
            run: flag(w),
            is_file: flag(w),
        }
    }

    fn real(&self, code: i64) -> Option<&str> {
        match code {
            4 | 5 => Some(&self.resolved),
            6 => Some(&self.path),
            _ => None,
        }
    }
}

fn list(w: &mut std::str::SplitWhitespace<'_>) -> Option<Vec<Facts>> {
    let count: i64 = w.next().unwrap().parse().unwrap();
    if count < 0 {
        return None;
    }
    Some((0..count).map(|_| Facts::read(w)).collect())
}

fn result(code: i64, binary: Option<&str>, root: Option<&str>, log: &str) -> String {
    format!("{} {} {}{}", code, token(binary), token(root), log)
}

fn log_verdict(log: &mut String, f: &Facts, code: i64) {
    write!(log, " {} {}", token(Some(&f.path)), if code == 6 { 5 } else { code }).unwrap();
}

fn measure(lane: &str, cell: &str, n: usize, rounds: usize, mut call: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let mut allocs = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let start = Instant::now();
        let before = ALLOCS.load(Relaxed);
        call();
        let count = ALLOCS.load(Relaxed) - before;
        times.push(start.elapsed().as_nanos());
        allocs.push(count);
    }
    times.sort_unstable();
    println!(
        "{{\"label\":\"smoke\",\"lane\":\"{lane}\",\"cell\":\"{cell}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{:?}}}",
        times[rounds / 2], allocs,
    );
}

macro_rules! lane {
    ($case:ident, $perf:ident, $port:ident) => {
        fn $case(line: &str) -> String {
            let mut w = line.split_whitespace();
            let kind = w.next().unwrap();
            if kind == "A" {
                let r = $port::choice_attempt(flag(&mut w), flag(&mut w), flag(&mut w));
                return format!("{} {} {}", u8::from(r.ok), u8::from(r.retry), r.error_code);
            }
            let win = flag(&mut w);
            if kind == "E" {
                let path = unhex(w.next().unwrap());
                let span = $port::extname_span(&path, win);
                return format!("{} {}", span.lo, span.hi);
            }
            let acp = flag(&mut w);
            let candidate = Facts::read(&mut w);
            let classify = |f: &Facts| $port::classify(
                &f.resolved, win, f.has_real, f.real_is_file, f.is_link, f.script, f.run,
            );
            let native_verdict = |f: &Facts| $port::native_verdict(
                &f.path, &f.resolved, win, acp, f.is_file, f.has_real, f.real_is_file,
                f.is_link, f.script, f.run,
            );
            if kind == "C" || kind == "N" {
                let v = if kind == "C" { classify(&candidate) } else { native_verdict(&candidate) };
                return format!("{v} {}", token(candidate.real(v)));
            }
            assert_eq!(kind, "S");
            let has_root = flag(&mut w);
            let launcher = list(&mut w);
            let npm = list(&mut w);
            let root = has_root.then_some("package-root");
            let mut log = String::new();
            let (mut stage, mut index, mut count, mut verdict, mut first) = (0, 0, 0, 0, 0);
            let mut budget = 5 + launcher.as_ref().map_or(0, Vec::len) + npm.as_ref().map_or(0, Vec::len);
            loop {
                budget = budget.checked_sub(1).expect("staged search failed to terminate");
                let step = $port::chosen_step(
                    stage, index, count, &candidate.path, win, acp, candidate.is_file,
                    launcher.is_some(), npm.is_some(), has_root, verdict, first,
                );
                index = step.index;
                match step.action {
                    0 => {
                        log_verdict(&mut log, &candidate, step.code);
                        let binary = if candidate.has_real { &candidate.resolved } else { &candidate.path };
                        return result(step.code, Some(binary), None, &log);
                    }
                    1 => {
                        verdict = classify(&candidate);
                        first = verdict;
                        log_verdict(&mut log, &candidate, verdict);
                        stage = 1;
                    }
                    2 => return result(step.code, candidate.real(verdict), None, &log),
                    3 => {
                        count = launcher.as_ref().unwrap().len() as i64;
                        stage = 2;
                    }
                    4 | 7 => {
                        let (items, next) = if step.action == 4 { (&launcher, 3) } else { (&npm, 6) };
                        let f = &items.as_ref().unwrap()[index as usize];
                        verdict = native_verdict(f);
                        log_verdict(&mut log, f, verdict);
                        stage = next;
                    }
                    5 => stage = 4,
                    6 => {
                        count = npm.as_ref().unwrap().len() as i64;
                        stage = 5;
                    }
                    8 => return result(step.code, launcher.as_ref().unwrap()[index as usize].real(verdict), None, &log),
                    9 => return result(step.code, npm.as_ref().unwrap()[index as usize].real(verdict), root, &log),
                    10 => return result(step.code, None, None, &log),
                    a => panic!("invalid action {a}"),
                }
            }
        }

        fn $perf(lane: &str, rounds: usize, medium: usize, long: usize) {
            let paths = ["C:\\a\\engine.EXE\\", "C:\\a\\engine.CMD", "/root/bin/engine", "C:..", "한글.💡"];
            measure(lane, "classify/M", medium, rounds, || {
                for i in 0..medium {
                    black_box($port::classify(black_box(paths[i % paths.len()]), true, true, true, false, false, true));
                }
            });
            measure(lane, "chosen_step/tiny", medium, rounds, || {
                for i in 0..medium {
                    black_box($port::chosen_step(black_box(3), 0, 2, "engine.cmd",
                        true, false, false, true, true, true, black_box(if i % 2 == 0 { 5 } else { 0 }), 3));
                }
            });
            let long_paths = [format!("C:\\{}{}", "a".repeat(long), ".exe"), "/".repeat(long)];
            measure(lane, "extname_span/L", long, rounds, || {
                for path in &long_paths {
                    black_box($port::extname_span(black_box(path.as_str()), true));
                }
            });
        }
    };
}
lane!(case_hand, perf_hand, hand);
#[cfg(not(hand_only))]
lane!(case_pruv, perf_pruv, sol);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let hand = case_hand(line);
                #[cfg(hand_only)]
                println!("{hand}");
                #[cfg(not(hand_only))]
                println!("{hand}|{}", case_pruv(line));
            }
        }
        "perf" => {
            let rounds = args[2].parse().unwrap();
            let medium = args[3].parse().unwrap();
            let long = args[4].parse().unwrap();
            perf_hand("hand", rounds, medium, long);
            #[cfg(not(hand_only))]
            perf_pruv("pruv", rounds, medium, long);
        }
        mode => panic!("invalid mode {mode}"),
    }
}
