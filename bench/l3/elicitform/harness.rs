#![allow(dead_code, unused_imports)]
// LMAP-AQ harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <m> <l>` times both lanes.
// @SOL@ is the compiled Pruv module, @HAND@ the hand Rust. Text arrives as `x` + hex of its UTF-8 bytes. Output is the
// judge's: `true`/`false`, a number, or the text_problem reason code. All entries take `&str` / i64 and return bool or
// i64 on both back ends.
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

fn unhex(h: &str) -> String {
    let h = &h[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn int(w: &str) -> i64 { w.parse().unwrap() }

// K ELICITATION_TEXT   P points   C calendarDate   D validDate   T validDateTime   E validEmail   U validUri
// X textProblem (text branch of checkElicitationContent)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "K" => return format!("{}|{}", hand::elicitation_text(), sol::elicitation_text()),
        "C" => {
            let (y, m, d) = (int(w[1]), int(w[2]), int(w[3]));
            return format!("{}|{}", hand::calendar_date(y, m, d), sol::calendar_date(y, m, d));
        }
        _ => {}
    }
    let t = unhex(w[1]);
    let t = t.as_str();
    match w[0] {
        "P" => format!("{}|{}", hand::points(t), sol::points(t)),
        "D" => format!("{}|{}", hand::valid_date(t), sol::valid_date(t)),
        "T" => format!("{}|{}", hand::valid_date_time(t), sol::valid_date_time(t)),
        "E" => format!("{}|{}", hand::valid_email(t), sol::valid_email(t)),
        "U" => format!("{}|{}", hand::valid_uri(t), sol::valid_uri(t)),
        "X" => {
            let (min, max, f) = (int(w[2]), int(w[3]), int(w[4]));
            format!("{}|{}", hand::text_problem(t, min, max, f), sol::text_problem(t, min, max, f))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf input. M: `m` mixed form values (dates, date-times, emails, URIs, free text, good and bad), each
// run through every check and text_problem. L: about `l` bytes of one URI, one long dot-atom local part (the regex runs
// before the 64 limit, so it reads it all) and one long text (points / text_problem tooLong).
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const VALUES: [&str; 16] = ["2024-02-29", "2023-02-29", "1999-12-31", "2000-13-01", "2026-12-04T13:05:59.123+09:00",
    "2026-12-04t23:59:60Z", "2026-12-04T00:00:00-24:00", "user.name+tag@mail.example.com", "a..b@example.com",
    "x@localhost", "ok@sub-domain.example.co.kr", "https://example.com/a/b?c=d&e=%20f#frag",
    "mailto:someone@example.com", "http://[::1]:8080/%zz", "그냥 한글 텍스트 😀 입니다", "plain ascii text value"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn mixed_hand(vals: &[&str]) -> u64 {
    let mut sum = 0u64;
    for (i, v) in vals.iter().enumerate() {
        let v = black_box(*v);
        sum += hand::points(v) as u64 + hand::valid_date(v) as u64 + hand::valid_date_time(v) as u64
            + hand::valid_email(v) as u64 + hand::valid_uri(v) as u64
            + hand::text_problem(v, 1, 64, (i % 5) as i64) as u64;
    }
    sum
}
fn mixed_pruv(vals: &[&str]) -> u64 {
    let mut sum = 0u64;
    for (i, v) in vals.iter().enumerate() {
        let v = black_box(*v);
        sum += sol::points(v) as u64 + sol::valid_date(v) as u64 + sol::valid_date_time(v) as u64
            + sol::valid_email(v) as u64 + sol::valid_uri(v) as u64
            + sol::text_problem(v, 1, 64, (i % 5) as i64) as u64;
    }
    sum
}

fn perf(rounds: usize, m: usize, l: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let vals: Vec<&str> = (0..m).map(|_| VALUES[pick(&mut s, VALUES.len())]).collect();
    const SEG: [&str; 8] = ["seg", "a-b", "%41%7e", "~x_y", "q=1&r=2", "[v6]", "(c)", "!$'*+,;"];
    let mut uri = String::from("https://example.com/");
    while uri.len() < l {
        uri.push_str(SEG[pick(&mut s, SEG.len())]);
        uri.push('/');
    }
    let mut atom = String::new();
    while atom.len() < l {
        atom.push_str(["user", "x!#", "a+b", "{z}"][pick(&mut s, 4)]);
        atom.push('.');
    }
    atom.push_str("end@example.com");
    let mut text = String::new();
    while text.len() < l {
        text.push_str(VALUES[pick(&mut s, VALUES.len())]);
    }
    let (u, a, t, v) = (uri.as_str(), atom.as_str(), text.as_str(), vals.as_slice());
    let lanes: [(&str, usize, &dyn Fn() -> u64); 8] = [
        ("mixed_hand", m, &|| mixed_hand(v)),
        ("mixed_pruv", m, &|| mixed_pruv(v)),
        ("uri_hand", u.len(), &|| hand::valid_uri(black_box(u)) as u64),
        ("uri_pruv", u.len(), &|| sol::valid_uri(black_box(u)) as u64),
        ("email_hand", a.len(), &|| hand::valid_email(black_box(a)) as u64),
        ("email_pruv", a.len(), &|| sol::valid_email(black_box(a)) as u64),
        ("text_hand", t.len(), &|| hand::text_problem(black_box(t), -1, -1, 0) as u64 + hand::points(black_box(t)) as u64),
        ("text_pruv", t.len(), &|| sol::text_problem(black_box(t), -1, -1, 0) as u64 + sol::points(black_box(t)) as u64),
    ];
    for (name, n, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let md = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{md},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <m> <l>"),
    }
}
