#![allow(dead_code, unused_imports)]
// LMAP-BF harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// in alternation; `mem <cell> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the
// max RSS of that process).
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The only per-lane spellings are the front
// value (hand: the enum `FrontValue`; Pruv: the record `FrontValue { kind: ValueKind, text, items }`, LMAPPLAN212-G1)
// and the `Option` value param (hand `Option<&FrontValue>`; Pruv `&Option<FrontValue>`).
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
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

fn list(v: &[String]) -> String { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") }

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

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn texts(&mut self) -> Vec<String> { let n = self.int(); (0..n).map(|_| text_of(self.next())).collect() }
}

// a front value as (is a list, text, items)
macro_rules! parts {
    (hand, $v:expr) => {{
        match $v {
            hand::FrontValue::Text(text) => (false, text.as_str(), &[] as &[String]),
            hand::FrontValue::List(items) => (true, "", &items[..]),
        }
    }};
    (sol, $v:expr) => {{
        let v = $v;
        match v.kind {
            sol::ValueKind::Text => { assert!(v.items.is_empty()); (false, v.text.as_str(), &[] as &[String]) }
            sol::ValueKind::List => { assert!(v.text.as_str().is_empty()); (true, "", &v.items[..]) }
        }
    }};
}

// a case's (kind, text, items) as the lane's `Option<FrontValue>`; kind -1 is None
macro_rules! value {
    (hand, $kind:expr, $text:expr, $items:expr) => {{
        match $kind {
            -1 => None,
            0 => Some(hand::FrontValue::Text($text)),
            _ => Some(hand::FrontValue::List($items)),
        }
    }};
    (sol, $kind:expr, $text:expr, $items:expr) => {{
        match $kind {
            -1 => None,
            0 => Some(sol::FrontValue { kind: sol::ValueKind::Text, text: $text.into(), items: Vec::new() }),
            _ => Some(sol::FrontValue { kind: sol::ValueKind::List, text: String::new().into(), items: $items }),
        }
    }};
}

macro_rules! param {
    (hand, $v:ident) => { $v.as_ref() };
    (sol, $v:ident) => { &$v };
}

// the judge form of one front
macro_rules! show_front {
    ($m:ident, $f:expr) => {{
        let f = $f;
        let mut out = format!("B{}", f.broken as i32);
        for e in f.values.iter() {
            let (is_list, text, items) = parts!($m, &e.value);
            if is_list {
                out += &format!(";{}=L{}", hex(e.key.as_str()), list(items));
            } else {
                out += &format!(";{}=T{}", hex(e.key.as_str()), hex(text));
            }
        }
        out
    }};
}

