#![allow(dead_code, unused_imports)]
// LMAP-BO harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type
// (`PruvOwned<u8>`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1, a list of texts their hexes joined by `,`
// (`-` empty).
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

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn bit(v: bool) -> &'static str { if v { "1" } else { "0" } }
fn lst(v: Vec<String>) -> String { if v.is_empty() { "-".to_string() } else { v.join(",") } }

// the match lists: `*_has` / `*_text` / `*_end` from byte cursor 0 until `has` is false
fn hand_urls(t: &str, settled: bool) -> Vec<String> {
    let mut v = Vec::new();
    let mut from = 0i64;
    while hand::url_at_has(t, from, settled) {
        v.push(hx(hand::url_at_text(t, from, settled).as_bytes()));
        from = hand::url_at_end(t, from, settled);
    }
    v
}
fn sol_urls(t: &str, settled: bool) -> Vec<String> {
    let mut v = Vec::new();
    let mut from = 0i64;
    while sol::url_at_has(t, from, settled) {
        v.push(hx(sol::url_at_text(t, from, settled).text()));
        from = sol::url_at_end(t, from, settled);
    }
    v
}
fn hand_links(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut from = 0i64;
    while hand::link_target_has(t, from) {
        v.push(hx(hand::link_target_text(t, from).as_bytes()));
        from = hand::link_target_end(t, from);
    }
    v
}
fn sol_links(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut from = 0i64;
    while sol::link_target_has(t, from) {
        v.push(hx(sol::link_target_text(t, from).text()));
        from = sol::link_target_end(t, from);
    }
    v
}

// C | Q tail text | P text | A text | M text | U settled text | K text | D code | W text | G cfg home id base parent
// grand | T text | X text | V text  (G: cfg `?` = unset, passed as "")
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = if w.len() > 1 { unhex(w[w.len() - 1]) } else { String::new() };
    let (h, p) = match w[0] {
        "C" => (format!("{},{},{},{}", hand::boundary(), hand::hold_max(), hand::code_max(), hand::query_overlap()),
                format!("{},{},{},{}", sol::boundary(), sol::hold_max(), sol::code_max(), sol::query_overlap())),
        "Q" => {
            let tail = unhex(w[1]);
            let scan = tail.clone() + &t;
            let skip = tail.encode_utf16().count() as i64;
            (format!("{}|{}", hx(hand::query_replies(&scan, skip).as_bytes()), hx(hand::query_tail(&scan).as_bytes())),
             format!("{}|{}", hx(sol::query_replies(&scan, skip).text()), hx(sol::query_tail(&scan).text())))
        }
        "P" => (hand::partial_tail(&t).to_string(), sol::partial_tail(&t).to_string()),
        "A" => (hx(hand::clean(&t).as_bytes()), hx(sol::clean(&t).text())),
        "M" => (bit(hand::method_screen(&t)).to_string(), bit(sol::method_screen(&t)).to_string()),
        "U" => { let s = w[1] == "1"; (lst(hand_urls(&t, s)), lst(sol_urls(&t, s))) }
        "K" => (lst(hand_links(&t)), lst(sol_links(&t))),
        "D" => (bit(hand::code_ok(&t)).to_string(), bit(sol::code_ok(&t)).to_string()),
        "W" => (bit(hand::claude_login_page(&t)).to_string(), bit(sol::claude_login_page(&t)).to_string()),
        "G" => {
            let cfg = if w[1] == "?" { String::new() } else { unhex(w[1]) };
            let (home, id, base, parent, grand) = (unhex(w[2]), unhex(w[3]), unhex(w[4]), unhex(w[5]), unhex(w[6]));
            (bit(hand::guard_ok(&cfg, &home, &id, &base, &parent, &grand)).to_string(),
             bit(sol::guard_ok(&cfg, &home, &id, &base, &parent, &grand)).to_string())
        }
        "T" => (hx(hand::last_lines(&t).as_bytes()), hx(sol::last_lines(&t).text())),
        "X" => (bit(hand::wrong_code(&t)).to_string(), bit(sol::wrong_code(&t)).to_string()),
        "V" => (format!("{}|{}", bit(hand::login_url_has(&t)), hx(hand::login_url_text(&t).as_bytes())),
                format!("{}|{}", bit(sol::login_url_has(&t)), hx(sol::login_url_text(&t).text()))),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const URL: &str = "https://accounts.google.com/o/oauth2/auth?client_id=681255809395-oo8ft2oprdrnp9e3aqf6av3hmdib135j.apps.googleusercontent.com&redirect_uri=http%3A%2F%2F127.0.0.1%3A41231&response_type=code&scope=openid%20email&state=xyz";

// a PTY stream of about `n` bytes: TUI text with SGR colours, cursor moves, OSC titles and links, a terminal query every
// so often, CR LF line ends, Korean text; one login URL (plain and as an OSC 8 link) in the last eighth
fn stream_of(n: usize) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let mut t = String::new();
    let mut put = false;
    let pieces = ["\x1b[1;32m", "\x1b[0m", "\x1b[2;1H", "\x1b[5C", "로그인 방법을 고르세요 ", "Select login method ",
        "\r\n", "  > 1. Google OAuth ", "\x1b]0;agy\x07", "waiting for browser… ", "\x1b[?25l", "\x1b[K", "status ok ",
        "\x1b[6n", "\x1b[c", "\x1b]11;?\x1b\\", "\t", "\x1b[38;5;214m", "abc def ghi "];
    while t.len() < n {
        t.push_str(pieces[(xs(&mut s) % pieces.len() as u64) as usize]);
        if !put && t.len() >= n - n / 8 {
            t.push_str("\r\n ");
            t.push_str(URL);
            t.push_str(" \x1b]8;;");
            t.push_str(URL);
            t.push_str("\x1b\\link\x1b]8;;\x1b\\\r\n");
            put = true;
        }
    }
    t
}

