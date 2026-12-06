#![allow(dead_code, unused_imports)]
// The same case protocol as judge.mjs, with host projections and loops.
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
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).to_string() }

struct Input<'a>(std::str::Split<'a, char>);

impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn text(&mut self) -> String { text(self.word()) }
    fn string(&mut self) -> Option<String> {
        match self.word() {
            "~" | "?" => None,
            w => Some(text(w)),
        }
    }
}

fn flag(bits: i64, mask: i64) -> bool { bits & mask != 0 }
fn optional(s: Option<&str>) -> String { s.map_or_else(|| "~".into(), |s| hex(s.as_bytes())) }

macro_rules! user {
    ($port:ident, $input:ident) => {{
        let flags = $input.int();
        let (is_user, is_meta, is_side, task) = (flag(flags, 1), flag(flags, 2), flag(flags, 4), flag(flags, 8));
        match $input.word() {
            "s" => {
                let content = $input.text();
                $port::human_string(is_user, is_meta, is_side, task, &content).then_some(content)
            }
            "b" => {
                let count = $input.int();
                let mut kinds = Vec::with_capacity(count as usize);
                let mut texts = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    match $input.int() {
                        1 => { kinds.push(1); texts.push($input.text()); }
                        2 => { kinds.push(2); texts.push(String::new()); }
                        _ => { kinds.push(0); texts.push(String::new()); }
                    }
                }
                let human = $port::human_blocks(is_user, is_meta, is_side, task, &kinds, &texts);
                assert!(human.found || human.text.bytes().is_empty());
                human.found.then_some(human.text)
            }
            "n" | "m" => None,
            mode => panic!("bad user content mode {mode}"),
        }
    }};
}

fn title_fields(input: &mut Input<'_>) -> (i64, String, String) {
    (input.int(), input.string().unwrap_or_default(), input.string().unwrap_or_default())
}

macro_rules! dispatch {
    ($port:ident, $line:expr) => {{
        let mut input = Input($line.split(' '));
        let output = match input.word() {
            "O" => {
                let max = input.int();
                hex($port::one_line(&input.text(), max).bytes())
            }
            "D" => tf($port::dropped_user(&input.text())),
            "P" => {
                let folder = input.text();
                let fixed = input.string().unwrap_or_default();
                hex($port::project_name(&folder, &fixed).bytes())
            }
            "N" => tf($port::plain_name(&input.text())),
            "E" => {
                let task = input.int() == 1;
                tf($port::engine_line(task, &input.text()))
            }
            "U" => optional(user!($port, input).as_deref()),
            "H" => {
                let mut title = None;
                let mut cwd = None;
                let mut entry = None;
                for _ in 0..input.int() {
                    if input.word() != "+" { continue; }
                    let line_cwd = input.string();
                    let line_entry = input.string();
                    let human = user!($port, input);
                    let bits = $port::head_step(title.is_some(), cwd.is_some(), entry.is_some(),
                        line_cwd.is_some(), line_entry.is_some(), human.as_ref().is_some_and(|s| !s.is_empty()));
                    if flag(bits, 1) { title = Some(hex($port::one_line(human.as_deref().unwrap(), 120).bytes())); }
                    if flag(bits, 2) { cwd = line_cwd; }
                    if flag(bits, 4) { entry = line_entry; }
                    if flag(bits, 8) { break; }
                }
                format!("{},{},{}", title.as_deref().unwrap_or("~"), optional(cwd.as_deref()), optional(entry.as_deref()))
            }
            "T" => {
                let mut ranks = Vec::new();
                let mut titles = Vec::new();
                for _ in 0..input.int() {
                    if input.word() != "+" { continue; }
                    let (kind, first, second) = title_fields(&mut input);
                    let _timestamp = input.word(); // lastAt is a host decision.
                    let picked = $port::title_pick(kind, &first, &second);
                    ranks.push(picked.rank);
                    titles.push(if picked.field == 1 { first } else { second });
                }
                let index = $port::tail_pick(&ranks);
                if index < 0 { "~".into() } else { hex($port::one_line(&titles[index as usize], 120).bytes()) }
            }
            "I" => {
                let (kind, first, second) = title_fields(&mut input);
                let picked = $port::title_pick(kind, &first, &second);
                format!("{},{}", picked.rank, picked.field)
            }
            "V" => {
                let current = input.int();
                let (kind, first, second) = title_fields(&mut input);
                let picked = $port::title_pick(kind, &first, &second);
                tf($port::title_take(picked.rank, current))
            }
            "A" => {
                let flags = input.int();
                let model = input.string().unwrap_or_default();
                $port::assistant_step(flag(flags, 1), flag(flags, 2), &model, flag(flags, 4)).to_string()
            }
            "R" => {
                let ranks: Vec<i64> = input.0.by_ref().map(|w| w.parse().unwrap()).collect();
                $port::tail_pick(&ranks).to_string()
            }
            "S" => {
                let f = input.int();
                $port::head_step(flag(f, 1), flag(f, 2), flag(f, 4), flag(f, 8), flag(f, 16), flag(f, 32)).to_string()
            }
            op => panic!("bad case operation {op}"),
        };
        output
    }};
}

