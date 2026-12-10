#![allow(dead_code, unused_imports)]
// LMAP-H / LMAP-AAD harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Strings come hex-encoded (empty = "-").
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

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
            /// The harness decodes the case's setting code (-1 undefined, 0 system, 1 ko, 2 en).
            pub fn lang(code: i64, list: &Vec<String>) -> String {
                let s = match code { 0 => Some(m::UiLanguageSetting::System), 1 => Some(m::UiLanguageSetting::Ko),
                                     2 => Some(m::UiLanguageSetting::En), _ => None };
                let l = m::resolve_ui_language(s, list);
                let name = match l { m::UiLanguage::Ko => "ko", m::UiLanguage::En => "en" };
                // `language_from_preferred` alone must agree when no explicit language is set; a disagreement is printed
                let explicit = matches!(s, Some(m::UiLanguageSetting::Ko) | Some(m::UiLanguageSetting::En));
                let agrees = explicit || matches!((m::language_from_preferred(list), l),
                    (m::UiLanguage::Ko, m::UiLanguage::Ko) | (m::UiLanguage::En, m::UiLanguage::En));
                let note = if agrees { "" } else { " preferred-differs" };
                let loc = match m::ui_locale(l) { m::UiLocale::KoKr => "ko-KR", m::UiLocale::EnUs => "en-US" };
                format!("{name} {loc}{note}")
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
            // L <setting -1..2> <count> <item hex>...
            let setting: i64 = w[1].parse().unwrap();
            let count: usize = w[2].parse().unwrap();
            let list: Vec<String> = w[3..].iter().map(|x| unhex(x)).collect();
            assert_eq!(list.len(), count);
            format!("{}|{}", show::hand::lang(setting, &list), show::sol::lang(setting, &list))
        }
        "T" => { let (h, k, i) = (unhex(w[1]), unhex(w[2]), unhex(w[3]));
            format!("{}|{}", show::hand::target(&h, &k, &i), show::sol::target(&h, &k, &i)) }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf inputs: table hits and near misses, host/id refs at the length edges, language lists.
fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn perf_inputs(n: usize) -> (Vec<String>, Vec<(String, String, String)>, Vec<String>) {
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
    const MISSES: [usize; 4] = [0, 1, 3, 6];
    let tags = (0..n).map(|i| TAGS[if i + 1 == n { 4 } else { MISSES[(next(&mut s) % 4) as usize] }].to_string()).collect();
    (words, refs, tags)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (words, refs, tags) = perf_inputs(n);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("detail_hand", &|| words.iter().map(|x| hand::answer_detail_of(black_box(x)).map_or(9, |d| d as u64)).sum()),
        ("detail_pruv", &|| words.iter().map(|x| sol::answer_detail_of(black_box(x)).map_or(9, |d| d as u64)).sum()),
        ("target_hand", &|| refs.iter().map(|(h, k, i)| hand::valid_target_ref(black_box(h), black_box(k), black_box(i)) as u64).sum()),
        ("target_pruv", &|| refs.iter().map(|(h, k, i)| sol::valid_target_ref(black_box(h), black_box(k), black_box(i)) as u64).sum()),
        ("resolve_hand", &|| matches!(hand::resolve_ui_language(black_box(None), black_box(&tags)), hand::UiLanguage::Ko) as u64),
        ("resolve_pruv", &|| matches!(sol::resolve_ui_language(black_box(None), black_box(&tags)), sol::UiLanguage::Ko) as u64),
    ];
    // hand and Pruv alternate within each round; allocations and peak heap are those of one more run of the lane
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for (_, f) in pair { black_box(f()); }
        for r in 0..rounds {
            for step in 0..2 {
                let k = (r + step) % 2;
                let t = Instant::now();
                sums[k] = black_box((pair[k].1)());
                times[k].push(t.elapsed().as_nanos());
            }
        }
        for k in 0..2 {
            let (name, f) = pair[k];
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            black_box(f());
            let (allocs, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs\":{allocs},\"peak\":{peak},\"check\":{}}}", sums[k]);
        }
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
