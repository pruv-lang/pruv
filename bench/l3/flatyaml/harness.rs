#![allow(dead_code, unused_imports)]
// LMAP-BF harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. `Vec<String>` params and results are
// `&Vec<String>` / `Vec<String>` on both back ends; a `Vec<i64>` result is `PruvOwned<i64>` and a `String` result is
// `PruvOwned<u8>` on rs/llvm, so run.py fills the OUTIMPL slot with their impls.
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

// The int list / text result on a lane, as a plain Vec / String.
trait Ints { fn ints(self) -> Vec<i64>; }
impl Ints for Vec<i64> { fn ints(self) -> Vec<i64> { self } }
trait Str { fn s(self) -> String; }
impl Str for String { fn s(self) -> String { self } }
@OUTIMPL@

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

// a front as one entry per field -> the judge form; the items of key k are the ones it owns, in order
fn show_front(broken: bool, keys: &[String], kinds: &[i64], texts: &[String], items: &[String], owners: &[i64]) -> String {
    assert!(keys.len() == kinds.len() && keys.len() == texts.len() && items.len() == owners.len());
    let mut out = format!("B{}", broken as i32);
    for k in 0..keys.len() {
        if kinds[k] == 0 {
            out += &format!(";{}=T{}", hex(&keys[k]), hex(&texts[k]));
        } else {
            assert!(kinds[k] == 1 && texts[k].is_empty());
            let own: Vec<String> = (0..items.len()).filter(|&q| owners[q] == k as i64).map(|q| items[q].clone()).collect();
            out += &format!(";{}=L{}", hex(&keys[k]), list(&own));
        }
    }
    for q in 0..owners.len() {
        assert!(owners[q] >= 0 && (owners[q] as usize) < keys.len() && kinds[owners[q] as usize] == 1);
    }
    out
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "L" => {
                let rows: Vec<String> = (0..$m::place_count()).map(|k| format!("{}:{}", hex(&$m::place_path(k).s()), $m::place_shape(k))).collect();
                format!("{}|{}|{}|{}|{}|{}", rows.join(","), $m::detail_limit(), list(&$m::rule_file_names()),
                    list(&$m::rule_file_prefixes()), list(&$m::rule_dir_fragments()), list(&$m::rule_dir_prefixes()))
            }
            "P" => {
                let text = text_of(t.next());
                if $m::points_at_tool_rule(&text) { "1".to_string() } else { "0".to_string() }
            }
            "Y" => {
                let text = text_of(t.next());
                show_front($m::parse_flat_yaml_broken(&text), &$m::parse_flat_yaml_keys(&text), &$m::parse_flat_yaml_kinds(&text).ints(),
                    &$m::parse_flat_yaml_texts(&text), &$m::parse_flat_yaml_items(&text), &$m::parse_flat_yaml_owners(&text).ints())
            }
            "S" => {
                let raw = text_of(t.next());
                let body = hex(&$m::split_frontmatter_body(&raw).s());
                let keys = $m::split_frontmatter_keys(&raw);
                let kinds = $m::split_frontmatter_kinds(&raw).ints();
                let texts = $m::split_frontmatter_texts(&raw);
                let items = $m::split_frontmatter_items(&raw);
                let owners = $m::split_frontmatter_owners(&raw).ints();
                let broken = $m::split_frontmatter_broken(&raw);
                if $m::split_frontmatter_has_front(&raw) {
                    format!("F{}|{}", show_front(broken, &keys, &kinds, &texts, &items, &owners), body)
                } else {
                    // no front: the field entries must be empty
                    let stray = !keys.is_empty() || !items.is_empty() || broken;
                    format!("N{}|{}", if stray { "STRAY" } else { "" }, body)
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
                let d = $m::detail_of(kind, &text, &items).s();
                format!("{}|{}|{}|{}", hex(&$m::text_of(kind, &text).s()), list(&$m::list_of(kind, &text, &items)),
                    $m::flag_of(kind, &text) as i32, if d.is_empty() { "U".to_string() } else { hex(&d) })
            }
            "C" => {
                let text = text_of(t.next());
                format!("{}|{}|{}", list(&$m::split_inline_texts(&text)), hex(&$m::strip_comment_text(&text).s()),
                    hex(&$m::scalar_text(&text).s()))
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
                            sum += $m::split_frontmatter_has_front(t) as u64 + $m::split_frontmatter_body(t).s().len() as u64;
                            sum += $m::split_frontmatter_keys(t).len() as u64 + $m::split_frontmatter_kinds(t).ints().iter().sum::<i64>() as u64;
                            sum += $m::split_frontmatter_texts(t).iter().map(|x| x.len() as u64).sum::<u64>();
                            sum += $m::split_frontmatter_items(t).iter().map(|x| x.len() as u64).sum::<u64>();
                            sum += $m::split_frontmatter_owners(t).ints().iter().sum::<i64>() as u64 + $m::split_frontmatter_broken(t) as u64;
                        } else {
                            sum += $m::parse_flat_yaml_keys(t).len() as u64 + $m::parse_flat_yaml_kinds(t).ints().iter().sum::<i64>() as u64;
                            sum += $m::parse_flat_yaml_texts(t).iter().map(|x| x.len() as u64).sum::<u64>();
                            sum += $m::parse_flat_yaml_items(t).iter().map(|x| x.len() as u64).sum::<u64>();
                            sum += $m::parse_flat_yaml_owners(t).ints().iter().sum::<i64>() as u64 + $m::parse_flat_yaml_broken(t) as u64;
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

fn perf(rounds: usize, cell: &str) {
    let cell: &'static str = Box::leak(cell.to_string().into_boxed_str());
    let mut all = lanes!(hand, cell, "hand");
    all.extend(lanes!(sol, cell, "pruv"));
    for (name, calls, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