fn case(line: &str) -> String {
    format!("{}\t{}", dispatch!(hand, line), dispatch!(sol, line))
}

fn median(mut times: Vec<u128>) -> u128 {
    times.sort_unstable();
    times[times.len() / 2]
}

fn perf(rounds: usize, cell: &str) {
    // M: a 1 KiB head; L: DROP_HEAD (8 KiB, tail.ts), JSON-like filler without braces.
    let (head_len, calls) = match cell { "M" => (1024, 10_000), "L" => (8192, 10_000), _ => panic!("bad cell {cell}") };
    let fill = |n: usize| "\"k\":\"v\",".repeat(n / 8 + 1)[..n].to_string();
    let user = "\"type\":\"user\"";
    let tool_prefix = "\"type\":\"user\", \"content\":[{";
    let tool_suffix = "\"type\":\"tool_result\"";
    let heads = [
        format!("{}{user}", fill(head_len - user.len())),
        format!("{tool_prefix}{}{tool_suffix}", fill(head_len - tool_prefix.len() - tool_suffix.len())),
    ];
    let texts = vec![" 첫 블록 ".into(), "".into(), String::new(), "😀 마지막 블록".into()];
    let kinds = [1, 1, 0, 1];
    let folders = ["/Users/user/테스트/😀-folder", "/srv/workspaces/worktree-2"];
    type Lane<'a> = (&'a str, Box<dyn Fn() -> u64 + 'a>);
    let mut lanes: Vec<Lane<'_>> = Vec::new();
    macro_rules! lanes {
        ($port:ident, $suffix:literal) => {
            lanes.push((concat!("dropped_user_", $suffix), Box::new(|| {
                (0..calls).map(|i| $port::dropped_user(black_box(&heads[i % 2])) as u64).sum()
            })));
            if cell == "M" {
                lanes.push((concat!("human_blocks_", $suffix), Box::new(|| {
                    (0..100_000).map(|i| {
                        let got = $port::human_blocks(true, false, false, black_box(i % 2 == 0),
                            black_box(&kinds), black_box(&texts));
                        got.text.bytes().len() as u64 + got.found as u64
                    }).sum()
                })));
            }
            if cell == "L" {
                lanes.push((concat!("project_name_", $suffix), Box::new(|| {
                    (0..1_000_000).map(|i| {
                        $port::project_name(black_box(folders[i % 2]), black_box("")).bytes().len() as u64
                    }).sum()
                })));
            }
        };
    }
    lanes!(hand, "hand");
    lanes!(sol, "pruv");
    let pairs = lanes.len() / 2;
    for k in 0..pairs {
        let pair = [&lanes[k], &lanes[k + pairs]];
        let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut allocs = [0u64; 2];
        let mut sums = [0u64; 2];
        for (_, run) in pair { black_box(run()); }
        for r in 0..rounds {
            for offset in 0..2 {
                let j = (r + offset) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let start = Instant::now();
                sums[j] = black_box((pair[j].1)());
                let elapsed = start.elapsed().as_nanos();
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
                times[j].push(elapsed);
            }
        }
        for (j, elapsed) in times.into_iter().enumerate() {
            let (name, m, al, sum) = (pair[j].0, median(elapsed), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let lines = std::fs::read_to_string(&args[2]).unwrap();
            for line in lines.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