macro_rules! shape_code {
    ($m:ident, $s:expr) => {{
        match $s {
            $m::RuleShape::File => 0,
            $m::RuleShape::Tree => 1,
            $m::RuleShape::FileOrTree => 2,
            $m::RuleShape::ModeTree => 3,
            $m::RuleShape::ModeFile => 4,
            $m::RuleShape::Aider => 5,
        }
    }};
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "L" => {
                let rows: Vec<String> = $m::rule_places().iter().map(|p| format!("{}:{}", hex(p.path.as_str()), shape_code!($m, &p.shape))).collect();
                format!("{}|{}|{}|{}|{}|{}", rows.join(","), $m::detail_limit(), list(&$m::rule_file_names()),
                    list(&$m::rule_file_prefixes()), list(&$m::rule_dir_fragments()), list(&$m::rule_dir_prefixes()))
            }
            "P" => {
                let text = text_of(t.next());
                if $m::points_at_tool_rule(&text) { "1".to_string() } else { "0".to_string() }
            }
            "Y" => {
                let text = text_of(t.next());
                show_front!($m, &$m::parse_flat_yaml(&text))
            }
            "S" => {
                let raw = text_of(t.next());
                let split = $m::split_frontmatter(&raw);
                let body = hex(split.body.as_str());
                match &split.front {
                    Some(f) => format!("F{}|{}", show_front!($m, f), body),
                    None => format!("N|{}", body),
                }
            }
            "A" => {
                let text = text_of(t.next());
                list(&$m::aider_reads(&text))
            }
            "V" => {
                let kind = t.int();
                let text = text_of(t.next());
                let items = t.texts();
                let v = value!($m, kind, text, items);
                let d = $m::detail_of(param!($m, v));
                format!("{}|{}|{}|{}", hex($m::text_of(param!($m, v)).as_str()), list(&$m::list_of(param!($m, v))),
                    $m::flag_of(param!($m, v)) as i32, match &d { None => "U".to_string(), Some(d) => hex(d.as_str()) })
            }
            "C" => {
                let text = text_of(t.next());
                let pieces = $m::split_inline(&text);
                let stripped = $m::strip_comment(&text);
                let scalar = $m::scalar(&text);
                let stripped: &str = &stripped;
                format!("{}|{}|{}", list(&pieces), hex(stripped), hex(scalar.as_str()))
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// A flat YAML text of about `bytes` with `keys` key lines and a block list of `items` items: quoted and plain values,
// ` #` comments, an inline list every 10th key, a `|` block every 50th, a repeated key every 100th, Hangul, CRLF ends.
fn yaml_text(bytes: usize, keys: usize, items: usize) -> String {
    let mut s = String::with_capacity(bytes + 1024);
    s.push_str("# rules\r\n");
    let mut k = 0;
    while k < keys {
        let name = if k % 100 == 99 { format!("key_{:05}", k - 50) } else { format!("key_{:05}", k) };
        if k % 50 == 49 {
            s.push_str(&format!("{name}: |\n  first line of the {k} block\n\n  둘째 줄 text\n"));
        } else if k % 10 == 9 {
            s.push_str(&format!("{name}: [alpha, 'beta, gamma', \"delta # not\", {k}] # list\n"));
        } else if k % 2 == 0 {
            s.push_str(&format!("{name}: \"a quoted value with spaces {k}\" # trailing comment\r\n"));
        } else {
            s.push_str(&format!("{name}: plain value 규칙 {k} and more words # note\n"));
        }
        k += 1;
    }
    s.push_str("read:\n");
    for q in 0..items {
        s.push_str(&format!("  - \"docs/rules/file-{q:05}.md\"\n"));
    }
    let mut j = 0;
    while s.len() < bytes {
        s.push_str(&format!("pad_{j}: filler text to reach the size of the cell\n"));
        j += 1;
    }
    s
}

fn front_text(bytes: usize, keys: usize, items: usize) -> String {
    format!("\u{feff}---\r\n{}---\r\n# Body\n\nRule body text.\n", yaml_text(bytes, keys, items))
}

// `n` paths: rule files, rule folders, Windows separators, upper case, and plain project files
fn paths(n: usize) -> Vec<String> {
    let pool = ["/Users/me/app/src/main.ts", "/Users/me/app/.cursor/rules/style.mdc", "C:\\Users\\me\\app\\.Windsurf\\Rules\\a.md",
        "/Users/me/app/.roo/rules-code/x.md", "/Users/me/app/.ROORULES-architect", "/Users/me/app/docs/GEMINI.md",
        "/Users/me/.codeium/windsurf/memories/global_rules.md", "/Users/me/app/node_modules/pkg/README.md",
        "/Users/me/app/.github/instructions/a.instructions.md", "/Users/me/projects/very/deep/folder/with/many/parts/file.txt"];
    (0..n).map(|k| pool[(k * 7) % pool.len()].to_string()).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// one perf lane: (name, calls per round, the round)
type Lane = (String, usize, Box<dyn Fn() -> u64>);

// every field of a front once, so both lanes are read the same way
macro_rules! front_sum {
    ($m:ident, $f:expr) => {{
        let f = $f;
        let mut sum = f.broken as u64;
        for (k, e) in f.values.iter().enumerate() {
            let (is_list, text, items) = parts!($m, &e.value);
            sum += 1 + is_list as u64 + text.len() as u64;
            for item in items {
                sum += item.len() as u64 + k as u64;
            }
        }
        sum
    }};
}

macro_rules! lanes {
    ($m:ident, $cell:expr, $tag:literal) => {{
        let cell: &'static str = $cell;
        let mut v: Vec<Lane> = Vec::new();
        match cell {
            "parse:M" | "parse:L" | "split:M" | "split:L" => {
                let large = cell.ends_with(":L");
                let (bytes, keys, items) = if large { (1 << 20, 10_000, 10_000) } else { (2048, 24, 12) };
                let split = cell.starts_with("split");
                let txt: &'static String = Box::leak(Box::new(if split { front_text(bytes, keys, items) } else { yaml_text(bytes, keys, items) }));
                let reps = if large { 1 } else { 500 };
                v.push((format!("{}_{}", if split { "split" } else { "parse" }, $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        let t = black_box(txt.as_str());
                        if split {
                            let r = $m::split_frontmatter(t);
                            sum += r.body.as_str().len() as u64;
                            if let Some(f) = &r.front {
                                sum += 1 + front_sum!($m, f);
                            }
                        } else {
                            sum += front_sum!($m, &$m::parse_flat_yaml(t));
                        }
                    }
                    sum
                })));
            }
            "points:M" | "points:L" => {
                let n = if cell.ends_with(":L") { 10_000 } else { 1 };
                let ps: &'static Vec<String> = Box::leak(Box::new(paths(n)));
                let reps = (10_000 / n).max(1);
                v.push((format!("points_{}", $tag), reps * n, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        for p in ps.iter() {
                            sum += $m::points_at_tool_rule(black_box(p.as_str())) as u64;
                        }
                    }
                    sum
                })));
            }
            c => panic!("bad cell {c}"),
        }
        v
    }};
}

fn all_lanes(cell: &str) -> Vec<Lane> {
    let cell: &'static str = Box::leak(cell.to_string().into_boxed_str());
    let mut all = lanes!(hand, cell, "hand");
    all.extend(lanes!(sol, cell, "pruv"));
    all
}

// hand and Pruv alternate round by round
fn perf(rounds: usize, cell: &str) {
    let all = all_lanes(cell);
    let mut times: Vec<Vec<u128>> = all.iter().map(|_| Vec::new()).collect();
    let mut sums: Vec<u64> = all.iter().map(|(_, _, f)| black_box(f())).collect();
    for _ in 0..rounds {
        for (j, (_, _, f)) in all.iter().enumerate() {
            let t = Instant::now();
            sums[j] = black_box(f());
            times[j].push(t.elapsed().as_nanos());
        }
    }
    for (j, (name, calls, _)) in all.iter().enumerate() {
        let m = median(times[j].clone());
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"check\":{}}}",
            m as f64 / *calls as f64, sums[j]);
    }
}

// one round of one lane: its allocations and peak heap above the inputs
fn mem(cell: &str, lane: &str) {
    let all = all_lanes(cell);
    let f = &all.iter().find(|l| l.0 == lane).expect("lane").2;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> | mem <cell> <lane>"),
    }
}
