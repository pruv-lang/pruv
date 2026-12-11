#![allow(dead_code, unused_imports)]
// LMAP-BI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type
// (`PruvText`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1; a text list is `-` or `k<hex>` items
// joined by `,`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::hint::black_box;
use std::time::Instant;

// Enabled only in the memory runner. LLVM links the runtime with PRUV_RUST_ALLOCATOR.
#[cfg(alloc_stats)]
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    struct Counting;

    pub static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
    pub static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);

    fn record(bytes: usize) {
        ALLOCATIONS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
        PEAK.fetch_max(live, Relaxed);
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let ptr = unsafe { System.alloc(layout) };
            if !ptr.is_null() { record(layout.size()); }
            ptr
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            unsafe { System.dealloc(ptr, layout) };
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let resized = unsafe { System.realloc(ptr, layout, size) };
            if !resized.is_null() {
                LIVE.fetch_sub(layout.size(), Relaxed);
                record(size);
            }
            resized
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    pub fn measure(check: impl FnOnce() -> u64) {
        let baseline = LIVE.load(Relaxed);
        ALLOCATIONS.store(0, Relaxed);
        PEAK.store(baseline, Relaxed);
        let checksum = std::hint::black_box(check());
        println!("{} {} {checksum}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed) - baseline);
    }
}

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
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn b(s: &str) -> bool { s == "1" }
fn refusal_wire(code: Option<String>) -> String {
    match code {
        Some(value) => format!("1|{}", hx(value.as_bytes())),
        None => "0|-".to_string(),
    }
}

// C | L max keys escaped home text | N keys escaped home text | Q has_code code is_error message pending
// | F kind has_code code is_error message pending has_stack stack text keys escaped home
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => {
            let table = |f: fn(usize) -> Option<String>, n: usize| -> String {
                let mut v: Vec<String> = (0..n).map(|i| hx(f(i).unwrap().as_bytes())).collect();
                if let Some(past) = f(n) { v.push(hx(past.as_bytes())); }
                format!("{}|{}", v.join(","), n)
            };
            (table(hand::expected_refusal, hand::refusal_count()),
             table(sol::expected_refusal, sol::refusal_count()))
        }
        "L" => {
            let (m, k, e, home, t) = (w[1].parse::<i64>().unwrap(), names(w[2]), names(w[3]), unhex(w[4]), unhex(w[5]));
            let (mh, mp) = if m < 0 { (hand::default_maximum(), sol::default_maximum()) } else { (m as usize, m as usize) };
            (hx(hand::log_text(&t, mh, &k, &e, &home).as_bytes()), hx(sol::log_text(&t, mp, &k, &e, &home).text()))
        }
        "N" => {
            let (k, e, home, t) = (names(w[1]), names(w[2]), unhex(w[3]), unhex(w[4]));
            (hx(hand::notice_line(&t, &k, &e, &home).as_bytes()), hx(sol::notice_line(&t, &k, &e, &home).text()))
        }
        "Q" => {
            let (code, ie, msg, pend) = (b(w[1]).then(|| unhex(w[2])), b(w[3]), unhex(w[4]), b(w[5]));
            (refusal_wire(hand::refusal_code(&code, ie, &msg, pend)),
             refusal_wire(sol::refusal_code(&code, ie, &msg, pend)))
        }
        "F" => {
            let (kind, code, ie, msg, pend) = (unhex(w[1]), b(w[2]).then(|| unhex(w[3])), b(w[4]), unhex(w[5]), b(w[6]));
            let (stack, text) = (b(w[7]).then(|| unhex(w[8])), unhex(w[9]));
            let (k, e, home) = (names(w[10]), names(w[11]), unhex(w[12]));
            let hand_line = match hand::refusal_code(&code, ie, &msg, pend) {
                Some(value) => "R|".to_string() + &hx(hand::refusal_line(&kind, &value).as_bytes()),
                None => "E|".to_string() + &hx(hand::error_line(&kind, &stack, &text, &k, &e, &home).as_bytes()),
            };
            let sol_line = match sol::refusal_code(&code, ie, &msg, pend) {
                Some(value) => "R|".to_string() + &hx(sol::refusal_line(&kind, &value).text()),
                None => "E|".to_string() + &hx(sol::error_line(&kind, &stack, &text, &k, &e, &home).text()),
            };
            (hand_line, sol_line)
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-_";

// 100 keys of 20..60 bytes (none holds `"`, so no escaped forms)
fn perf_keys() -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..100).map(|_| {
        let n = 20 + (xs(&mut s) % 41) as usize;
        (0..n).map(|_| ALPHA[(xs(&mut s) % ALPHA.len() as u64) as usize] as char).collect()
    }).collect()
}

