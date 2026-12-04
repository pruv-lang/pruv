#![allow(dead_code, unused_imports)]
// LMAP-AD harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Text arrives as hex of UTF-16 code units (4 hex digits
// per unit); `str` pieces get valid Unicode only (README "Boundary decoding"), `[u16]` pieces get the units as is.
// String results go out as hex of their UTF-16 units, as the judge prints them.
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
}
#[global_allocator]
static A: Counting = Counting;

fn units(s: &str) -> Vec<u16> {
    (0..s.len() / 4).map(|i| u16::from_str_radix(&s[4 * i..4 * i + 4], 16).unwrap()).collect()
}
fn text(s: &str) -> String { String::from_utf16(&units(s)).unwrap() }
fn hex(s: &str) -> String { s.encode_utf16().map(|u| format!("{u:04x}")).collect() }
// An owned Pruv string result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl, as bench/l3/paths).
trait Out { fn text(self) -> String; }
impl Out for String { fn text(self) -> String { self } }
@OUTIMPL@
fn hexo(o: impl Out) -> String { hex(&o.text()) }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let a = |i: usize| if w.len() > i { w[i] } else { "" };
    let num = |i: usize| a(i).parse::<i64>().unwrap();
    match w[0] {
        "P" => { let s = text(a(1)); format!("{}|{}", hand::entry_path_valid(&s), sol::entry_path_valid(&s)) }
        "L" => {
            let (win, d, t) = (a(1) == "1", text(a(2)), text(a(3)));
            format!("{}|{}", hand::link_inside(&d, &t, win), sol::link_inside(&d, &t, win))
        }
        "B" => { let s = text(a(1)); format!("{}|{}", hand::bad_windows_name(&s), sol::bad_windows_name(&s)) }
        "R" => {
            let (p, s) = (num(1), text(a(2)));
            format!("{}|{}", hex(&hand::safe_root_name(&s, p)), hexo(sol::safe_root_name(&s, p)))
        }
        "N" => { let s = text(a(1)); format!("{}|{}", hex(&hand::safe_computer_name(&s)), hexo(sol::safe_computer_name(&s))) }
        // T d <hex>: the default max (48) through the `_default_test` driver; T <max> <hex> otherwise.
        "T" => {
            let s = text(a(2));
            if a(1) == "d" {
                format!("{}|{}", hex(&hand::cut_title(&s, hand::TITLE_MAX)), hexo(sol::cut_title_default_test(&s)))
            } else {
                let m = num(1);
                format!("{}|{}", hex(&hand::cut_title(&s, m)), hexo(sol::cut_title(&s, m)))
            }
        }
        "A" => { let (o, u) = (num(1), units(a(2))); format!("{}|{}", hand::align_offset(&u, o), sol::align_offset(&u, o)) }
        "C" => { let (n, u) = (num(1), units(a(2))); format!("{}|{}", hand::clip_chars_len_test(&u, n), sol::clip_chars_len_test(&u, n)) }
        "K" => { let c = num(1); format!("{}|{}", hex(&hand::col_letters(c)), hexo(sol::col_letters(c))) }
        "V" => { let s = text(a(1)); format!("{}|{}", hex(&hand::csv_name(&s)), hexo(sol::csv_name(&s))) }
        "U" => { let u = units(a(1)); format!("{}|{}", hand::utf8_byte_length(&u), sol::utf8_byte_length(&u)) }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf inputs: entry paths, root / computer names, titles with mixed white space, column numbers.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const NAMES: [&str; 10] = ["docs/a/b.txt", "Project Files", "사진 모음/2026", "a/../b", "CON.txt", "report. ", "x/./y",
    "very long folder name with spaces and dots.v2.final", "a<b>:c", "MacBook Pro (2)..local"];
const TITLES: [&str; 4] = ["Fix the  transfer\tname check when the folder has a trailing dot and spaces  ",
    "한글 제목과 😀 이모지가 섞인 아주 긴 요청 제목이 여기 들어갑니다 그리고 더 길게",
    "short", "averyveryverylongwordwithoutanyspacesatallthatneedsahardcutsomewhere"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let names: Vec<&str> = (0..n).map(|_| NAMES[pick(&mut s, NAMES.len())]).collect();
    let titles: Vec<&str> = (0..n).map(|_| TITLES[pick(&mut s, TITLES.len())]).collect();
    let lanes: [(&str, &dyn Fn() -> u64); 8] = [
        ("path_hand", &|| names.iter().map(|x| hand::entry_path_valid(black_box(x)) as u64 + hand::link_inside("a/b", black_box(x), true) as u64).sum()),
        ("path_pruv", &|| names.iter().map(|x| sol::entry_path_valid(black_box(x)) as u64 + sol::link_inside("a/b", black_box(x), true) as u64).sum()),
        ("names_hand", &|| names.iter().map(|x| (hand::safe_root_name(black_box(x), 1).len() + hand::safe_computer_name(black_box(x)).len()) as u64).sum()),
        ("names_pruv", &|| names.iter().map(|x| (sol::safe_root_name(black_box(x), 1).len() + sol::safe_computer_name(black_box(x)).len()) as u64).sum()),
        ("title_hand", &|| titles.iter().map(|x| hand::cut_title(black_box(x), 48).len() as u64).sum()),
        ("title_pruv", &|| titles.iter().map(|x| sol::cut_title(black_box(x), 48).len() as u64).sum()),
        ("cols_hand", &|| (1..=n as i64).map(|i| hand::col_letters(black_box(i)).len() as u64).sum()),
        ("cols_pruv", &|| (1..=n as i64).map(|i| sol::col_letters(black_box(i)).len() as u64).sum()),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
