#![allow(dead_code, unused_imports)]
// LMAP-QE harness: one case per stdin line, `hand|pruv` on stdout; `bench <lane> <cell>` times one smoke cell in this
// process and prints `<ns per call> <peak RSS KiB> <allocs per call> <peak heap bytes above setup>`. Texts travel as
// `-` (empty) or chunks `<hex>*<count>` joined by `+`; texts that come back are printed as hex up to 64 bytes, else
// `#<bytes>:<FNV-1a 32 hex>` (judge.mjs prints the same). The compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv
// `String` result is a std String on rs/rust and a PruvOwned<u8> on rs/llvm (`--cfg llvm`); a Vec<String> result is a
// std Vec<String> on both. The allocation counts only see Rust-side allocations (the llvm runtime allocates in C).
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let now = CUR.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CUR.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if new >= l.size() {
            let now = CUR.fetch_add(new - l.size(), Ordering::Relaxed) + new - l.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        } else {
            CUR.fetch_sub(l.size() - new, Ordering::Relaxed);
        }
        System.realloc(p, l, new)
    }
}
#[global_allocator]
static A: Counting = Counting;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" { return s; }
    for chunk in t.split('+') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

fn dig(b: &[u8]) -> String {
    if b.is_empty() { return "-".into(); }
    if b.len() <= 64 { return b.iter().map(|c| format!("{c:02x}")).collect(); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}

fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap()))
        .unwrap_or(0)
}

// Forms (judge.mjs prints the same):
//   one_line <max> <text> | last_line <text> | param <kind> <text> | rpc_code <isnum> <code> | rpc_app <flag>
//   reply <flag> | stdio_kind <id> <method> | pick_kind <id> <method> <flag> | line_ok <text>
//   status <status> <oauth> <res> <insufficient> <scope> | insufficient <text>
//   sse <open> <data text> <last> <text> -> payload digests joined by `,`, `;`, the trailer digest
//   rest <text> | too_big <text> | full <have> | more <page> <have> <cursor> | name <text> | keep <text>
//   flags <title len> <read only kind> <destructive kind>
macro_rules! lane {
    ($m:ident, $case:ident, $bench:ident) => {
        fn $case(line: &str) -> String {
            let w: Vec<&str> = line.split(' ').collect();
            let num = |k: usize| -> i64 { w[k].parse().unwrap() };
            let flag = |k: usize| -> bool { w[k] != "0" };
            match w[0] {
                "one_line" => dig($m::one_line(&text_of(w[2]), num(1)).bytes()),
                "last_line" => dig($m::last_line(&text_of(w[1])).bytes()),
                "param" => dig($m::challenge_param(&text_of(w[2]), num(1)).bytes()),
                "rpc_code" => $m::rpc_error_code(flag(1), num(2)).to_string(),
                "rpc_app" => i64::from($m::rpc_error_app_text(flag(1))).to_string(),
                "reply" => $m::server_reply_code(flag(1)).to_string(),
                "stdio_kind" => $m::stdio_kind(num(1), num(2)).to_string(),
                "pick_kind" => $m::pick_kind(num(1), num(2), flag(3)).to_string(),
                "line_ok" => i64::from($m::stdio_line_ok(&text_of(w[1]))).to_string(),
                "status" => $m::status_failure_code(num(1), flag(2), flag(3), flag(4), flag(5)).to_string(),
                "insufficient" => i64::from($m::is_insufficient_scope(&text_of(w[1]))).to_string(),
                "sse" => {
                    let got = $m::sse_payloads(&text_of(w[4]), flag(1), &text_of(w[2]), flag(3));
                    let (trailer, payloads) = got.split_last().unwrap();
                    format!("{};{}", payloads.iter().map(|p| dig(p.as_bytes())).collect::<Vec<_>>().join(","), dig(trailer.as_bytes()))
                }
                "sse_chunks" => {
                    // The host loop: carry the unread rest and the open data between chunks, then flush at the end.
                    let (mut rest, mut open, mut data) = (String::new(), false, String::new());
                    let mut all: Vec<String> = Vec::new();
                    for c in &w[1..] {
                        let text = format!("{}{}", rest, text_of(c));
                        let mut got = $m::sse_payloads(&text, open, &data, false);
                        let trailer = got.pop().unwrap();
                        open = trailer.as_bytes()[0] == b'1';
                        data = trailer[1..].to_string();
                        all.extend(got);
                        rest = text[$m::sse_rest_start(&text) as usize..].to_string();
                    }
                    let mut got = $m::sse_payloads(&rest, open, &data, true);
                    got.pop();
                    all.extend(got);
                    format!("n={} {}", all.len(), if all.is_empty() { "-".to_string() } else { all.iter().map(|p| dig(p.as_bytes())).collect::<Vec<_>>().join(",") })
                }
                "rest" => $m::sse_rest_start(&text_of(w[1])).to_string(),
                "too_big" => i64::from($m::text_too_big(&text_of(w[1]))).to_string(),
                "full" => i64::from($m::tools_full(num(1))).to_string(),
                "more" => i64::from($m::tools_more(num(1), num(2), flag(3))).to_string(),
                "name" => i64::from($m::usable_tool_name(&text_of(w[1]))).to_string(),
                "keep" => $m::desc_keep(&text_of(w[1])).to_string(),
                "flags" => $m::tool_flags(num(1), num(2), num(3)).to_string(),
                op => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> (f64, u64, u64) {
            let iterations: u32;
            let start;
            let base = CUR.load(Ordering::Relaxed);
            match cell {
                "sse_payloads-L" => {
                    let text = sse_text(300_000);
                    iterations = 40;
                    PEAK.store(CUR.load(Ordering::Relaxed), Ordering::Relaxed);
                    ALLOCS.store(0, Ordering::Relaxed);
                    start = Instant::now();
                    for _ in 0..iterations { black_box($m::sse_payloads(black_box(&text), false, "", true)); }
                }
                "challenge_param-M" => {
                    let header = challenge_header();
                    iterations = 20_000;
                    PEAK.store(CUR.load(Ordering::Relaxed), Ordering::Relaxed);
                    ALLOCS.store(0, Ordering::Relaxed);
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($m::challenge_param(black_box(&header), black_box(i64::from(i & 1))).bytes().len());
                    }
                }
                "one_line-M" => {
                    let text = "  first line of a long message\r\n\twith    gaps \u{3000} and \u{d55c}\u{ae00} text\n".repeat(30);
                    iterations = 20_000;
                    PEAK.store(CUR.load(Ordering::Relaxed), Ordering::Relaxed);
                    ALLOCS.store(0, Ordering::Relaxed);
                    start = Instant::now();
                    for _ in 0..iterations { black_box($m::one_line(black_box(&text), 300).bytes().len()); }
                }
                "usable_tool_name-S" => {
                    iterations = 5_000_000;
                    PEAK.store(CUR.load(Ordering::Relaxed), Ordering::Relaxed);
                    ALLOCS.store(0, Ordering::Relaxed);
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($m::usable_tool_name(black_box(if i & 1 == 0 { "mcp__server__list_files" } else { "read\u{a0}file" })));
                    }
                }
                "status_failure_code-S" => {
                    iterations = 5_000_000;
                    PEAK.store(CUR.load(Ordering::Relaxed), Ordering::Relaxed);
                    ALLOCS.store(0, Ordering::Relaxed);
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($m::status_failure_code(black_box(401 + i64::from(i & 3)), black_box(i & 4 == 0),
                            black_box(i & 8 == 0), black_box(i & 16 == 0), black_box(i & 32 == 0)));
                    }
                }
                other => panic!("unknown cell {other}"),
            }
            let ns = start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations);
            let heap = PEAK.load(Ordering::Relaxed).saturating_sub(base) as u64;
            (ns, ALLOCS.load(Ordering::Relaxed) / u64::from(iterations), heap)
        }
    };
}