// an error line of about `n` bytes: words, Korean text, a home path, an email, key 42 near the middle
fn error_line_of(n: usize, keys: &[String]) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let mut t = String::from("  Error: request failed for /Users/ann/work ");
    let mut put = false;
    while t.len() < n {
        t.push_str(["provider ", "응답 없음 ", "ann@example.com ", "status=500 ", "retry "][(xs(&mut s) % 5) as usize]);
        if !put && t.len() >= n / 2 { t.push_str(&keys[42]); t.push(' '); put = true; }
    }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// M: a 300 B one-line error (logText 1000 times per round); 1 refusal message (1000 times per round).
// L: a 1 MB multi-line error whose first line (about 4 KB, after two blank lines) holds a key (logText once per
// round); 10,000 refusal messages (each once per round).
fn perf(rounds: usize, cell: &str, memory_lane: Option<&str>) {
    let keys = perf_keys();
    let escaped: Vec<String> = Vec::new();
    let home = "/Users/ann".to_string();
    let (text, reps) = if cell == "M" {
        (error_line_of(300, &keys), 1000usize)
    } else {
        let mut t = String::from("\n   \n");
        t.push_str(&error_line_of(4096, &keys));
        t.push('\n');
        let mut s: u64 = 0x1234_5678_9ABC_DEF1;
        while t.len() < 1 << 20 {
            t.push_str("    at handler (/Users/ann/app/src/backend/requests/common.ts:");
            t.push_str(&(xs(&mut s) % 900).to_string());
            t.push_str(")\n");
        }
        (t, 1usize)
    };
    // refusal messages: (code, is_error, message, pending)
    let codes = ["send-cancelled", "broad-scope-ai", "LAIR_STALE", "not-listed", "rules-conflict"];
    let msgs = ["LAIR_NOTE_MISSING: gone", "LAIR_STALE", "LAIR_RECEIPT_MISMATCH: x", "boom", "LAIR_DRAFT_CONFLICT"];
    let n_msgs = if cell == "M" { 1 } else { 10_000 };
    let mut s: u64 = 0xC0FFEE;
    let qs: Vec<(Option<String>, bool, String, bool)> = (0..n_msgs).map(|i| {
        let r = xs(&mut s);
        if i == 0 { return (None, true, "LAIR_NOTE_MISSING: gone".to_string(), false); }
        ((r % 3 == 0).then(|| codes[(r >> 8) as usize % 5].to_string()), r % 5 != 0, msgs[(r >> 16) as usize % 5].to_string(), r % 7 == 0)
    }).collect();
    let q_reps = if cell == "M" { 1000 } else { 1 };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("log_hand", Box::new(|| (0..reps).map(|_| hand::log_text(black_box(&text), 300, &keys, &escaped, &home).len() as u64).sum())),
        ("log_pruv", Box::new(|| (0..reps).map(|_| sol::log_text(black_box(&text), 300, &keys, &escaped, &home).text().len() as u64).sum())),
        ("refusal_hand", Box::new(|| (0..q_reps).map(|_| qs.iter().map(|q| hand::refusal_code(black_box(&q.0), q.1, &q.2, q.3).map_or(0, |code| code.len() as u64)).sum::<u64>()).sum())),
        ("refusal_pruv", Box::new(|| (0..q_reps).map(|_| qs.iter().map(|q| sol::refusal_code(black_box(&q.0), q.1, &q.2, q.3).map_or(0, |code| code.len() as u64)).sum::<u64>()).sum())),
    ];
    if let Some(name) = memory_lane {
        #[cfg(alloc_stats)]
        memory::measure(lanes.iter().find(|(lane, _)| *lane == name).unwrap().1.as_ref());
        #[cfg(not(alloc_stats))]
        panic!("memory runner required for {name}");
        return;
    }
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            let (name, m, sum) = (pair[j].0, median(times[j].clone()), sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"check\":{sum}}}");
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], args.get(4).map(String::as_str)),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