// cleaned screen text of about `n` bytes with the method screen near the end and the login URL after it
fn screen_of(n: usize) -> String {
    let mut s: u64 = 0x1234_5678_9ABC_DEF1;
    let mut t = String::new();
    let words = ["Antigravity ", "로그인 ", "loading ", "https://example.com/x ", "ok ", "\n", "  ", "› next "];
    while t.len() < n - 600 {
        t.push_str(words[(xs(&mut s) % words.len() as u64) as usize]);
    }
    t.push_str("\nSelect login method\n  ❯ 1. Google OAuth\n    2. Other\n");
    t.push_str(URL);
    t.push('\n');
    t
}

// claude CLI output of about `n` bytes: notices, the login URL, Korean and ASCII lines
fn output_of(n: usize) -> String {
    let mut s: u64 = 0xC0FFEE;
    let mut t = String::new();
    let lines = ["Opening browser to sign in…\n", "If the browser didn't open, visit: https://claude.ai/oauth/authorize?code=true&client_id=abc&state=q\n",
        "Paste code here if prompted > ", "  error: 토큰을 받지 못했어\n", "Login failed: invalid code\n", "\n\n", "retrying…\n",
        "  see https://docs.example.com/x for help \n"];
    while t.len() < n {
        t.push_str(lines[(xs(&mut s) % lines.len() as u64) as usize]);
    }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// clean: `clean` + `query_replies` over one PTY chunk (M 4 KB, 200 per round; L 1 MB, once per round).
// url: the URL_AT match list (settled) + `method_screen` over a screen text (M 4 KB, 200 per round; L 256 KB, once).
// last: `last_lines` over CLI output (M 2 KB, 1000 per round; L 16 KB, 100 per round).
fn perf(rounds: usize, cell: &str) {
    let m = cell == "M";
    let raw = stream_of(if m { 4096 } else { 1 << 20 });
    let screen = screen_of(if m { 4096 } else { 256 * 1024 });
    let out = output_of(if m { 2048 } else { 16 * 1024 });
    let (cr, ur, lr) = if m { (200usize, 200usize, 1000usize) } else { (1, 1, 100) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("clean_hand", Box::new(|| (0..cr).map(|_| { let t = black_box(raw.as_str()); (hand::clean(t).len() + hand::query_replies(t, 0).len()) as u64 }).sum())),
        ("clean_pruv", Box::new(|| (0..cr).map(|_| { let t = black_box(raw.as_str()); (sol::clean(t).text().len() + sol::query_replies(t, 0).text().len()) as u64 }).sum())),
        ("url_hand", Box::new(|| (0..ur).map(|_| { let t = black_box(screen.as_str()); hand_urls(t, true).len() as u64 + hand::method_screen(t) as u64 }).sum())),
        ("url_pruv", Box::new(|| (0..ur).map(|_| { let t = black_box(screen.as_str()); sol_urls(t, true).len() as u64 + sol::method_screen(t) as u64 }).sum())),
        ("last_hand", Box::new(|| (0..lr).map(|_| hand::last_lines(black_box(&out)).len() as u64).sum())),
        ("last_pruv", Box::new(|| (0..lr).map(|_| sol::last_lines(black_box(&out)).text().len() as u64).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
