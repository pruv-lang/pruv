#![allow(dead_code, unused_imports)]
// LMAP-BB harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <rows>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. On rs/llvm a `Vec<i64>` / `Vec<bool>` / `String`
// result is a `PruvOwned<_>`, so run.py fills the OUTIMPL slot with those `Plain` impls.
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

// A result on a lane as a plain Rust value.
trait Plain<T> { fn plain(self) -> T; }
impl Plain<Vec<i64>> for Vec<i64> { fn plain(self) -> Vec<i64> { self } }
impl Plain<Vec<bool>> for Vec<bool> { fn plain(self) -> Vec<bool> { self } }
impl Plain<String> for String { fn plain(self) -> String { self } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }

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
    fn ints(&mut self) -> Vec<i64> { let n = self.int(); (0..n).map(|_| self.int()).collect() }
    fn bools(&mut self) -> Vec<bool> { let n = self.int(); (0..n).map(|_| self.int() != 0).collect() }
}

fn show_ints(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }
// cpu: `NaN` or the f64 bits in hex (judge.mjs prints the same)
fn show_cpu(v: &[f64]) -> String {
    v.iter().map(|x| if x.is_nan() { "NaN".to_string() } else { format!("{:016x}", x.to_bits()) }).collect::<Vec<_>>().join(",")
}
fn show_texts(v: &[String]) -> String { v.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",") }

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "M" => format!("{}|{}", $m::months().join(","), $m::ticks_at_epoch()),
            "N" => {
                let text = text_of(t.next());
                let s: String = $m::normalize_start(&text).plain();
                hex(&s)
            }
            "S" => {
                let o = text_of(t.next());
                let pid: Vec<i64> = $m::ps_pid(&o).plain();
                let ppid: Vec<i64> = $m::ps_ppid(&o).plain();
                let pgid: Vec<i64> = $m::ps_pgid(&o).plain();
                let mem: Vec<i64> = $m::ps_memory(&o).plain();
                let cpu = $m::ps_cpu(&o);
                let st = $m::ps_start_text(&o);
                format!("{}|{}|{}|{}|{}|{}", show_ints(&pid), show_ints(&ppid), show_ints(&pgid), show_cpu(&cpu),
                    show_ints(&mem), show_texts(&st))
            }
            "W" => {
                let o = text_of(t.next());
                let pid: Vec<i64> = $m::win_pid(&o).plain();
                let ppid: Vec<i64> = $m::win_ppid(&o).plain();
                let mem: Vec<i64> = $m::win_memory(&o).plain();
                let ch: Vec<bool> = $m::win_cpu_has(&o).plain();
                let cpu: Vec<i64> = $m::win_cpu(&o).plain();
                let sh: Vec<bool> = $m::win_start_has(&o).plain();
                let st: Vec<i64> = $m::win_start(&o).plain();
                let cpu: Vec<String> = ch.iter().zip(&cpu).map(|(h, c)| if *h { c.to_string() } else { "-".into() }).collect();
                let st: Vec<String> = sh.iter().zip(&st).map(|(h, c)| if *h { c.to_string() } else { "-".into() }).collect();
                format!("{}|{}|{}|{}|{}", show_ints(&pid), show_ints(&ppid), cpu.join(","), show_ints(&mem), st.join(","))
            }
            "T" => {
                let text = text_of(t.next());
                if $m::proc_stat_has(&text) {
                    format!("{},{}", $m::proc_stat_start(&text), $m::proc_stat_ticks(&text))
                } else {
                    "-".to_string()
                }
            }
            "I" => {
                let pids = t.ints();
                let ppids = t.ints();
                format!("{}|{}|{}", show_ints(&$m::child_index_keys(&pids, &ppids)),
                    show_ints(&$m::child_index_ends(&pids, &ppids)), show_ints(&$m::child_index_rows(&pids, &ppids)))
            }
            "U" => {
                let root = t.int();
                let pids = t.ints();
                let ppids = t.ints();
                let starts = t.ints();
                let has = t.bools();
                show_ints(&$m::subtree_of(root, &pids, &ppids, &starts, &has))
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` rows of a macOS `ps -ax -o pid=,ppid=,pgid=,pcpu=,rss=,lstart=` table, the same rows as a Windows table and the
// /proc stat line of one process; the subtree of pid 1 over the rows (a tree of fan-out 8, a start for every row).
struct Table { ps: String, win: String, stat: String, pids: Vec<i64>, ppids: Vec<i64>, starts: Vec<i64>, has: Vec<bool> }
fn table(n: usize) -> Table {
    let mut ps = String::new();
    let mut win = String::new();
    let (mut pids, mut ppids, mut starts, mut has) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..n {
        let pid = k as i64 + 1;
        let ppid = if k == 0 { 0 } else { (k as i64 - 1) / 8 + 1 };
        let day = 1 + k % 28;
        ps.push_str(&format!("{pid:>5} {ppid:>5} {pid:>5} {:>4}.{} {:>8} Sat Nov {day:>2} 10:{:02}:{:02} 2026\n",
            k % 97, k % 10, 1000 + k * 37 % 900000, k % 60, k * 7 % 60));
        win.push_str(&format!("{pid},{ppid},{},{},{}\r\n", 4096 * (k + 3), 639000000000000000u64 + k as u64 * 10_000_123,
            if k % 5 == 0 { String::new() } else { (k % 400).to_string() }));
        pids.push(pid);
        ppids.push(ppid);
        starts.push(1_800_000_000_000 + k as i64);
        has.push(k % 11 != 5);
    }
    let stat = "12345 (Web Content (pid) x) S 1 12345 12345 0 -1 4194560 92819 0 0 0 1834 917 0 0 20 0 31 0 98123 2147483648 54321 18446744073709551615 0 0 0 0 0 0 0 4096 0 0 0 0 17 3 0 0 0 0 0\n".to_string();
    Table { ps, win, stat, pids, ppids, starts, has }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $tb:expr, $tag:literal) => {{
        let tb: &'static Table = $tb;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("ps_{}", $tag), Box::new(move || {
                let a: Vec<i64> = $m::ps_pid(black_box(&tb.ps)).plain();
                let c = $m::ps_cpu(black_box(&tb.ps));
                let s = $m::ps_start_text(black_box(&tb.ps));
                a.len() as u64 + a.last().copied().unwrap_or(0) as u64 + c.len() as u64 + s.iter().map(|x| x.len() as u64).sum::<u64>()
            })),
            (format!("win_{}", $tag), Box::new(move || {
                let a: Vec<i64> = $m::win_pid(black_box(&tb.win)).plain();
                let s: Vec<i64> = $m::win_start(black_box(&tb.win)).plain();
                a.len() as u64 + s.last().copied().unwrap_or(0) as u64
            })),
            (format!("stat_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..tb.pids.len() {
                    sum += $m::proc_stat_ticks(black_box(&tb.stat)) as u64 + $m::proc_stat_start(black_box(&tb.stat)) as u64;
                }
                sum
            })),
            (format!("tree_{}", $tag), Box::new(move || {
                let s = $m::subtree_of(1, black_box(&tb.pids), &tb.ppids, &tb.starts, &tb.has);
                s.len() as u64 + s.last().copied().unwrap_or(0) as u64
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, n: usize) {
    let tb: &'static Table = Box::leak(Box::new(table(n)));
    let mut all = lanes!(hand, tb, "hand");
    all.extend(lanes!(sol, tb, "pruv"));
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
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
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
        _ => panic!("usage: cases <file> | perf <rounds> <rows>"),
    }
}
