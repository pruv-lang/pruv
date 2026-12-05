#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout); }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);
impl Wire<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn text(&mut self) -> String {
        let token = self.0.next().unwrap();
        if token == "-" { return String::new(); }
        let bytes = (0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i+2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn list<T>(&mut self, read: fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number()).map(|_| read(self)).collect()
    }
    fn ints(&mut self) -> Vec<i64> { self.list(Self::number) }
}

struct Pair {
    fa: Vec<i64>, ta: Vec<i64>, fb: Vec<i64>, tb: Vec<i64>,
    a: Vec<i64>, b: Vec<i64>,
}
impl Pair {
    fn read(w: &mut Wire<'_>) -> Self {
        Self { fa:w.ints(), ta:w.ints(), fb:w.ints(), tb:w.ints(), a:w.ints(), b:w.ints() }
    }
}

fn timed<T>(reps: usize, mut f: impl FnMut() -> T) {
    ALLOCS.store(0, Relaxed);
    let start = Instant::now();
    for _ in 0..reps { drop(black_box(f())); }
    let elapsed = start.elapsed().as_nanos() / reps as u128;
    let allocs = ALLOCS.load(Relaxed) as f64 / reps as f64;
    println!("{elapsed} {allocs}");
}

macro_rules! lane {
    ($mod:ident, $dispatch:ident, $perf:ident, $as_slice:expr) => {
        fn $dispatch(line: &str) -> String {
            let mut w = Wire(line.split_whitespace());
            let kind = w.0.next().unwrap();
            let out = match kind {
                "ranges" => {
                    let p = Pair::read(&mut w);
                    let out = $mod::diff_ranges(&p.fa,&p.ta,&p.fb,&p.tb,&p.a,&p.b);
                    format!("{:?}", $as_slice(&out))
                }
                "compare" => {
                    let (a,b,p) = (w.ints(),w.ints(),Pair::read(&mut w));
                    let out = $mod::compare_blocks(&a,&b,&p.fa,&p.ta,&p.fb,&p.tb,&p.a,&p.b);
                    format!("{:?}", $as_slice(&out))
                }
                "label" => {
                    let texts = w.list(Wire::text);
                    let (types,ends,fa,ta,fb,tb,ce,a,ae,b,be) =
                        (w.ints(),w.ints(),w.ints(),w.ints(),w.ints(),w.ints(),w.ints(),
                         w.ints(),w.ints(),w.ints(),w.ints());
                    format!("{:?}",$mod::label_indexes(&texts,&types,&ends,&fa,&ta,&fb,&tb,&ce,&a,&ae,&b,&be))
                }
                "limit" => $mod::exceeds_limit(&w.text(),&w.text()).to_string(),
                "message" => $mod::message_anchor(&w.text(),w.number(),w.number())
                    .map(|s| format!("{:?}", [s.from,s.to,s.prefix,s.suffix])).unwrap_or_else(|| "null".into()),
                "document" => $mod::document_anchor(&w.text(),w.number(),w.number())
                    .map(|s| format!("[{},{},{},{},{},{},{}]",s.span.from,s.span.to,s.span.prefix,
                        s.span.suffix,s.from_units,s.to_units,s.line)).unwrap_or_else(|| "null".into()),
                "find_message" => $mod::find_message_anchor(&w.text(),&w.text(),&w.text(),&w.text())
                    .map(|s| format!("{:?}", [s.from,s.to])).unwrap_or_else(|| "null".into()),
                "find_document" => $mod::find_document_anchor(&w.text(),&w.text(),&w.text(),&w.text(),w.number())
                    .map(|s| format!("{:?}", [s.from,s.to])).unwrap_or_else(|| "null".into()),
                _ => panic!("unknown case: {kind}"),
            };
            assert!(w.0.next().is_none());
            out
        }

        fn $perf(cell: &str) {
            match cell {
                "compare_blocks" => {
                    let types: Vec<i64> = (0..10000).map(|n| n%4).collect();
                    let table: Vec<i64> = (0..=10000).collect();
                    let from: Vec<i64> = (0..10000).step_by(8).collect();
                    let to: Vec<i64> = from.iter().map(|n| n+2).collect();
                    timed(40, || $mod::compare_blocks(black_box(&types),&types,&from,&to,&from,&to,&table,&table));
                }
                "label_indexes" => {
                    let texts = vec!["abcd".repeat(10000);9];
                    let types = vec![0; 9*1000];
                    let ends: Vec<i64> = (1..=9).map(|n| n*1000).collect();
                    let table: Vec<i64> = (0..=1000).collect::<Vec<_>>().repeat(8);
                    let te: Vec<i64> = (1..=8).map(|n| n*1001).collect();
                    let from: Vec<i64> = (0..1000).step_by(8).collect();
                    let to: Vec<i64> = from.iter().map(|n| n+2).collect();
                    let ce: Vec<i64> = (1..=8).map(|n| n*from.len() as i64).collect();
                    let from = from.repeat(8);
                    let to = to.repeat(8);
                    timed(20, || $mod::label_indexes(black_box(&texts),&types,&ends,&from,&to,&from,&to,
                        &ce,&table,&te,&table,&te));
                }
                "find_document_anchor" => {
                    let text = "aaaa".repeat(262144);
                    let context = "a".repeat(32);
                    timed(2, || $mod::find_document_anchor(black_box(&text),"aaaa",&context,&context,524288));
                }
                _ => panic!("unknown perf cell: {cell}"),
            }
        }
    };
}
lane!(hand, case_hand, perf_hand, Vec::as_slice);
#[cfg(all(not(hand_only), not(llvm_cells)))]
lane!(pruv, case_pruv, perf_pruv, Vec::as_slice);
#[cfg(all(not(hand_only), llvm_cells))]
lane!(pruv, case_pruv, perf_pruv, pruv::pruv_owned::PruvOwned::as_slice);

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let (case, perf): (fn(&str) -> String, fn(&str)) = match argv[1].as_str() {
        "hand" => (case_hand, perf_hand),
        #[cfg(not(hand_only))]
        "pruv" => (case_pruv, perf_pruv),
        _ => panic!("unknown lane"),
    };
    if argv[2] == "perf" {
        perf(&argv[3]);
    } else {
        let cases = std::fs::read_to_string(&argv[2]).unwrap();
        for line in cases.lines() { println!("{}", case(line)); }
    }
}
