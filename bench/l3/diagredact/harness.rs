#![allow(dead_code, unused_imports)]
// LMAP-AZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <bytes>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `String` result is a `String` on rs/rust
// and a `PruvOwned<u8>` on rs/llvm; both are read through `Bytes` (run.py fills the OUTIMPL slot on rs/llvm).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

trait Bytes { fn bytes_of(&self) -> &[u8]; }
impl Bytes for String { fn bytes_of(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn as_text<T: Bytes>(t: &T) -> &str { std::str::from_utf8(t.bytes_of()).unwrap() }

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `,`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" { return s; }
    for chunk in t.split(',') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        match t[0] {
            "C" => format!("{},{},{}", hex(as_text(&$m::redacted())), hex(as_text(&$m::email())), hex(as_text(&$m::home_mark()))),
            "R" => {
                let home = unhex(t[1]);
                let text = text_of(t[2]);
                let out = $m::redact_text(&text, &home);
                let c = $m::redact_counts(&text, &home);
                format!("{}|{},{},{}", hex(as_text(&out)), c.secrets, c.emails, c.paths)
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `bytes` of runtime log text: plain lines, an API key, a Bearer header, a query token, a JSON secret, an email, the
// home folder and another user folder, a long hex id, Korean text and Windows paths, in turn.
const HOME: &str = "/Users/ann";
fn log_text(bytes: usize) -> String {
    let lines = [
        "2026-12-04T09:15:02.118Z [info] engine codex started pid=48213 model=gpt-6 cwd=/Users/ann/Projects/lair\n",
        "2026-12-04T09:15:02.311Z [warn] provider reply 429 key=sk-ant-api03-AbCdEf0123456789_xyzXYZ retry in 2s\n",
        "2026-12-04T09:15:03.004Z [debug] GET https://api.example.com/v1/models?limit=20&access_token=ya29.a0AfH6SMB&x=1\n",
        "2026-12-04T09:15:03.120Z [debug] headers: Authorization: Bearer eyJhbGciOi.JIUzI1NiIsInR5c.CI6IkpXVCJ9xx\n",
        "2026-12-04T09:15:04.501Z [info] settings {\"apiKey\": \"abc123def456\", \"theme\": \"dark\", \"fontSize\": 14}\n",
        "2026-12-04T09:15:05.777Z [info] signed in as ann.lee+lair@example.co.kr; sync on\n",
        "2026-12-04T09:15:06.002Z [error] ENOENT: no such file '/Users/bob/Library/Application Support/x.json'\n",
        "2026-12-04T09:15:06.400Z [info] commit 4f9c2ab3d8e1f60a7b5c4d3e2f1a0b9c8d7e6f5a pushed to origin/main\n",
        "2026-12-04T09:15:07.010Z [info] 대화 기록을 저장했다 (세션 18건, 첨부 3개) — 다음 확인은 5분 뒤\n",
        "2026-12-04T09:15:07.500Z [warn] spawn C:\\Users\\Ann\\AppData\\Local\\Programs\\lair\\lair.exe exited 1\n",
        "2026-12-04T09:15:08.000Z [info] reading /Users/ann/.config/lair/settings.json (size 2048) ok\n",
        "2026-12-04T09:15:08.250Z [info] turn 42 done in 1532 ms, tokens in=1200 out=380, cache hit 87%\n",
    ];
    let mut s = String::with_capacity(bytes + 200);
    let mut k = 0;
    while s.len() < bytes { s.push_str(lines[k % lines.len()]); k += 1; }
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $txt:expr, $reps:expr, $tag:literal) => {{
        let txt: &'static String = $txt;
        let reps: usize = $reps;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("text_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let out = $m::redact_text(black_box(txt.as_str()), black_box(HOME));
                    let o = out.bytes_of();
                    sum += o.len() as u64 + o[o.len() / 2] as u64;
                }
                sum
            })),
            (format!("counts_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let c = $m::redact_counts(black_box(txt.as_str()), black_box(HOME));
                    sum += (c.secrets * 1_000_000 + c.emails * 1000 + c.paths) as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, bytes: usize) {
    let txt: &'static String = Box::leak(Box::new(log_text(bytes)));
    // repeat the small cell so one round is about as long as the large one
    let reps = (4_194_304 / bytes).max(1);
    let mut all = lanes!(hand, txt, reps, "hand");
    all.extend(lanes!(sol, txt, reps, "pruv"));
    for (name, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{bytes}b\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{reps},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / reps as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <bytes>"),
    }
}
