#![allow(dead_code)]
// LMAP-GQ host loop. Both compiler back ends use the same case and perf drivers.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;
fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

trait Codes {
    fn codes(&self) -> &[i64];
}
impl Codes for Vec<i64> {
    fn codes(&self) -> &[i64] { self }
}
@OUTIMPL@

fn text(word: &str) -> String {
    if word == "-" { String::new() } else { unhex(word) }
}
fn num(word: &str) -> i64 { word.parse().unwrap() }

struct File {
    name: String,
    size: i64,
    copy: i64,
}

#[derive(Default)]
struct Fit {
    delivered: Vec<usize>,
    unsent: Vec<usize>,
    copies: Vec<String>,
    calls: Vec<usize>,
}

impl Fit {
    fn encode(&self) -> String {
        fn list(items: &[impl ToString]) -> String {
            if items.is_empty() {
                "-".into()
            } else {
                items.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
            }
        }
        format!("{}|{}|{}|{}", list(&self.delivered), list(&self.unsent), list(&self.copies), list(&self.calls))
    }
}

// Each expansion drives the same host loop, with the chosen lane's decisions.
macro_rules! fit {
    ($m:ident, $engine:expr, $files:expr, $has_shrinker:expr) => {{
        let (engine, files, has_shrinker): (i64, &[File], bool) = ($engine, $files, $has_shrinker);
        let mut fit = Fit::default();
        if $m::has_limit(engine) {
            let images: Vec<_> = files.iter().enumerate()
                .filter(|(_, file)| $m::takes_image(engine, &file.name))
                .collect();
            let mut sizes: Vec<_> = images.iter().map(|(_, file)| file.size).collect();
            let shrinkable: Vec<_> = images.iter()
                .map(|(_, file)| $m::shrinkable_name(engine, &file.name, has_shrinker))
                .collect();
            let mut tried = vec![false; images.len()];
            let mut copies = vec![None; images.len()];
            let mut reduce = |i: usize, sizes: &mut [i64], tried: &mut [bool]| {
                assert!(shrinkable[i] && !tried[i]);
                tried[i] = true;
                let (id, file) = images[i];
                fit.calls.push(id);
                let old = sizes[i];
                sizes[i] = $m::reduced_size(old, file.copy >= 0, file.copy);
                if sizes[i] != old {
                    copies[i] = Some(sizes[i]);
                }
            };
            for &i in $m::first_pass(engine, &sizes, &shrinkable).codes() {
                reduce(i as usize, &mut sizes, &mut tried);
            }
            loop {
                let next = $m::next_shrink(engine, &sizes, &tried, &shrinkable);
                if next == -1 { break; }
                reduce(next as usize, &mut sizes, &mut tried);
            }
            let flags = $m::admit(engine, &sizes);
            assert_eq!(flags.codes().len(), images.len());
            let mut total = 0;
            for (i, &flag) in flags.codes().iter().enumerate() {
                let id = images[i].0;
                match flag {
                    0 => fit.unsent.push(id),
                    1 => {
                        assert!(sizes[i] <= $m::max_bytes(engine));
                        total += sizes[i];
                        fit.delivered.push(id);
                        if let Some(size) = copies[i] {
                            fit.copies.push(format!("{id}:{size}"));
                        }
                    }
                    _ => panic!("bad admission flag {flag}"),
                }
            }
            let cap_total = $m::max_total(engine);
            let cap_count = $m::max_count(engine);
            assert!(cap_total < 0 || total <= cap_total);
            assert!(cap_count < 0 || fit.delivered.len() as i64 <= cap_count);
        }
        fit
    }};
}

macro_rules! turn {
    ($m:ident, $engine:ident, $files:ident, $run_as:ident, $activity:ident) => {{
        if !$m::turn_gate($run_as, $engine)
            || !$files.iter().any(|file| $m::takes_image($engine, &file.name))
        {
            "none".to_owned()
        } else {
            let mut fit = fit!($m, $engine, &$files, true);
            if !$m::sure_vision($engine) {
                fit.delivered.clear();
            }
            let note = $m::note_code(fit.unsent.len() as i64, $activity);
            format!("{}|{note}", fit.encode())
        }
    }};
}

fn case(line: &str) -> String {
    let words: Vec<_> = line.split(' ').collect();
    if words[0] == "N" {
        let (unsent, activity) = (num(words[1]), num(words[2]));
        return format!("{}\t{}", hand::note_code(unsent, activity), sol::note_code(unsent, activity));
    }
    let engine = num(words[1]);
    let (header, n) = match words[0] {
        "F" => (4, num(words[3]) as usize),
        "T" => (5, num(words[4]) as usize),
        _ => panic!("bad case {line}"),
    };
    assert_eq!(words.len(), header + n * 3);
    let files: Vec<_> = words[header..].chunks_exact(3).map(|fields| File {
        name: text(fields[0]),
        size: num(fields[1]),
        copy: num(fields[2]),
    }).collect();
    if words[0] == "F" {
        let shrink = words[2] == "1";
        format!("{}\t{}", fit!(hand, engine, &files, shrink).encode(), fit!(sol, engine, &files, shrink).encode())
    } else {
        let run_as = words[2] == "1";
        let activity = num(words[3]);
        format!("{}\t{}", turn!(hand, engine, files, run_as, activity), turn!(sol, engine, files, run_as, activity))
    }
}

macro_rules! perf_lane {
    ($m:ident, $cell:expr) => {{
        let mut sizes = vec![3_600_000; 10_000];
        let mut tried = vec![false; sizes.len()];
        let shrinkable = vec![true; sizes.len()];
        let cell = $cell.to_owned();
        move || -> i64 {
            if cell == "M" {
                let sample = [3_700_000, 1, 2, 3, 3_699_999, 4, 3_700_001, 6, 3_500_000, 10];
                (0..1_000_000).map(|_| {
                    $m::admit(black_box(1), black_box(&sample)).codes().iter().sum::<i64>()
                }).sum()
            } else {
                sizes.fill(3_600_000);
                tried.fill(false);
                let (sizes, tried, shrinkable) = black_box((&mut sizes, &mut tried, &shrinkable));
                let mut check = 0;
                loop {
                    let next = $m::next_shrink(1, sizes, tried, shrinkable);
                    if next == -1 { break; }
                    let i = next as usize;
                    assert!(!tried[i]);
                    tried[i] = true;
                    sizes[i] = $m::reduced_size(sizes[i], true, sizes[i] / 2);
                    check += next + 1;
                }
                check
            }
        }
    }};
}

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0 && matches!(cell, "M" | "L"));
    let mut hand = perf_lane!(hand, cell);
    let mut pruv = perf_lane!(sol, cell);
    let mut lanes: [&mut dyn FnMut() -> i64; 2] = [&mut hand, &mut pruv];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0; 2];
    let mut checks = [0; 2];
    for lane in &mut lanes { black_box(lane()); }
    for r in 0..rounds {
        for offset in 0..2 {
            let lane = (r + offset) % 2;
            let alloc_start = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            checks[lane] = black_box(lanes[lane]());
            times[lane].push(start.elapsed().as_nanos());
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - alloc_start;
        }
    }
    let name = if cell == "M" { "admit" } else { "next_shrink" };
    for (i, lane) in ["hand", "pruv"].iter().enumerate() {
        let elapsed = median(std::mem::take(&mut times[i]));
        let alloc = allocs[i] / rounds as u64;
        let check = checks[i];
        println!("{{\"lane\":\"{name}_{lane}\",\"n\":\"{cell}\",\"median_ns\":{elapsed},\"allocs_per_round\":{alloc},\"check\":{check}}}");
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
