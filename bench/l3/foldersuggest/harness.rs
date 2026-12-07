#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Case packets use decimal facts and hex UTF-8. The dash encodes an empty string.
type Fields<'a> = std::str::SplitWhitespace<'a>;

fn number<T: std::str::FromStr>(fields: &mut Fields<'_>) -> T {
    fields.next().unwrap().parse().ok().unwrap()
}

fn text(fields: &mut Fields<'_>) -> String {
    let token = fields.next().unwrap();
    if token == "-" {
        return String::new();
    }
    assert_eq!(token.len() % 2, 0);
    String::from_utf8((0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn strings(fields: &mut Fields<'_>) -> Vec<String> {
    (0..number(fields)).map(|_| text(fields)).collect()
}

fn hex(text: &str) -> String {
    if text.is_empty() {
        return "-".into();
    }
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}


#[cfg(not(pruv_llvm))]
type SolVec<T> = Vec<T>;
#[cfg(pruv_llvm)]
type SolVec<T> = sol::pruv_owned::PruvOwned<T>;

#[cfg(not(pruv_llvm))]
use sol as elements;
#[cfg(pruv_llvm)]
use sol::pruv_elements as elements;

#[cfg(not(pruv_llvm))]
fn sol_text(value: &str) -> String {
    value.to_owned()
}

#[cfg(pruv_llvm)]
fn sol_text(value: &str) -> SolVec<u8> {
    SolVec::from_str(value)
}

fn sol_rows(rows: &[hand::SuggestRow]) -> SolVec<elements::SuggestRow> {
    let mut input = SolVec::with_capacity(rows.len());
    for row in rows {
        #[cfg(not(pruv_llvm))]
        let stamp = row.stamp;
        #[cfg(pruv_llvm)]
        let stamp = match row.stamp {
            Some(ms) => elements::PruvOption::Some(ms),
            None => elements::PruvOption::None,
        };
        input.push(elements::SuggestRow { folder: sol_text(&row.folder), stamp });
    }
    input
}

fn joined(rows: &[hand::SuggestRow], folders: &[String]) -> Vec<hand::SuggestRow> {
    let mut all: Vec<hand::SuggestRow> = rows.iter()
        .map(|r| hand::SuggestRow { folder: r.folder.clone(), stamp: r.stamp }).collect();
    all.extend(folders.iter().map(|f| hand::SuggestRow { folder: f.clone(), stamp: None }));
    all
}

fn sol_keys(rows: &[hand::KeyRow]) -> SolVec<elements::KeyRow> {
    let mut input = SolVec::with_capacity(rows.len());
    for row in rows {
        input.push(elements::KeyRow {
            key: sol_text(&row.key),
            on: row.on,
            error: row.error,
        });
    }
    input
}

#[cfg(not(pruv_llvm))]
fn output(value: String) -> String {
    value
}

#[cfg(pruv_llvm)]
fn output(value: SolVec<u8>) -> String {
    value.into_string().unwrap()
}

fn indices(values: impl Iterator<Item = u32>) -> String {
    values.map(|i| i.to_string()).collect::<Vec<_>>().join(",")
}

fn check(line: &str) -> (String, String) {
    let mut fields = line.split_whitespace();
    let op = fields.next().unwrap();
    let result = match op {
        "base_name" => {
            let path = text(&mut fields);
            (hex(&hand::base_name(&path)), hex(&output(sol::base_name(&path))))
        }
        "norm_key" => {
            let path = text(&mut fields);
            (hex(&hand::norm_key(&path)), hex(&output(sol::norm_key(&path))))
        }
        "merge_suggestions" => {
            let max = number(&mut fields);
            let rows = (0..number::<usize>(&mut fields)).map(|_| {
                let folder = text(&mut fields);
                let token = fields.next().unwrap();
                let stamp = (token != "-").then(|| token.parse().unwrap());
                hand::SuggestRow { folder, stamp }
            }).collect();
            let folders = strings(&mut fields);
            let h = hand::merge_suggestions(&rows, &folders, max);
            let p = sol::merge_suggestions(&sol_rows(&joined(&rows, &folders)), rows.len() as u32, max);
            (indices(h.iter().map(|r| r.index)), indices(p.as_slice().iter().map(|r| r.index)))
        }
        "visible_rows" => {
            let folders = strings(&mut fields);
            let registered = strings(&mut fields);
            let h = hand::visible_rows(&folders, &registered);
            let p = sol::visible_rows(&folders, &registered);
            (indices(h.iter().map(|r| r.index)), indices(p.as_slice().iter().map(|r| r.index)))
        }
        "suggest_key" => {
            let rows = (0..number::<usize>(&mut fields)).map(|_| hand::KeyRow {
                key: text(&mut fields),
                on: number::<u8>(&mut fields) == 1,
                error: number::<u8>(&mut fields) == 1,
            }).collect();
            (hex(&hand::suggest_key(&rows)), hex(&output(sol::suggest_key(&sol_keys(&rows)))))
        }
        _ => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}


fn index_weight(values: impl Iterator<Item = u32>) -> u64 {
    values.fold(0u64, |acc, index| acc.wrapping_mul(31).wrapping_add(u64::from(index) + 1))
}

fn path_of(i: usize) -> String {
    if i % 2 == 0 { format!("C:\\Work\\Project{i}\\") } else { format!("/Work/Project{i}/") }
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    let is_hand = lane == "hand";
    match cell {
        "base_name" => {
            let paths = ["/", "/", "a", "/A/b/", "C:\\A\\B\\", "//srv/Share///"];
            measure(rounds, 1_000_000, |i| {
                let path = paths[i % paths.len()];
                (if is_hand { hand::base_name(path).len() } else { sol::base_name(path).len() }) as u64
            });
        }
        "norm_key" => {
            let paths: Vec<_> = (1..=260).map(|n| {
                let (prefix, sep) = if n % 2 == 0 && n >= 4 { ("C:\\", '\\') } else { ("", '/') };
                let middle: String = (0..n - prefix.len() - 1)
                    .map(|i| if i % 17 == 0 { sep } else { char::from(b'A' + (i % 26) as u8) })
                    .collect();
                format!("{prefix}{middle}{sep}")
            }).collect();
            measure(rounds, 100_000, |i| {
                let path = &paths[i % paths.len()];
                (if is_hand { hand::norm_key(path).len() } else { sol::norm_key(path).len() }) as u64
            });
        }
        "merge_suggestions" => {
            let inputs: Vec<_> = (0usize..=400).map(|n| {
                let f = (n * 137) % 401;
                let unique = (n + f).div_ceil(3) * 2;
                let rows: Vec<_> = (0..n).map(|i| hand::SuggestRow {
                    folder: path_of(i % unique),
                    stamp: (i % 4 != 0).then_some((i % 23) as i64 - 11),
                }).collect();
                let folders: Vec<_> = (0..f).map(|i| path_of((n + i) % unique)).collect();
                (rows, folders)
            }).collect();
            if is_hand {
                measure(rounds, 2_000, |i| {
                    let (rows, folders) = &inputs[i % inputs.len()];
                    index_weight(hand::merge_suggestions(rows, folders, 10).iter().map(|r| r.index))
                });
            } else {
                let inputs: Vec<_> = inputs.into_iter().map(|(rows, folders)| (sol_rows(&joined(&rows, &folders)), rows.len() as u32)).collect();
                measure(rounds, 2_000, |i| {
                    let (all, split) = &inputs[i % inputs.len()];
                    index_weight(sol::merge_suggestions(all, *split, 10).as_slice().iter().map(|r| r.index))
                });
            }
        }
        "visible_rows" => {
            let folders: Vec<_> = (0..=16).map(|n| (0..n).map(path_of).collect()).collect();
            let registered = (0..16).step_by(3).map(path_of).collect();
            measure(rounds, 100_000, |i| {
                let paths = &folders[i % folders.len()];
                if is_hand {
                    index_weight(hand::visible_rows(paths, &registered).iter().map(|r| r.index))
                } else {
                    index_weight(sol::visible_rows(paths, &registered).as_slice().iter().map(|r| r.index))
                }
            });
        }
        "suggest_key" => {
            let inputs: Vec<_> = (0..=6).map(|n| (0..n).map(|i| hand::KeyRow {
                key: format!("p:{i},k"),
                on: i % 2 == 0,
                error: i % 3 == 0,
            }).collect::<Vec<_>>()).collect();
            if is_hand {
                measure(rounds, 100_000, |i| hand::suggest_key(&inputs[i % inputs.len()]).len() as u64);
            } else {
                let inputs: Vec<_> = inputs.iter().map(|rows| sol_keys(rows)).collect();
                measure(rounds, 100_000, |i| sol::suggest_key(&inputs[i % inputs.len()]).len() as u64);
            }
        }
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