lane!(hand, hand_case, hand_bench);
lane!(sol, pruv_case, pruv_bench);

fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// About `bytes` of SSE text: many small `data:` lines (some with a leading space, some without), blank lines that
// dispatch, comment and `event:` lines, and CRLF / LF / CR terminators mixed.
fn sse_text(bytes: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut out = String::with_capacity(bytes + 256);
    let mut n = 0u32;
    while out.len() < bytes {
        let r = xs(&mut s);
        match r % 7 {
            0 => out.push_str(": keep-alive"),
            1 => out.push_str("event: message"),
            2 => out.push_str(&format!("data:{{\"jsonrpc\":\"2.0\",\"id\":{n},\"result\":{{}}}}")),
            3 => out.push_str("data:"),
            _ => out.push_str(&format!("data: {{\"n\":{n},\"t\":\"\u{d55c}\u{ae00}\"}}")),
        }
        n += 1;
        out.push_str(match (r >> 8) % 3 { 0 => "\r\n", 1 => "\n", _ => "\r" });
        if (r >> 16) % 3 == 0 { out.push_str(match (r >> 24) % 3 { 0 => "\r\n", 1 => "\n", _ => "\r" }); }
    }
    out
}

// A long WWW-Authenticate header: several challenges, long quoted values, `scope` and `error` late in the text.
fn challenge_header() -> String {
    let mut h = String::from("Bearer realm=\"mcp\", resource_metadata=\"https://example.com/.well-known/oauth-protected-resource\"");
    for i in 0..40 { h.push_str(&format!(", error_description{i}=\"the access token is missing or has expired {i}\"")); }
    h.push_str(", scope=\"read write\tadmin  files:read files:write\", error=\"insufficient_scope\"");
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "bench") {
        let bench = match args[2].as_str() { "hand" => hand_bench, "pruv" => pruv_bench, _ => panic!("unknown lane") };
        let (ns, allocs, heap) = bench(&args[3]);
        println!("{} {} {} {}", ns, peak_kib(), allocs, heap);
        return;
    }
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
