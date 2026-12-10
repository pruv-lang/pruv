#![allow(dead_code, unused_imports)]
// LMAP-S harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> <hand|pruv>` times one
// lane and prints its allocations, peak heap and max RSS. The compiled Pruv module is @SOL@, the hand Rust is @HAND@;
// one file serves rs/rust and rs/llvm.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }
#[global_allocator]
static A: Counting = Counting;

// every text is `x` + hex (so an empty text is `x`)
fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn list(w: &str) -> Vec<String> { if w == "-" { vec![] } else { w.split(',').map(unhex).collect() } }
fn b(x: bool) -> u8 { x as u8 }
// chromeAcceptLanguages results are printed in hex (a tag may hold a tab or a newline)
fn hx(s: &str) -> String { s.bytes().map(|c| format!("{c:02x}")).collect() }

// A list        chromeAcceptLanguages(preferred)   (list: comma-separated x-hex texts or -)
// H xhex list   hostWithin(host, sites)
// C xhex        parseAcceptCh (printed as each name followed by `;`)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "A" => {
            let v = list(w[1]);
            format!("{}\t{}", hx(&hand::chrome_accept_languages(&v)), hx(sol::chrome_accept_languages(&v).as_str()))
        }
        "H" => {
            let (h, v) = (unhex(w[1]), list(w[2]));
            format!("{}\t{}", b(hand::host_within(&h, &v)), b(sol::host_within(&h, &v)))
        }
        "C" => {
            let t = unhex(w[1]);
            let (h, s) = (hand::parse_accept_ch(&t), sol::parse_accept_ch(&t));
            format!("{}\t{}", h.iter().map(|n| format!("{n};")).collect::<String>(),
                    s.iter().map(|n| format!("{};", n.as_str())).collect::<String>())
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n language lists (2-4 tags like `en_US`, `ko-kr`, `zh-Hant-TW`), n hosts against 6 sites, n Accept-CH headers.
struct Inputs { langs: Vec<Vec<String>>, hosts: Vec<String>, sites: Vec<String>, chs: Vec<String> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let tags = ["en_US", "ko-kr", "ko", "zh-Hant-TW", "ja-JP", "fr", "es-419", "de_DE", "pt-br", "EN"];
    let hosts = ["github.com", "api.github.com", "Docs.GitHub.com", "example.org", "evilgithub.com", "a.b.c.stackoverflow.com",
                 "localhost", "news.ycombinator.com"];
    let hints = ["Sec-CH-UA-Arch", "sec-ch-ua-model", "\"sec-ch-ua-wow64\"", "sec-ch-ua", "sec-ch-ua-mobile",
                 "sec-ch-ua-full-version-list", " Sec-CH-UA-Platform-Version ", "dpr", "viewport-width", "sec-ch-ua-bitness"];
    let mut it = Inputs { langs: vec![], hosts: vec![], sites: vec![], chs: vec![] };
    for _ in 0..n {
        let r = xs(&mut s);
        let k = 2 + (r % 3) as usize;
        it.langs.push((0..k).map(|j| tags[((r >> (4 + 4 * j)) % 10) as usize].to_string()).collect());
        it.hosts.push(hosts[((r >> 24) % 8) as usize].to_string());
        let m = 2 + ((r >> 28) % 6) as usize;
        it.chs.push((0..m).map(|j| hints[((r >> (32 + 3 * j)) % 10) as usize]).collect::<Vec<_>>().join(", "));
    }
    it.sites = ["example.com", "stackoverflow.com", "github.com", "wikipedia.org", "mozilla.org", "ycombinator.com"]
        .iter().map(|x| x.to_string()).collect();
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, side: &str) {
    let it = inputs(n);
    let it = &it;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = if side == "hand" {
        vec![
            ("ch_hand", Box::new(|| it.chs.iter().map(|h| hand::parse_accept_ch(black_box(h)).iter().map(|n| n.len() as u64 + 1).sum::<u64>()).sum())),
            ("host_hand", Box::new(|| it.hosts.iter().map(|h| hand::host_within(black_box(h), &it.sites) as u64).sum())),
            ("lang_hand", Box::new(|| it.langs.iter().map(|v| hand::chrome_accept_languages(black_box(v)).len() as u64).sum())),
        ]
    } else {
        vec![
            ("ch_pruv", Box::new(|| it.chs.iter().map(|h| sol::parse_accept_ch(black_box(h)).iter().map(|n| n.as_str().len() as u64 + 1).sum::<u64>()).sum())),
            ("host_pruv", Box::new(|| it.hosts.iter().map(|h| sol::host_within(black_box(h), &it.sites) as u64).sum())),
            ("lang_pruv", Box::new(|| it.langs.iter().map(|v| sol::chrome_accept_languages(black_box(v)).as_str().len() as u64).sum())),
        ]
    };
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        let mut peak = 0u64;
        for _ in 0..rounds {
            let base = CUR.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
            peak = peak.max(PEAK.load(Ordering::Relaxed) - base);
        }
        // `times` grows inside the counted window on both sides alike
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
    println!("{{\"lane\":\"rss_{side}\",\"n\":{n},\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <hand|pruv>"),
    }
}
