#![allow(dead_code, unused_imports)]
// LMAP-DV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <n>` times both lanes
// (`safe_text` over an n-byte mixed text with 16 keys, `limits_flags` over n windows).
// The compiled Pruv module and the hand Rust are the SOL / HAND path slots. String results are `String` on rs/rust and
// `PruvOwned<u8>` on rs/llvm; run.py fills the OUTIMPL slot with the llvm impl. Case line encodings (run.py writes them):
// a text is the hex of its UTF-8 bytes (`-` empty), a text list `_` (none) or hex items joined by `,`, an optional text
// `0 -` (absent) or `1 <hex>`. Outputs as judge.mjs.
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &[u8]) -> String { if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn opt_text(&mut self) -> Option<String> { let set = self.int() != 0; let raw = unhex(self.next()); if set { Some(raw) } else { None } }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
}

// limitsView verdict bits on a lane: each window's stale flag is that lane's window_stale (as limitsView maps it)
macro_rules! limits {
    ($m:ident, $app:expr, $ids:expr, $at:expr, $hb:expr, $batch:expr, $chk:expr, $fail:expr, $now:expr) => {{
        let at: &Vec<String> = $at;
        let stale: Vec<i64> = at.iter().map(|c| $m::window_stale(c, $now) as i64).collect();
        $m::limits_flags($app, $ids, &stale, $hb, $batch, $chk, $fail, $now)
    }};
}

// C | S keys escaped value max | I keys escaped value | W checked now
// | L applicable ids checked has_batch batch checking failed now | A own has_allow kind saved id
// | Q applicable stale checking attempted now
macro_rules! case {
    ($m:ident, $line:expr, $hand:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => {
                let ids: Vec<String> = (0..$m::request_only_count()).map(|k| hex($m::request_only_id(k).text())).collect();
                format!("{}|{}|{}|{}|{}|{}|{}|{}", $m::limits_stale_ms(), $m::limits_retry_ms(), $m::name_max(),
                        $m::label_max(), $m::note_max(), hex($m::redacted_mark().text()), hex($m::mail_mark().text()),
                        ids.join(","))
            }
            "S" => {
                let (k, e, v, max) = (t.texts(), t.texts(), t.text(), t.int());
                hex($m::safe_text(&v, &k, &e, max).text())
            }
            "I" => {
                let (k, e, v) = (t.texts(), t.texts(), t.text());
                hex($m::safe_id(&v, &k, &e).text())
            }
            "W" => { let (c, now) = (t.text(), t.int()); ($m::window_stale(&c, now) as i64).to_string() }
            "L" => {
                let (app, ids, at, hb, batch, chk, fail, now) =
                    (t.int(), t.texts(), t.texts(), t.int(), t.text(), t.int(), t.int(), t.int());
                limits!($m, app, &ids, &at, hb, &batch, chk, fail, now).to_string()
            }
            "A" => {
                let (own, allow, kind, saved, id) = (t.int(), t.int(), t.int(), t.texts(), t.text());
                $m::account_models(own, allow, kind, &saved, &id).to_string()
            }
            "Q" => {
                let (app, stale, chk, at, now) = (t.int(), t.int(), t.int(), t.opt_text(), t.int());
                let r = if $hand { hand::should_refresh_limits(app, stale, chk, at.as_deref(), now) }
                        else { sol::should_refresh_limits(app, stale, chk, &at, now) };
                (r as i64).to_string()
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-_";

// 16 keys of 20..40 bytes, the last 4 holding a `"` (they have an escaped form)
fn perf_keys() -> (Vec<String>, Vec<String>) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut keys = Vec::new();
    for k in 0..16 {
        let n = 20 + (xs(&mut s) % 21) as usize;
        let mut t = String::new();
        while t.len() < n { t.push(ALPHA[(xs(&mut s) % ALPHA.len() as u64) as usize] as char); }
        if k >= 12 { t.replace_range(n / 2..n / 2 + 1, "\""); }
        keys.push(t);
    }
    let escaped = keys[12..].iter().map(|k| k.replace('"', "\\\"")).collect();
    (keys, escaped)
}

// mixed text: words, Hangul, Unicode spaces, mails, paths, prefixed tokens, long blobs, model ids, and a key or its
// escaped form every ~200 bytes
fn perf_text(n: usize, keys: &[String], escaped: &[String]) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let parts = ["lorem ", "ipsum ", "글자 ", "claude-opus-5-5 ", "provider/model-name ", "a.b@c.de ", "/Users/x/y.txt ",
                 "C:\\tmp\\f ", "sk-abcdefghijklmnopqrst ", "Bearer 0123456789abcdefXYZ ", "\u{3000}", "\n",
                 "abcdefghijklmnopqrstuvwxyz0123456789 ", "grok-4.7 ", "~/p ", "x@y "];
    let mut t = String::with_capacity(n + 128);
    while t.len() < n {
        for _ in 0..8 + xs(&mut s) % 24 { t.push_str(parts[(xs(&mut s) % parts.len() as u64) as usize]); }
        let k = (xs(&mut s) % 16) as usize;
        if k >= 12 && xs(&mut s) % 2 == 0 { t.push_str(&escaped[k - 12]); } else { t.push_str(&keys[k]); }
        t.push(' ');
    }
    t
}

struct Win { ids: Vec<String>, at: Vec<String>, batch: String, now: i64 }
fn perf_windows(n: usize) -> Win {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let ids = ["five-hour", "weekly", "grok-free", "opus-weekly", "monthly"];
    let stamps = ["2025-12-05T10:00:00.000Z", "2025-12-05T09:00:00Z", "2025-12-05T10:20:00+09:00", "bad",
                  "2025-12-05T09:31:00.500Z"];
    let mut w = Win { ids: Vec::new(), at: Vec::new(), batch: "2025-12-05T09:45:00.000Z".into(), now: 1_764_928_800_000 };
    for _ in 0..n {
        w.ids.push(ids[(xs(&mut s) % 5) as usize].to_string());
        w.at.push(stamps[(xs(&mut s) % 5) as usize].to_string());
    }
    w
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time<F: Fn() -> u64>(name: &str, n: usize, rounds: usize, f: F) {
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
    println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{sum}}}", median(times));
}

