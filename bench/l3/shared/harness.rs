#![allow(dead_code, unused_imports)]
// LMAP-H harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Strings come hex-encoded (empty = "-").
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

fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! names {
    ($m:ident, $n:ident) => {
        pub mod $n {
            use super::super::$m as m;
            pub fn detail(d: Option<m::AnswerDetail>) -> &'static str {
                match d { Some(m::AnswerDetail::Simple) => "simple", Some(m::AnswerDetail::Standard) => "standard",
                          Some(m::AnswerDetail::Full) => "full", None => "none" }
            }
            pub fn setting(s: Option<m::UiLanguageSetting>) -> &'static str {
                match s { Some(m::UiLanguageSetting::System) => "system", Some(m::UiLanguageSetting::Ko) => "ko",
                          Some(m::UiLanguageSetting::En) => "en", None => "none" }
            }
            pub fn field(code: i64) -> &'static str {
                let f = match code { 0 => Some(m::AnswerDetail::Simple), 1 => Some(m::AnswerDetail::Standard),
                                     2 => Some(m::AnswerDetail::Full), _ => None };
                detail(Some(m::answer_detail_or_default(f)))
            }
            pub fn lang(code: i64) -> String {
                let l = match code { 0 => m::UiLanguage::Ko, 1 => m::UiLanguage::En, _ => return format!("bad {code}") };
                let loc = match m::ui_locale(l) { m::UiLocale::KoKr => "ko-KR", m::UiLocale::EnUs => "en-US" };
                format!("{} {}", if code == 0 { "ko" } else { "en" }, loc)
            }
            pub fn target(host: &str, kind: &str, id: &str) -> String {
                let b = |x: bool| if x { '1' } else { '0' };
                [b(m::is_target_host(host)), b(m::is_target_ref(id)), b(m::target_kind_of(kind).is_some()),
                 b(m::valid_target_ref(host, kind, id))].iter().collect()
            }
        }
    };
}
mod show {
    names!(hand, hand);
    names!(sol, sol);
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "A" => { let v = unhex(w[1]);
            format!("{}|{}", show::hand::detail(hand::answer_detail_of(&v)), show::sol::detail(sol::answer_detail_of(&v))) }
        "F" => { let c: i64 = w[1].parse().unwrap(); format!("{}|{}", show::hand::field(c), show::sol::field(c)) }
        "S" => { let v = unhex(w[1]);
            format!("{}|{}", show::hand::setting(hand::ui_language_setting_of(&v)), show::sol::setting(sol::ui_language_setting_of(&v))) }
        "L" => {
            // L <setting -1..2> <joined hex> <end>...
            let setting: i64 = w[1].parse().unwrap();
            let joined = unhex(w[2]);
            let ends: Vec<i64> = w[3..].iter().map(|x| x.parse().unwrap()).collect();
            format!("{}|{}", show::hand::lang(hand::resolve_test(setting, &joined, &ends)),
                    show::sol::lang(sol::resolve_test(setting, &joined, &ends)))
        }
        "T" => { let (h, k, i) = (unhex(w[1]), unhex(w[2]), unhex(w[3]));
            format!("{}|{}", show::hand::target(&h, &k, &i), show::sol::target(&h, &k, &i)) }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf inputs: table hits and near misses, host/id refs at the length edges, language lists.
fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn perf_inputs(n: usize) -> (Vec<String>, Vec<(String, String, String)>, String, Vec<i64>) {
    const WORDS: [&str; 8] = ["simple", "standard", "full", "Full", "simpl", "standards", "", "fully"];
    const HOSTS: [&str; 4] = ["local", "h-abc_DEF-0123456789", "h-", "locals"];
    const KINDS: [&str; 3] = ["set", "session", "sessions"];
    const TAGS: [&str; 8] = ["fr-FR", " de ", "EN_us", "ja", "ko-KR", "kok", "zh-Hant-TW", "en"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let words = (0..n).map(|_| WORDS[(next(&mut s) % 8) as usize].to_string()).collect();
    let refs = (0..n).map(|i| {
        let r = next(&mut s);
        let id = format!("session:{i}.{}", "x".repeat((r % 100) as usize));
        (HOSTS[(r % 4) as usize].to_string(), KINDS[((r >> 8) % 3) as usize].to_string(), id)
    }).collect();
    // one list of n tags, mostly misses, so resolve scans far before the first ko/en hit near the end
    let mut joined = String::new();
    let mut ends = Vec::with_capacity(n);
    for i in 0..n {
        let t = if i + 1 == n { TAGS[4] } else { TAGS[(next(&mut s) % 4) as usize] };
        joined.push_str(t);
        ends.push(joined.len() as i64);
    }
    (words, refs, joined, ends)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (words, refs, joined, ends) = perf_inputs(n);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("detail_hand", &|| words.iter().map(|x| hand::answer_detail_of(black_box(x)).map_or(9, |d| d as u64)).sum()),
        ("detail_pruv", &|| words.iter().map(|x| sol::answer_detail_of(black_box(x)).map_or(9, |d| d as u64)).sum()),
        ("target_hand", &|| refs.iter().map(|(h, k, i)| hand::valid_target_ref(black_box(h), black_box(k), black_box(i)) as u64).sum()),
        ("target_pruv", &|| refs.iter().map(|(h, k, i)| sol::valid_target_ref(black_box(h), black_box(k), black_box(i)) as u64).sum()),
        ("resolve_hand", &|| hand::resolve_test(black_box(0), black_box(&joined), black_box(&ends)) as u64),
        ("resolve_pruv", &|| sol::resolve_test(black_box(0), black_box(&joined), black_box(&ends)) as u64),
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
