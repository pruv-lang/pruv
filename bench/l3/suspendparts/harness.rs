#![allow(dead_code, unused_imports)]
// LMAP-AS harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <tabs> <bytes>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `Vec<i64>` / `Vec<bool>` entry param is
// `&Vec<_>` on rs/rust and `&PruvOwned<_>` on rs/llvm (and the `Vec<i64>` result likewise), so run.py fills the SOLGLUE slot
// with the builders and the OUTIMPL slot with the llvm result impl.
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

// The int list result on a lane, as a plain Vec.
trait Ints { fn ints(self) -> Vec<i64>; }
impl Ints for Vec<i64> { fn ints(self) -> Vec<i64> { self } }
@OUTIMPL@

// hand: the slices are built as Vecs and passed as `&[_]`
fn hand_i(v: &[i64]) -> Vec<i64> { v.to_vec() }
fn hand_b(v: &[bool]) -> Vec<bool> { v.to_vec() }
@SOLGLUE@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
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

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn ints(&mut self) -> Vec<i64> { let n = self.int(); (0..n).map(|_| self.int()).collect() }
    fn bools(&mut self) -> Vec<bool> { let n = self.int(); (0..n).map(|_| self.int() != 0).collect() }
}

fn show_ints(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// One case on one lane: `$m` the module, `$i` / `$b` its list builders. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $i:ident, $b:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => format!("{},{},{},{},{},{}", $m::default_budget(), $m::default_after_ms(), $m::default_idle_ms(),
                $m::retry_ms(), $m::reply_part_min(), $m::reply_part_size()),
            "E" => {
                // each env value as the host reads it, `std::env::var(..).ok()`: None when unset
                let mut env = || { let set = t.int() != 0; let raw = unhex(t.next()); if set { Some(raw) } else { None } };
                let (b, a, i) = (env(), env(), env());
                let c = $m::suspend_config(&b, &a, &i);
                format!("{},{},{}", c.budget, c.after_ms, c.idle_ms)
            }
            "P" => {
                let lu = t.ints();
                let ag = t.bools();
                let bl = t.bools();
                let (budget, after, idle, now) = (t.int(), t.int(), t.int(), t.int());
                let (lu, ag, bl) = ($i(&lu), $b(&ag), $b(&bl));
                let s = $m::plan_suspend_suspend(&lu, &ag, &bl, budget, after, idle, now).ints();
                let r = $m::plan_suspend_recheck_at(&lu, &ag, &bl, budget, after, idle, now);
                format!("{}|{}", show_ints(&s), match r { None => "-".to_string(), Some(v) => v.to_string() })
            }
            "R" => {
                let id = unhex(t.next());
                let text = text_of(t.next());
                let some = $m::reply_parts_some(&id, &text);
                let parts = $m::reply_parts_list(&id, &text);
                if some { format!("S{}|{}", parts.len(), parts.join("\x01")) } else { format!("N{}", parts.len()) }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` tabs: lastUsed spread over two hours before `now` with ties, a third agent, one in seven blocked.
struct Tabs { lu: Vec<i64>, ag: Vec<bool>, bl: Vec<bool>, now: i64 }
fn tabs(n: usize) -> Tabs {
    let now: i64 = 1_800_000_000_000;
    Tabs {
        lu: (0..n).map(|k| now - ((k as i64 * 7919) % 7_200_000) / 10 * 10).collect(),
        ag: (0..n).map(|k| k % 3 == 1).collect(),
        bl: (0..n).map(|k| k % 7 == 3).collect(),
        now,
    }
}
// `bytes` of reply text: Markdown-ish ASCII with quotes, backslashes and new lines, some Hangul and an emoji per line.
fn reply_text(bytes: usize) -> String {
    let line = "Step 3: run `npm test -- --grep \"tab\"` in C:\\work\\app; 결과를 확인한다 ✅ 🚀 then {\"ok\": true}\n";
    let mut s = String::with_capacity(bytes + line.len());
    while s.len() < bytes { s.push_str(line); }
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $i:ident, $b:ident, $tb:expr, $txt:expr, $reps_p:expr, $reps_r:expr, $tag:literal) => {{
        let tb: &'static Tabs = $tb;
        let txt: &'static String = $txt;
        let (rp, rr): (usize, usize) = ($reps_p, $reps_r);
        let lu = Box::leak(Box::new($i(&tb.lu)));
        let ag = Box::leak(Box::new($b(&tb.ag)));
        let bl = Box::leak(Box::new($b(&tb.bl)));
        let env: &'static [Option<String>; 3] = Box::leak(Box::new([Some(" 12 ".to_string()), Some("300000".to_string()), None]));
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("plan_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for r in 0..rp {
                    let s = $m::plan_suspend_suspend(black_box(&*lu), &*ag, &*bl, 5, 300_000, 900_000, tb.now + r as i64).ints();
                    let at = $m::plan_suspend_recheck_at(black_box(&*lu), &*ag, &*bl, 5, 300_000, 900_000, tb.now + r as i64);
                    sum += s.len() as u64 + s.last().copied().unwrap_or(0) as u64 + at.unwrap_or(0) as u64;
                }
                sum
            })),
            (format!("parts_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..rr {
                    let parts = $m::reply_parts_list(black_box("reply-01J9ZK"), black_box(txt.as_str()));
                    sum += parts.len() as u64 + parts.iter().map(|p| p.len() as u64).sum::<u64>();
                }
                sum
            })),
            // suspend_config on env values as `std::env::var(..).ok()` gives them: set with spaces, set, unset
            (format!("config_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for r in 0..100_000 {
                    let k = r % 3;
                    let c = $m::suspend_config(black_box(&env[k]), black_box(&env[(k + 1) % 3]), black_box(&env[(k + 2) % 3]));
                    sum += (c.budget + c.after_ms + c.idle_ms) as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, n: usize, bytes: usize) {
    let tb: &'static Tabs = Box::leak(Box::new(tabs(n)));
    let txt: &'static String = Box::leak(Box::new(reply_text(bytes)));
    // repeat the small cells so one round is about as long as the large one
    let (rp, rr) = ((100_000 / n).max(1), (8_388_608 / bytes).max(1));
    // hand and Pruv alternate: plan_hand, plan_pruv, parts_hand, parts_pruv, config_hand, config_pruv
    let all: Vec<_> = lanes!(hand, hand_i, hand_b, tb, txt, rp, rr, "hand").into_iter()
        .zip(lanes!(sol, sol_i, sol_b, tb, txt, rp, rr, "pruv")).flat_map(|(h, p)| [h, p]).collect();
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
        let calls = if name.starts_with("plan") { rp } else if name.starts_with("config") { 100_000 } else { rr };
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}t/{bytes}b\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_i, hand_b, line), case!(sol, sol_i, sol_b, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <tabs> <bytes>"),
    }
}