fn perf(rounds: usize, cell: &str, n: usize) {
    match cell {
        "safe_text" => {
            let (keys, escaped) = perf_keys();
            let text = perf_text(n, &keys, &escaped);
            let cs = |r: &[u8]| r.len() as u64 + r.iter().filter(|&&b| b == b'[').count() as u64;
            // hand, Pruv alternate
            time("safe_text_hand", n, rounds, || cs(hand::safe_text(black_box(&text), &keys, &escaped, -1).text()));
            time("safe_text_pruv", n, rounds, || cs(sol::safe_text(black_box(&text), &keys, &escaped, -1).text()));
        }
        "limits_flags" => {
            let w = perf_windows(n);
            // one call over n windows, per-window staleness included (as limitsView maps windowStale first)
            time("limits_flags_hand", n, rounds, || limits!(hand, 1, black_box(&w.ids), &w.at, 1, &w.batch, 0, 0, w.now) as u64);
            time("limits_flags_pruv", n, rounds, || limits!(sol, 1, black_box(&w.ids), &w.at, 1, &w.batch, 0, 0, w.now) as u64);
            // the request-only-only shape: every window `grok-free`, so the batch stamp decides
            let g = Win { ids: vec!["grok-free".to_string(); n], ..perf_windows(n) };
            time("limits_batch_hand", n, rounds, || limits!(hand, 1, black_box(&g.ids), &g.at, 1, &g.batch, 0, 0, g.now) as u64);
            time("limits_batch_pruv", n, rounds, || limits!(sol, 1, black_box(&g.ids), &g.at, 1, &g.batch, 0, 0, g.now) as u64);
        }
        _ => panic!("bad cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() {
                out.push_str(&case!(hand, line, true));
                out.push('\t');
                out.push_str(&case!(sol, line, false));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <n>"),
    }
}
