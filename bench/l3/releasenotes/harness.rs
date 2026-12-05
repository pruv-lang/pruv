#[path = "hand/releasenotes.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn names(word: &str) -> Vec<String> {
    let items = word.strip_prefix('v').unwrap();
    if items.is_empty() { Vec::new() } else { items.split(',').map(unhex).collect() }
}

fn csv(items: impl IntoIterator<Item = i64>) -> String {
    items.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

fn measure(iterations: usize, mut run: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let allocations = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(black_box(run()));
    }
    let ns = start.elapsed().as_nanos() as f64 / iterations as f64;
    let allocs = (ALLOCS.load(Ordering::Relaxed) - allocations) as f64 / iterations as f64;
    println!("{ns} {allocs} {checksum}");
}

trait TextBytes {
    fn text_bytes(&self) -> &[u8];
}

impl TextBytes for String {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl TextBytes for solution::pruv_owned::PruvOwned<u8> {
    fn text_bytes(&self) -> &[u8] { self.as_slice() }
}

fn hex(text: &[u8]) -> String {
    text.iter().map(|b| format!("{b:02x}")).collect()
}

fn kinds(word: &str) -> Vec<i64> {
    names(word).iter().map(|value| value.parse().unwrap()).collect()
}

macro_rules! case {
    ($lane:ident, $input:expr) => {{
        let words: Vec<_> = $input.split_whitespace().collect();
        let flag = |i: usize| words[i] == "1";
        let text = |i: usize| unhex(words[i]);
        match words[0] {
            "S" => csv($lane::sorted_items(&kinds(words[1])).as_slice().iter().copied()),
            "T" => hex($lane::plain_text(&text(1), &text(2), &kinds(words[3]),
                &names(words[4]), &names(words[5]), flag(6), &names(words[7])).text_bytes()),
            "P" => {
                let result = $lane::parse_version(&text(1));
                csv([result.ok as i64, result.dot1 as i64, result.dot2 as i64])
            }
            "C" => $lane::compare_versions(&text(1), &text(2)).to_string(),
            "H" => csv($lane::history_plan(&names(words[1]), flag(2), flag(3), &text(4),
                flag(5), &text(6), flag(7), &text(8)).as_slice().iter().copied()),
            "D" => $lane::date_end(&text(1)).to_string(),
            entry => panic!("unknown entry {entry}"),
        }
    }};
}

fn checksum(items: impl IntoIterator<Item = u64>) -> u64 {
    items.into_iter().fold(0u64, |sum, item| sum.wrapping_mul(31).wrapping_add(item))
}

macro_rules! time_lane {
    ($lane:ident, $cell:expr, $iterations:expr) => {
        match $cell {
            "history-M" => {
                let versions: Vec<String> = (0..256).map(|i| format!("1.{i}.0")).collect();
                measure($iterations, || {
                    let out = $lane::history_plan(black_box(&versions), true, true, "1.128.0",
                        true, "1.128.0", true, "1.256.0");
                    checksum(black_box(out.as_slice()).iter().map(|&item| item as u64))
                });
            }
            "plain-M" => {
                let kinds = (0..128).map(|i| i % 4).collect::<Vec<_>>();
                let ko = vec![String::from(" 소식 "); kinds.len()];
                let en = vec![String::from("\tRelease notes\u{feff}"); kinds.len()];
                let names = ["Notice", "New", "Improved", "Fixed"].map(String::from).to_vec();
                measure($iterations, || {
                    let out = $lane::plain_text("1.2.3", "2026-12-06", black_box(&kinds),
                        black_box(&ko), black_box(&en), true, black_box(&names));
                    checksum(black_box(out.text_bytes()).iter().map(|&byte| byte as u64))
                });
            }
            "sorted-L" => {
                let kinds = (0..8192).map(|i| i % 5).collect::<Vec<_>>();
                measure($iterations, || {
                    let out = $lane::sorted_items(black_box(&kinds));
                    checksum(black_box(out.as_slice()).iter().map(|&item| item as u64))
                });
            }
            entry => panic!("unknown performance cell {entry}"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lane = args[1].as_str();
    if let Some(cell) = args.get(2) {
        let iterations = args[3].parse().unwrap();
        match lane {
            "hand" => time_lane!(hand, cell.as_str(), iterations),
            #[cfg(not(hand_only))]
            "pruv" => time_lane!(solution, cell.as_str(), iterations),
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let result = match lane {
            "hand" => case!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => case!(solution, line),
            _ => panic!("unknown lane {lane}"),
        };
        println!("{result}");
    }
}
