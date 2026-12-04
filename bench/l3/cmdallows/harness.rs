#![allow(dead_code, unused_imports)]
// LMAP-AM harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `Vec<CommandAllow>` is `Vec<sol::CommandAllow>` on
// rs/rust and `PruvOwned<sol::pruv_elements::CommandAllow>` (String fields as `PruvOwned<u8>`) on rs/llvm, so run.py
// fills the glue placeholder below with the `SolList` type and its AllowList impl.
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

// One parsed list item (the driver's form).
#[derive(Clone)]
struct Item { id: String, engine: String, tool: String, command: String, cwd: String, at: String, from: i64 }

fn hx(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// A list as the judge prints it: `L` then items `;`-joined, an item its six text fields as `.hex` then `:from`.
fn show_item(f: [&[u8]; 6], from: i64) -> String {
    let mut s = String::new();
    for x in f { s.push('.'); s.push_str(&hx(x)); }
    format!("{s}:{from}")
}

trait AllowList: Sized {
    fn build(items: &[Item]) -> Self;
    fn show(&self) -> String;
    fn n(&self) -> usize;
}

impl AllowList for Vec<hand::CommandAllow> {
    fn build(items: &[Item]) -> Self {
        items.iter().map(|i| hand::CommandAllow { id: i.id.clone(), engine: i.engine.clone(), tool: i.tool.clone(),
            command: i.command.clone(), cwd: i.cwd.clone(), at: i.at.clone(), from: i.from }).collect()
    }
    fn show(&self) -> String {
        "L".to_string() + &self.iter().map(|a| show_item([a.id.as_bytes(), a.engine.as_bytes(), a.tool.as_bytes(),
            a.command.as_bytes(), a.cwd.as_bytes(), a.at.as_bytes()], a.from)).collect::<Vec<_>>().join(";")
    }
    fn n(&self) -> usize { self.len() }
}

@SOLGLUE@

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn items(&mut self) -> Vec<Item> {
        let n = self.int();
        (0..n).map(|_| Item { id: self.text(), engine: self.text(), tool: self.text(), command: self.text(),
            cwd: self.text(), at: self.text(), from: self.int() }).collect()
    }
}

// One case on one lane: `$m` the module, `$l` its list type.
macro_rules! case {
    ($m:ident, $l:ty, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "K" => {
                let a: Vec<String> = (0..8).map(|_| t.text()).collect();
                $m::same_command_allow_key(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7]).to_string()
            }
            "R" => { let s = t.text(); let o = t.text(); $m::repeatable_command(&s, &o).to_string() }
            "F" => {
                let list = <$l>::build(&t.items());
                let k: Vec<String> = (0..4).map(|_| t.text()).collect();
                $m::find_command_allow(&list, &k[0], &k[1], &k[2], &k[3]).to_string()
            }
            "A" => {
                let list = <$l>::build(&t.items());
                let k: Vec<String> = (0..6).map(|_| t.text()).collect();
                let from = t.int();
                $m::add_command_allow(&list, &k[0], &k[1], &k[2], &k[3], &k[4], &k[5], from).show()
            }
            "X" => {
                let list = <$l>::build(&t.items());
                let id = t.text();
                format!("{}|{}", $m::remove_command_allow_items(&list, &id).show(), $m::remove_command_allow_removed(&list, &id))
            }
            "G" => {
                let list = <$l>::build(&t.items());
                let is_int = t.int() != 0;
                let off = t.int();
                let next = $m::command_allow_page_next_offset(&list, is_int, off);
                format!("{}|{}|{}", $m::command_allow_page_items(&list, is_int, off).show(),
                    $m::command_allow_page_total(&list, is_int, off), if next < 0 { "-".to_string() } else { next.to_string() })
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn item(k: usize, at: usize) -> Item {
    Item { id: format!("allow-{k:08}"), engine: ["codex", "claude", "grok"][k % 3].to_string(),
           tool: ["bash", "powershell", "exec"][k % 3].to_string(), command: format!("npm run test -- --grep case{k} && echo done"),
           cwd: format!("/Users/someone/Projects/app{}", k % 7), at: format!("2026-12-04T{:02}:{:02}:{:02}.{:03}Z",
           (at / 3600000) % 24, (at / 60000) % 60, (at / 1000) % 60, at % 1000), from: (k % 3) as i64 }
}

struct Inputs { big: Vec<Item>, full: Vec<Item>, adds: Vec<Item>, cmds: Vec<String> }

fn inputs(n: usize) -> Inputs {
    Inputs {
        big: (0..n).map(|k| item(k, (k * 7919) % 86400000)).collect(),
        full: (0..50).map(|k| item(k, (k * 104729) % 86400000)).collect(),
        adds: (0..n).map(|k| item(1000000 + k, 50 * 1000 + k)).collect(),
        cmds: (0..n).map(|k| format!("git log --oneline -n {k} -- src/backend/command-allows.ts | head -{}", k % 50)).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $l:ty, $it:expr, $n:expr, $tag:literal) => {{
        let it: &'static Inputs = $it;
        let n: usize = $n;
        let big: &'static $l = Box::leak(Box::new(<$l>::build(&it.big)));
        let last = &it.big[n - 1];
        let mid = &it.big[n / 2].id;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("find_{}", $tag), Box::new(move || $m::find_command_allow(black_box(big), &last.engine, &last.tool,
                &last.command, &last.cwd) as u64)),
            (format!("add_{}", $tag), Box::new(move || {
                let mut list = <$l>::build(&it.full);
                for a in it.adds.iter() {
                    list = $m::add_command_allow(black_box(&list), &a.id, &a.engine, &a.tool, &a.command, &a.cwd, &a.at, a.from);
                }
                list.n() as u64
            })),
            (format!("remove_{}", $tag), Box::new(move || $m::remove_command_allow_items(black_box(big), mid).n() as u64
                + $m::remove_command_allow_removed(black_box(big), mid) as u64)),
            (format!("page_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let mut off = 0i64;
                loop {
                    sum += $m::command_allow_page_items(black_box(big), true, off).n() as u64
                        + $m::command_allow_page_total(big, true, off) as u64;
                    let next = $m::command_allow_page_next_offset(big, true, off);
                    if next < 0 { break; }
                    off = next;
                }
                sum
            })),
            (format!("repeat_{}", $tag), Box::new(move || (0..n).map(|k| $m::repeatable_command(black_box(&it.cmds[k]),
                &it.cmds[k]) as u64).sum())),
        ];
        v
    }};
}

fn perf(rounds: usize, n: usize) {
    let it: &'static Inputs = Box::leak(Box::new(inputs(n)));
    let mut all = lanes!(hand, Vec<hand::CommandAllow>, it, n, "hand");
    all.extend(lanes!(sol, SolList, it, n, "pruv"));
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
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, Vec<hand::CommandAllow>, line), case!(sol, SolList, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
