#![allow(dead_code, unused_imports)]
// LMAP-CR harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (root.pruv on rs/rust; on rs/llvm root.pruv cut at the WIRE line plus
// wire_llvm.pruv). The hand Rust is @HAND@. @WIRE@ reads refusal_wire from Pruv: the WireText struct on rs/rust, the
// three per-field entries on rs/llvm. Text results are printed as hex, so any byte survives the line format.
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

fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn b(x: bool) -> u8 { x as u8 }
// An owned Pruv text result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl). Perf reads tlen in
// place, so the copy in text() is not timed.
trait Out { fn text(self) -> String; fn tlen(&self) -> usize; }
impl Out for String { fn text(self) -> String { self } fn tlen(&self) -> usize { self.len() } }
@OUTIMPL@

fn wire_pruv(reason: i64, used_ms: i64, used: &[i64], limits: &[i64]) -> (String, i64, i64) {
    @WIRE@
}

// R reason used_ms u0..u3 l0..l4 unlimited lang   refusal, continueText, refusalWire
// L unlimited limit lang                         limitText
// C lang                                         cardMissing
// B has l0..l4                                   budgetUnitOf
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let n = |k: usize| -> i64 { w[k].parse().unwrap() };
    match w[0] {
        "R" => {
            let (reason, ms) = (n(1), n(2));
            let used: Vec<i64> = (3..7).map(n).collect();
            let limits: Vec<i64> = (7..12).map(n).collect();
            let (unl, lang) = (n(12) == 1, n(13));
            let hw = hand::refusal_wire(reason, ms, &used, &limits);
            let h = format!("{} {} {} {} {}", hx(&hand::budget_refusal(reason, ms, &used, &limits, unl, lang)),
                hx(&hand::budget_continue_text(reason, ms, &used, &limits, unl, lang)), hx(&hw.key), hw.used, hw.limit);
            let pw = wire_pruv(reason, ms, &used, &limits);
            let p = format!("{} {} {} {} {}", hx(&sol::budget_refusal(reason, ms, &used, &limits, unl, lang).text()),
                hx(&sol::budget_continue_text(reason, ms, &used, &limits, unl, lang).text()), hx(&pw.0), pw.1, pw.2);
            format!("{h}\t{p}")
        }
        "L" => {
            let (unl, limit, lang) = (n(1) == 1, n(2), n(3));
            format!("{}\t{}", hx(&hand::limit_text(unl, limit, lang)), hx(&sol::limit_text(unl, limit, lang).text()))
        }
        "C" => format!("{}\t{}", hx(&hand::budget_card_missing(n(1))), hx(&sol::budget_card_missing(n(1)).text())),
        "B" => {
            let has = n(1) == 1;
            let limits: Vec<i64> = (2..7).map(n).collect();
            let h = hand::budget_unit_of(has, &limits);
            let p = sol::budget_unit_of(has, &limits);
            format!("{} {} {} {} {} {}\t{} {} {} {} {} {}", h.time_minutes, h.delegations, h.commands, h.reviews, h.checks,
                b(h.default_unlimited), p.time_minutes, p.delegations, p.commands, p.reviews, p.checks, b(p.default_unlimited))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n calls over all reasons, limited and unlimited, both languages
struct In { reason: i64, ms: i64, used: [i64; 4], limits: [i64; 5], unl: bool, lang: i64 }

fn inputs(n: usize) -> Vec<In> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|i| {
        let r = xs(&mut s);
        In { reason: (i % 5) as i64, ms: (r % 30_000_000) as i64,
             used: [(r >> 8) as i64 % 30, (r >> 16) as i64 % 5, (r >> 24) as i64 % 4, (r >> 32) as i64 % 3],
             limits: [120, 24, 3, 2, 1], unl: (i / 5) % 2 == 1, lang: ((i / 10) % 2) as i64 }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("refusal_hand", Box::new(|| it.iter().map(|x| hand::budget_refusal(x.reason, black_box(x.ms), &x.used, &x.limits,
            x.unl, x.lang).len() as u64).sum())),
        ("refusal_pruv", Box::new(|| it.iter().map(|x| sol::budget_refusal(x.reason, black_box(x.ms), &x.used, &x.limits,
            x.unl, x.lang).tlen() as u64).sum())),
        ("continue_hand", Box::new(|| it.iter().map(|x| hand::budget_continue_text(x.reason, black_box(x.ms), &x.used,
            &x.limits, x.unl, x.lang).len() as u64).sum())),
        ("continue_pruv", Box::new(|| it.iter().map(|x| sol::budget_continue_text(x.reason, black_box(x.ms), &x.used,
            &x.limits, x.unl, x.lang).tlen() as u64).sum())),
    ];
    for (name, f) in lanes.iter() {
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
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
