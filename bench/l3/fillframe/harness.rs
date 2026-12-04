#![allow(dead_code, unused_imports, unused_assignments)]
// LMAP-AX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv String result is read through @SB@ (`.as_bytes()` on
// rs/rust, `.as_slice()` of the PruvOwned<u8> an rs/llvm entry returns). A `Vec<String>` param is `&Vec<String>` on both
// backends (LG-LLVM-4); the `Vec<bool>` has_parent param goes through bv() (a Vec on rs/rust, a PruvOwned<bool> on
// rs/llvm, `--cfg llvm`).
// Line formats (every text is `x<hex>`, so the empty text is `x`):
//   F
//   C <frames> <frame id> <origin>     R <frames> <frame id>
//   H <has_now> <top id> <top loader> <top origin> <frames> <frame id> <loader id> <top frame id> <top loader id>
//     <origin> <has_cross> <cross>
// frames: `-` or `<id>:<loader>:<origin>:<parent>` joined by `,`; parent is `n` (null) or a text.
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

#[cfg(llvm)]
type Bools = sol::pruv_owned::PruvOwned<bool>;
#[cfg(llvm)]
fn bv(v: &Vec<bool>) -> Bools { sol::pruv_owned::PruvOwned::from_slice(v) }
#[cfg(not(llvm))]
type Bools = Vec<bool>;
#[cfg(not(llvm))]
fn bv(v: &Vec<bool>) -> Bools { v.clone() }

fn text(t: &str) -> String {
    let h = &t[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn b(v: bool) -> String { (v as i64).to_string() }

// the per-field frame params: ids, loader ids, origins, parent ids, has_parent (+ its Pruv-side copy)
pub struct Frames { ids: Vec<String>, loaders: Vec<String>, origins: Vec<String>, parents: Vec<String>, has: Vec<bool>, pb: Bools }
fn frames(h: &str) -> Frames {
    let mut f = Frames { ids: vec![], loaders: vec![], origins: vec![], parents: vec![], has: vec![], pb: bv(&vec![]) };
    if h != "-" {
        for item in h.split(',') {
            let w: Vec<&str> = item.split(':').collect();
            f.ids.push(text(w[0]));
            f.loaders.push(text(w[1]));
            f.origins.push(text(w[2]));
            f.has.push(w[3] != "n");
            f.parents.push(if w[3] == "n" { String::new() } else { text(w[3]) });
        }
    }
    f.pb = bv(&f.has);
    f
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "F" => ("S".to_string() + &hx(hand::field_focus().as_bytes()), "S".to_string() + &hx(sol::field_focus()@SB@)),
        "C" => {
            let f = frames(w[1]);
            let (id, o) = (text(w[2]), text(w[3]));
            (b(hand::same_origin_chain(&f.ids, &f.origins, &f.parents, &f.has, &id, &o)),
             b(sol::same_origin_chain(&f.ids, &f.origins, &f.parents, &f.pb, &id, &o)))
        }
        "R" => {
            let f = frames(w[1]);
            let id = text(w[2]);
            (b(hand::reaches_top(&f.ids, &f.parents, &f.has, &id)), b(sol::reaches_top(&f.ids, &f.parents, &f.pb, &id)))
        }
        "H" => {
            let now = w[1] == "1";
            let (ti, tl, to) = (text(w[2]), text(w[3]), text(w[4]));
            let f = frames(w[5]);
            let (gf, gl, gtf, gtl, go) = (text(w[6]), text(w[7]), text(w[8]), text(w[9]), text(w[10]));
            let cross = w[11] == "1";
            let x = text(w[12]);
            (b(hand::frame_holds(now, &ti, &tl, &to, &f.ids, &f.loaders, &f.origins, &f.parents, &f.has, &gf, &gl, &gtf, &gtl, &go, cross, &x)),
             b(sol::frame_holds(now, &ti, &tl, &to, &f.ids, &f.loaders, &f.origins, &f.parents, &f.pb, &gf, &gl, &gtf, &gtl, &go, cross, &x)))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
// n frames: the first n - 16 are unrelated frames of other origins (unique ids), the last 16 are one same-origin chain
// from the top (frame n - 16, parent null) down to the deepest frame (n - 1), listed deepest first so every find of the
// chain walks the unrelated frames first. The calls are on the deepest frame (depth 16, the cap).
fn inputs(n: usize) -> Frames {
    let mut f = Frames { ids: vec![], loaders: vec![], origins: vec![], parents: vec![], has: vec![], pb: bv(&vec![]) };
    let other = n - 16;
    for i in 0..other {
        f.ids.push(format!("{:032X}", (i as u128).wrapping_mul(0x9E3779B97F4A7C15)));
        f.loaders.push(format!("L{:031X}", i));
        f.origins.push(format!("https://ads{}.example.net", i % 97));
        f.has.push(true);
        f.parents.push(format!("{:032X}", ((i / 2) as u128).wrapping_mul(0x9E3779B97F4A7C15)));
    }
    for d in (0..16).rev() {
        f.ids.push(format!("C{:031X}", d));
        f.loaders.push(format!("D{:031X}", d));
        f.origins.push("https://login.example.com".into());
        f.has.push(d > 0);
        f.parents.push(if d > 0 { format!("C{:031X}", d - 1) } else { String::new() });
    }
    f.pb = bv(&f.has);
    f
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let f = inputs(n);
    let reps: usize = if n >= 1000 { 10 } else { 2000 };
    let deep = format!("C{:031X}", 15);
    let dl = format!("D{:031X}", 15);
    let (top, tl) = (format!("C{:031X}", 0), format!("D{:031X}", 0));
    let o = "https://login.example.com".to_string();
    let cross = "https://www.example.com".to_string();
    let (f, deep, dl, top, tl, o, cross) = (&f, &deep, &dl, &top, &tl, &o, &cross);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("chain_hand", Box::new(move || (0..reps).map(|_| hand::same_origin_chain(&f.ids, &f.origins, &f.parents, &f.has, black_box(deep), o) as u64).sum())),
        ("chain_pruv", Box::new(move || (0..reps).map(|_| sol::same_origin_chain(&f.ids, &f.origins, &f.parents, &f.pb, black_box(deep), o) as u64).sum())),
        ("reach_hand", Box::new(move || (0..reps).map(|_| hand::reaches_top(&f.ids, &f.parents, &f.has, black_box(deep)) as u64).sum())),
        ("reach_pruv", Box::new(move || (0..reps).map(|_| sol::reaches_top(&f.ids, &f.parents, &f.pb, black_box(deep)) as u64).sum())),
        ("holds_hand", Box::new(move || (0..reps).map(|k| {
            let c = k % 2 == 1;
            hand::frame_holds(true, top, tl, if c { cross } else { o }, &f.ids, &f.loaders, &f.origins, &f.parents, &f.has, black_box(deep), dl, top, tl, o, c, cross) as u64
        }).sum())),
        ("holds_pruv", Box::new(move || (0..reps).map(|k| {
            let c = k % 2 == 1;
            sol::frame_holds(true, top, tl, if c { cross } else { o }, &f.ids, &f.loaders, &f.origins, &f.parents, &f.pb, black_box(deep), dl, top, tl, o, c, cross) as u64
        }).sum())),
    ];
    for (name, run) in lanes.iter() {
        black_box(run());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(run());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{sum}}}", median(times));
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
