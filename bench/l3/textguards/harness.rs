#![allow(dead_code, unused_imports)]
// LMAP-AN / LMAP-XT harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// @SOL@ is the compiled Pruv module, @HAND@ the hand Rust. Text arrives as `x` + hex of its UTF-8 bytes, the
// sentenceBefore text as `x` + hex of UTF-16 units (4 hex digits per unit, lone surrogates included). Output is the
// judge's: string results as hex of their UTF-8 bytes, `null`, `true`/`false`. String results are String on rs/rust
// and pruv_owned::PruvText on rs/llvm (@OUTIMPL@ adds that impl); Option<String> is std on both.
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
        let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

// `size` is what the perf lanes read: `text` would copy and UTF-8 validate the llvm result per call (hand pays neither).
trait Out { fn text(self) -> String; fn size(&self) -> usize; }
impl Out for String { fn text(self) -> String { self } fn size(&self) -> usize { self.len() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let h = &h[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn units(h: &str) -> Vec<u16> {
    let h = &h[1..];
    (0..h.len() / 4).map(|i| u16::from_str_radix(&h[4 * i..4 * i + 4], 16).unwrap()).collect()
}
fn hex(s: &str) -> String { s.bytes().map(|c| format!("{c:02x}")).collect() }
fn opt(r: Option<String>) -> String { r.map_or("null".to_string(), |s| hex(&s)) }

// S sentenceBefore   T tomlString   U stripUnsafeText   D decodeConfigText   E encodeConfigText   B base64urlEncode
// Q sessionTitleProblem   R redactPasswordQuery   Y redactUrlQuery
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    if w[0] == "S" {
        let (u, start) = (units(w[1]), w[2].parse::<usize>().unwrap());
        return format!("{}|{}", hex(&hand::sentence_before(&u, start)), hex(&sol::sentence_before(&u, start).text()));
    }
    let t = unhex(w[1]);
    let t = t.as_str();
    match w[0] {
        "T" => format!("{}|{}", hex(&hand::toml_string(t)), hex(&sol::toml_string(t).text())),
        "U" => format!("{}|{}", hex(&hand::strip_unsafe_text(t)), hex(&sol::strip_unsafe_text(t).text())),
        "D" => format!("{}|{}", opt(hand::decode_config_text(t)), opt(sol::decode_config_text(t))),
        "E" => format!("{}|{}", hex(&hand::encode_config_text(t)), hex(&sol::encode_config_text(t).text())),
        "B" => format!("{}|{}", hex(&hand::base64url_encode(t)), hex(&sol::base64url_encode(t).text())),
        "Q" => format!("{}|{}", hand::session_title_problem(t), sol::session_title_problem(t)),
        "R" => format!("{}|{}", hex(&hand::redact_password_query(t)), hex(&sol::redact_password_query(t).text())),
        "Y" => format!("{}|{}", hex(&hand::redact_url_query(t)), hex(&sol::redact_url_query(t).text())),
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf input of about n bytes: prose with Korean, emoji, control and bidi characters, quotes, citation
// groups and query strings, so every guard has work on the same text.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const PARTS: [&str; 12] = ["The build failed on the second step. ", "[S1-2] ", "[S3-4, S3-5] ", "한글 설명과 😀 ",
    "say \"hi\" \\ there\t", "\u{1}\u{7f}\u{85}", "\u{202e}\u{200f}\u{61c}", "?q=1&password=hunter2&next=/x ",
    "&Pass=abc#frag ", "line\r\n", "\u{3000}\u{a0}", "plain ascii words "];

// The redactUrlQuery input: one URL of about n bytes, query pairs with kept, masked and percent-encoded names.
const PAIRS: [&str; 10] = ["page=2&", "q=hello%20world&", "utm_source=news&", "token=abc123&", "api_key=x9&",
    "compass=north&", "%74oken=1&", "filter[name]=a=b&", "flag&", "sort=date_desc&"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut text = String::new();
    while text.len() < n {
        text.push_str(PARTS[pick(&mut s, PARTS.len())]);
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut url = String::from("https://example.com/path?");
    while url.len() < n {
        url.push_str(PAIRS[pick(&mut s, PAIRS.len())]);
    }
    let y = url.as_str();
    let b64 = hand::base64url_encode(&text);
    let t = text.as_str();
    let (u, b, start) = (&units, b64.as_str(), units.len());
    // sessionTitleProblem stops at the first control character, so its lane reads the base64 text (no controls).
    // sentenceBefore reads at most 600 units before `start`, so its lane walks the whole text in 600-unit steps.
    let lanes: [(&str, &dyn Fn() -> u64); 16] = [
        ("sentence_hand", &|| (0..start).step_by(600).map(|k| hand::sentence_before(black_box(u), k).len() as u64).sum()),
        ("sentence_pruv", &|| (0..start).step_by(600).map(|k| sol::sentence_before(black_box(u), k).size() as u64).sum()),
        ("toml_hand", &|| hand::toml_string(black_box(t)).len() as u64),
        ("toml_pruv", &|| sol::toml_string(black_box(t)).size() as u64),
        ("strip_hand", &|| hand::strip_unsafe_text(black_box(t)).len() as u64),
        ("strip_pruv", &|| sol::strip_unsafe_text(black_box(t)).size() as u64),
        ("encode_hand", &|| hand::base64url_encode(black_box(t)).len() as u64),
        ("encode_pruv", &|| sol::base64url_encode(black_box(t)).size() as u64),
        ("decode_hand", &|| hand::decode_config_text(black_box(b)).map_or(0, |x| x.len() as u64)),
        ("decode_pruv", &|| sol::decode_config_text(black_box(b)).map_or(0, |x| x.len() as u64)),
        ("title_hand", &|| hand::session_title_problem(black_box(b)) as u64),
        ("title_pruv", &|| sol::session_title_problem(black_box(b)) as u64),
        ("redact_hand", &|| hand::redact_password_query(black_box(t)).len() as u64),
        ("redact_pruv", &|| sol::redact_password_query(black_box(t)).size() as u64),
        ("redact-url_hand", &|| hand::redact_url_query(black_box(y)).len() as u64),
        ("redact-url_pruv", &|| sol::redact_url_query(black_box(y)).size() as u64),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let peak = PEAK.load(Ordering::Relaxed) - base;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_byte_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}",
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
