#![allow(dead_code, unused_imports)]
// LMAP-DL harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <ids>` times both lanes, hand
// and Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods.
// A `Vec<i64>` / `Vec<String>` result is the same type on rs/rust and a `PruvOwned<..>` on rs/llvm, so run.py fills the
// OUTIMPL slot with the llvm result impls.
// Line formats (texts hex UTF-8, `-` the empty text; a list `L` + items joined by `/`):
//   K <is_string> <kind>                         -> `<board_kind or -1>,<is_id 0|1>`
//   B <kind is_string> <kind> <board is> <board> <from is> <from> <to is> <to> <req is_array> <req list>
//     <card boardId is> <card boardId> <card id is> <card id> <applied list> <conflicts list> <rev present> <rev>
//     <truncated> <result is_array> <restored list>
//   req / restored list items `<is_string>:<hex>`, applied / conflicts items `<hex>`.
//   B output: changes joined by `;` (`[]` for none), each `<board hex | null>,<revision>,<card ids hex ,-joined | ~>`
//   (`~` = no cardIds key; an empty list prints as nothing).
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

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
trait Texts { fn texts(&self) -> Vec<String>; fn count(&self) -> usize; }
impl Texts for Vec<String> {
    fn texts(&self) -> Vec<String> { self.clone() }
    fn count(&self) -> usize { self.len() }
}
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{:02x}", b)).collect() }
fn flagged(t: &str) -> (Vec<String>, Vec<i64>) {
    let (mut ids, mut is) = (Vec::new(), Vec::new());
    let t = &t[1..];
    if t.is_empty() { return (ids, is); }
    for item in t.split('/') {
        let (f, h) = item.split_once(':').unwrap();
        is.push(f.parse().unwrap());
        ids.push(unhex(h));
    }
    (ids, is)
}
fn plain(t: &str) -> Vec<String> {
    let t = &t[1..];
    if t.is_empty() { return Vec::new(); }
    t.split('/').map(|h| unhex(h)).collect()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
}

// the host's request / result fields of one B line
struct Req {
    kind_is: i64, kind: String, board_is: i64, board: String, from_is: i64, from: String, to_is: i64, to: String,
    req_arr: i64, req: Vec<String>, req_is: Vec<i64>, cb_is: i64, cb: String, cid_is: i64, cid: String,
    applied: Vec<String>, conflicts: Vec<String>, rev_p: i64, rev: i64, trunc: i64, res_arr: i64,
    list: Vec<String>, list_is: Vec<i64>,
}
fn req_of(t: &mut Toks) -> Req {
    let kind_is = t.int(); let kind = unhex(t.next());
    let board_is = t.int(); let board = unhex(t.next());
    let from_is = t.int(); let from = unhex(t.next());
    let to_is = t.int(); let to = unhex(t.next());
    let req_arr = t.int(); let (req, req_is) = flagged(t.next());
    let cb_is = t.int(); let cb = unhex(t.next());
    let cid_is = t.int(); let cid = unhex(t.next());
    let applied = plain(t.next()); let conflicts = plain(t.next());
    let rev_p = t.int(); let rev = t.int(); let trunc = t.int(); let res_arr = t.int();
    let (list, list_is) = flagged(t.next());
    Req { kind_is, kind, board_is, board, from_is, from, to_is, to, req_arr, req, req_is, cb_is, cb, cid_is, cid,
          applied, conflicts, rev_p, rev, trunc, res_arr, list, list_is }
}

macro_rules! call {
    ($m:ident, $f:ident, $k:expr, $r:expr) => {
        $m::$f($k, $r.board_is, &$r.board, $r.from_is, &$r.from, $r.to_is, &$r.to, $r.req_arr, &$r.req, &$r.req_is,
               $r.cb_is, &$r.cb, $r.cid_is, &$r.cid, &$r.applied, &$r.conflicts, $r.rev_p, $r.rev, $r.trunc, $r.res_arr,
               &$r.list, &$r.list_is)
    };
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "K" => {
                let is = t.int();
                let v = unhex(t.next());
                let code = if is != 0 { $m::board_kind(&v) } else { -1 };
                format!("{},{}", code, $m::is_id(is, &v) as i64)
            }
            "B" => {
                let r = req_of(&mut t);
                let kind = if r.kind_is != 0 { $m::board_kind(&r.kind) } else { -1 };
                let rows = call!($m, board_changes, kind, r);
                let rows = rows.ints();
                let ids = call!($m, card_ids, kind, r).texts();
                let ids_text = ids.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",");
                assert!(rows.len() % 3 == 0);
                let mut out = Vec::new();
                for c in rows.chunks(3) {
                    let board = match c[0] {
                        0 => "null".to_string(),
                        1 => hex(&r.board),
                        2 => hex(&r.cb),
                        3 => hex(&r.from),
                        4 => hex(&r.to),
                        s => panic!("slot {s}"),
                    };
                    let cards = if c[2] == 0 { "~".to_string() } else { ids_text.clone() };
                    out.push(format!("{},{},{}", board, c[1], cards));
                }
                if out.is_empty() { "[]".to_string() } else { out.join(";") }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` card ids, mixed: every 7th not a string ('' on the host), every 11th '', the rest `card-<k>`
fn perf_req(n: usize) -> Req {
    let ids: Vec<String> = (0..n).map(|k| if k % 7 == 3 || k % 11 == 5 { String::new() } else { format!("card-{k:06}") }).collect();
    let is: Vec<i64> = (0..n).map(|k| (k % 7 != 3) as i64).collect();
    Req {
        kind_is: 1, kind: String::new(), board_is: 1, board: "board-1".into(), from_is: 1, from: "board-2".into(),
        to_is: 1, to: "board-3".into(), req_arr: 1, req: ids.clone(), req_is: is.clone(), cb_is: 1, cb: "board-1".into(),
        cid_is: 1, cid: "card-x".into(), applied: ids[..n / 2].to_vec(), conflicts: ids[n / 2..].to_vec(), rev_p: 1,
        rev: 42, trunc: 0, res_arr: 1, list: ids, list_is: is,
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $kind:expr, $r:expr, $reps:expr) => {{
        let r: &'static Req = $r;
        let reps: usize = $reps;
        let f: Box<dyn Fn() -> u64> = if $kind == "board_changes" {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    for k in -1..12i64 {
                        let rows = call!($m, board_changes, black_box(k), r);
                        let rows = rows.ints();
                        sum += rows.len() as u64 + rows.last().copied().unwrap_or(0) as u64;
                    }
                }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    for k in -1..12i64 {
                        sum += call!($m, card_ids, black_box(k), r).count() as u64;
                    }
                }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, n: usize) {
    let r: &'static Req = Box::leak(Box::new(perf_req(n)));
    let reps = (100_000 / n).max(1);
    for kind in ["board_changes", "card_ids"] {
        let lanes = [lane!(hand, kind, r, reps), lane!(sol, kind, r, reps)];
        let (mut times, mut allocs, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2]);
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for rd in 0..rounds {
            for j in 0..2 {
                let k = if rd % 2 == 0 { j } else { 1 - j };
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            let calls = reps * 13;
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, sums[k]);
        }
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
        _ => panic!("usage: cases <file> | perf <rounds> <ids>"),
    }
}
