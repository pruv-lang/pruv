#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EC / LMAP-YA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both
// lanes (cells: M = url_spans over 1 KiB, L = url_spans over 1 MiB, D = the input decision of 100,000 calls over a
// 20-step run). The compiled Pruv module and hand Rust are the SOL / HAND path slots. The case lines are the packet
// form; enums and records exist on both sides of this file only. Encodings as judge.mjs: a text is `-` for '', else the
// hex of its UTF-8 bytes; an enum is its word; lists are `,` joined, `-` when empty.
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
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".into() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn words(s: &str) -> Vec<&str> { if s == "-" { Vec::new() } else { s.split(',').collect() } }
fn joined(v: &[String]) -> String { if v.is_empty() { "-".into() } else { v.join(",") } }
fn bit(b: bool) -> &'static str { if b { "1" } else { "0" } }

// the enum words of the case lines
macro_rules! op {
    ($m:ident, $w:expr) => {
        match $w {
            "click" => $m::Op::Other, "evaluate" => $m::Op::Evaluate, "drag" => $m::Op::Drag, "type" => $m::Op::Type,
            "dialog" => $m::Op::Dialog, "fill" => $m::Op::Fill, "open" => $m::Op::Open,
            "navigate" => $m::Op::Navigate, "run" => $m::Op::Run, x => panic!("op {x}"),
        }
    };
}
macro_rules! key {
    ($m:ident, $w:expr) => {
        match $w {
            "unlisted" => $m::Key::Unlisted, "other" => $m::Key::Other, "expression" => $m::Key::Expression,
            "from" => $m::Key::From, "to" => $m::Key::To, "text" => $m::Key::Text, "html" => $m::Key::Html,
            "value" => $m::Key::Value, "values" => $m::Key::Values, "fields" => $m::Key::Fields,
            "url" => $m::Key::Url, "steps" => $m::Key::Steps, x => panic!("key {x}"),
        }
    };
}
macro_rules! vtype {
    ($m:ident, $w:expr) => {
        match $w {
            "string" => $m::VType::Str, "number" => $m::VType::Number, "boolean" => $m::VType::Boolean,
            "array" => $m::VType::Array, "object" => $m::VType::Object, "null" => $m::VType::Null,
            x => panic!("type {x}"),
        }
    };
}
macro_rules! form_word {
    ($m:ident, $f:expr) => {
        match $f {
            $m::Form::Omitted => "omitted", $m::Form::ScriptLength => "script", $m::Form::DragEntry => "drag",
            $m::Form::TextLength => "text", $m::Form::Count => "count", $m::Form::Fields => "fields",
            $m::Form::Url => "url", $m::Form::Steps => "steps", $m::Form::PlainText => "plain",
            $m::Form::KeptScalar => "kept", $m::Form::Dropped => "dropped",
        }
    };
}

macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let t = if w.len() > 1 && !matches!(w[0], "H" | "C" | "O" | "Z" | "T" | "G") { unhex(w[1]) } else { String::new() };
        let n = |i: usize| -> usize { w[i].parse().unwrap() };
        match w[0] {
            "N" => bit($m::secret_name(&t)).to_string(),
            "P" => bit($m::secret_pair(&t)).to_string(),
            "K" => match $m::nested_url_kind(&t) {
                None => "none", Some($m::Nested::Slash) => "slash", Some($m::Nested::Scheme) => "scheme",
            }.to_string(),
            "Q" => match $m::query_value(&t, &unhex(w[2])) {
                $m::QueryValue::Keep => "keep", $m::QueryValue::Hide => "hide",
                $m::QueryValue::NestedSlash => "slash", $m::QueryValue::NestedScheme => "scheme",
            }.to_string(),
            "H" => match $m::url_hide(w[1] == "1", w[2] == "1", w[3] == "1", n(4)) {
                $m::UrlHide::Stars => "stars".to_string(),
                $m::UrlHide::Length => "length".to_string(),
                $m::UrlHide::Show(user, fragment) => format!("show:{}:{}", bit(user), bit(fragment)),
            },
            "E" => bit($m::is_evaluate(&t)).to_string(),
            "U" => joined(&$m::url_spans(&t).iter().map(|s| format!("{},{}", s.start, s.end)).collect::<Vec<_>>()),
            "S" => $m::short_name(&t).to_string(),
            "C" => bit($m::plural(n(1))).to_string(),
            "O" => hex($m::omitted_text(if w[1] == "ko" { $m::Lang::Ko } else { $m::Lang::En }).as_bytes()),
            "I" => bit($m::detail_i18n(&t, &unhex(w[2]))).to_string(),
            "L" => $m::utf16_units(&t).to_string(),
            "X" => match $m::plain_cut(&t) { Some(end) => end.to_string(), None => "-".to_string() },
            "R" => format!("{} {}", bit($m::ref_kept(&t)), bit($m::selector_kept(&t))),
            "Z" => $m::run_step_cap(n(1)).to_string(),
            "T" => {
                let tool = unhex(w[2]);
                match $m::step_tool(w[1] == "1", &tool, vtype!($m, w[3])) {
                    $m::StepTool::Omitted => "omitted", $m::StepTool::KeptWithArgs => "args",
                    $m::StepTool::KeptNoArgs => "noargs",
                }.to_string()
            }
            // a tool with no spec: the host's lookup, no port call
            "G" if w[1] == "none" => "none".to_string(),
            "G" => {
                let keys: Vec<$m::Key> = words(w[2]).iter().map(|x| key!($m, *x)).collect();
                let types: Vec<$m::VType> = words(w[3]).iter().map(|x| vtype!($m, *x)).collect();
                let got = $m::input_forms(op!($m, w[1]), &keys, &types);
                let forms: Vec<String> = got.forms.iter().map(|f| form_word!($m, *f).to_string()).collect();
                format!("{}|{}", joined(&forms), got.dropped)
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `size` bytes of a browser result: page text with http(s) addresses (tails, query, user info, fragments), Korean, emoji
fn page(size: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let words = [
        "the", "page", "says", "결과", "목록입니다", "😀", "(see", "https://example.test/a?token=x&b=1.", "http://u:p@h.test/x#frag)",
        "HTTPS://A.TEST/B,", "<a href=\"https://x.test/y\">", "http:/no", "httpx://no", "'https://q.test/'", "\n", "\t",
        "https://a.test/?next=//b.test/c&code=9;", "ok.", "주소:", "http://", "http://.",
    ];
    let mut out = String::new();
    while out.len() < size {
        out.push_str(words[(xs(&mut s) % words.len() as u64) as usize]);
        out.push(' ');
    }
    while out.len() > size { out.pop(); }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// The input decision of one 20-step run, as the host asks it: the run call, the step cap, then per step the tool verdict
// and the field forms of its args (a type step: text; a fill step: value, values, fields; a navigate step: url).
macro_rules! decide {
    ($m:ident) => {{
        use $m::{Key as K, VType as V};
        let run_keys = vec![K::Steps];
        let run_types = vec![V::Array];
        let step_keys = [vec![K::Text, K::Other], vec![K::Value, K::Values, K::Fields, K::Unlisted], vec![K::Url]];
        let step_types = [vec![V::Str, V::Number], vec![V::Str, V::Array, V::Array, V::Str], vec![V::Str]];
        let step_ops = [$m::Op::Type, $m::Op::Fill, $m::Op::Navigate];
        let tools = ["browser_type", "browser_fill", "browser_navigate"];
        move || -> u64 {
            let mut sum = 0u64;
            for _ in 0..100_000 {
                sum += $m::input_forms(black_box($m::Op::Run), black_box(&run_keys), black_box(&run_types)).forms.len() as u64;
                let steps = $m::run_step_cap(black_box(20));
                for k in 0..steps {
                    let j = k % 3;
                    sum += $m::step_tool(black_box(true), black_box(tools[j]), black_box(V::Object)) as u64;
                    let f = $m::input_forms(black_box(step_ops[j]), black_box(&step_keys[j]), black_box(&step_types[j]));
                    sum += f.forms.iter().map(|x| *x as u64).sum::<u64>() + f.dropped as u64;
                }
            }
            sum
        }
    }};
}

fn perf(rounds: usize, cell: &str) {
    let mut lanes: Vec<(String, Box<dyn Fn() -> u64>)> = Vec::new();
    if cell == "D" {
        lanes.push(("decide_hand".into(), Box::new(decide!(hand))));
        lanes.push(("decide_pruv".into(), Box::new(decide!(sol))));
    } else {
        let (size, reps) = if cell == "M" { (1024usize, 20_000usize) } else { (1 << 20, 20usize) };
        let t: &'static str = Box::leak(page(size).into_boxed_str());
        lanes.push(("spans_hand".into(), Box::new(move || (0..reps).map(|_| hand::url_spans(black_box(t)).len() as u64).sum())));
        lanes.push(("spans_pruv".into(), Box::new(move || (0..reps).map(|_| sol::url_spans(black_box(t)).len() as u64).sum())));
    }
    // the hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut sums = [0u64, 0u64];
    let mut peaks = [0u64, 0u64];
    for j in 0..2 { black_box((lanes[j].1)()); }
    for r in 0..rounds {
        for o in 0..2 {
            let j = (r + o) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let t = Instant::now();
            sums[j] = black_box((lanes[j].1)());
            times[j].push(t.elapsed().as_nanos());
            allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            peaks[j] = peaks[j].max(PEAK.load(Ordering::Relaxed) - live);
        }
    }
    for j in 0..2 {
        let (name, m, al, sum) = (&lanes[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"peak_bytes\":{},\"check\":{sum}}}", peaks[j]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", case!(hand, line), case!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L|D>"),
    }
}
