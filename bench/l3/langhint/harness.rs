#![allow(dead_code, unused_imports)]
// LMAP-S harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (parse_accept_ch_test and the helpers above the VEC ENTRIES line) and @TXT@ (the
// two Vec<String> entries: the same file on rs/rust, a stub on rs/llvm where they wait on L-LG13, so VEC_WAIT is true
// there). The hand Rust is @HAND@.
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const VEC_WAIT: bool = @TXTWAIT@;

// A String result of a Pruv entry: String on rs/rust, the owned byte buffer on rs/llvm (@OWNED@ adds that impl there).
trait Text { fn text(self) -> String; }
impl Text for String { fn text(self) -> String { self } }
@OWNED@

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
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
// C xhex        parseAcceptCh (driver: each name followed by `;`)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let pw = |s: String| if VEC_WAIT { "wait".to_string() } else { s };
    match w[0] {
        "A" => {
            let v = list(w[1]);
            format!("{}\t{}", hx(&hand::chrome_accept_languages(&v)), pw(hx(&txt::chrome_accept_languages(&v))))
        }
        "H" => {
            let (h, v) = (unhex(w[1]), list(w[2]));
            format!("{}\t{}", b(hand::host_within(&h, &v)), pw(b(txt::host_within(&h, &v)).to_string()))
        }
        "C" => {
            let t = unhex(w[1]);
            format!("{}\t{}", hand::parse_accept_ch_test(&t), sol::parse_accept_ch_test(&t).text())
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

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let itr = &it;
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("ch_hand", Box::new(|| it.chs.iter().map(|h| hand::parse_accept_ch_test(black_box(h)).len() as u64).sum())),
        ("ch_pruv", Box::new(|| it.chs.iter().map(|h| sol::parse_accept_ch_test(black_box(h)).text().len() as u64).sum())),
    ];
    if !VEC_WAIT {
        lanes.push(("lang_hand", Box::new(move || itr.langs.iter().map(|v| hand::chrome_accept_languages(black_box(v)).len() as u64).sum())));
        lanes.push(("lang_pruv", Box::new(move || itr.langs.iter().map(|v| txt::chrome_accept_languages(black_box(v)).len() as u64).sum())));
        lanes.push(("host_hand", Box::new(move || itr.hosts.iter().map(|h| hand::host_within(black_box(h), &itr.sites) as u64).sum())));
        lanes.push(("host_pruv", Box::new(move || itr.hosts.iter().map(|h| txt::host_within(black_box(h), &itr.sites) as u64).sum())));
    }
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
