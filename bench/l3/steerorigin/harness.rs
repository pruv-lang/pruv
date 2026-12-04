#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A sender group is 10 tokens (README.md "Sender group"):
// via rvia sched dev rai title sess turn chain count; texts are `x` + hex, an Option text is `-` or `x` + hex, bools 0/1.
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

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn ounhex(h: &str) -> Option<String> { if h == "-" { None } else { Some(unhex(h)) } }
fn int(w: &str) -> i64 { w.parse().unwrap() }
fn flag(w: &str) -> bool { w == "1" }

#[derive(Clone)]
struct Snd { via: i64, rvia: i64, sched: bool, dev: String, rai: bool, title: Option<String>, sess: String, turn: String, chain: String, count: i64 }

fn snd(w: &[&str]) -> Snd {
    Snd { via: int(w[0]), rvia: int(w[1]), sched: flag(w[2]), dev: unhex(w[3]), rai: flag(w[4]), title: ounhex(w[5]),
          sess: unhex(w[6]), turn: unhex(w[7]), chain: unhex(w[8]), count: int(w[9]) }
}

// one call per lane module; a sender group expands to its 10 fields
macro_rules! same {
    ($m:ident, $a:expr, $b:expr) => {{
        let (a, b) = (&$a, &$b);
        $m::same_sent_from(a.via, a.rvia, a.sched, &a.dev, a.rai, &a.title, &a.sess, &a.turn, &a.chain, a.count,
                           b.via, b.rvia, b.sched, &b.dev, b.rai, &b.title, &b.sess, &b.turn, &b.chain, b.count)
    }};
}
macro_rules! adoptable {
    ($m:ident, $turn:expr, $tv:expr, $claim:expr, $c:expr, $f:expr) => {{
        let (c, f) = (&$c, &$f);
        $m::adoptable_origin($turn, $tv, $claim,
                             c.via, c.rvia, c.sched, &c.dev, c.rai, &c.title, &c.sess, &c.turn, &c.chain, c.count,
                             f.via, f.rvia, f.sched, &f.dev, f.rai, &f.title, &f.sess, &f.turn, &f.chain, f.count)
    }};
}
macro_rules! steerable {
    ($m:ident, $x:expr) => {{
        let x: &Steer = &$x;
        let (t, c, f) = (&x.t, &x.c, &x.f);
        $m::steerable_origin(x.turn,
                             t.via, t.rvia, t.sched, &t.dev, t.rai, &t.title, &t.sess, &t.turn, &t.chain, t.count,
                             x.ta, &x.tbs, &x.tbi, x.claim,
                             c.via, c.rvia, c.sched, &c.dev, c.rai, &c.title, &c.sess, &c.turn, &c.chain, c.count,
                             f.via, f.rvia, f.sched, &f.dev, f.rai, &f.title, &f.sess, &f.turn, &f.chain, f.count,
                             x.approval, &x.bs, &x.bi)
    }};
}
macro_rules! claim {
    ($m:ident, $live:expr, $c:expr, $tv:expr, $f:expr) => {{
        let (c, f) = (&$c, &$f);
        $m::claim_origin($live, c.via, c.rvia, c.sched, &c.dev, c.rai, &c.title, &c.sess, &c.turn, &c.chain, c.count, $tv,
                         f.via, f.rvia, f.sched, &f.dev, f.rai, &f.title, &f.sess, &f.turn, &f.chain, f.count)
    }};
}
macro_rules! release {
    ($m:ident, $live:expr, $c:expr, $s:expr) => {{
        let (c, s) = (&$c, &$s);
        $m::release_claim($live, c.via, c.rvia, c.sched, &c.dev, c.rai, &c.title, &c.sess, &c.turn, &c.chain, c.count,
                          s.via, s.rvia, s.sched, &s.dev, s.rai, &s.title, &s.sess, &s.turn, &s.chain, s.count)
    }};
}

struct Steer { turn: bool, t: Snd, ta: i64, tbs: Option<String>, tbi: Option<String>, claim: bool, c: Snd, f: Snd,
               approval: i64, bs: Option<String>, bi: Option<String> }

fn steer(w: &[&str]) -> Steer {
    Steer { turn: flag(w[0]), t: snd(&w[1..11]), ta: int(w[11]), tbs: ounhex(w[12]), tbi: ounhex(w[13]), claim: flag(w[14]),
            c: snd(&w[15..25]), f: snd(&w[25..35]), approval: int(w[35]), bs: ounhex(w[36]), bi: ounhex(w[37]) }
}

// S a b | N a b | A turn t_via claim c f | T (steer) | C live c t_via f | R live c s
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let b = |x: bool| (x as u8).to_string();
    match w[0] {
        "S" => { let (x, y) = (snd(&w[1..11]), snd(&w[11..21])); format!("{}\t{}", b(same!(hand, x, y)), b(same!(sol, x, y))) }
        "N" => {
            let (x, y) = (int(w[1]), int(w[2]));
            format!("{}\t{}", hand::narrower_approval(x, y), sol::narrower_approval(x, y))
        }
        "A" => {
            let (turn, tv, cl, c, f) = (flag(w[1]), int(w[2]), flag(w[3]), snd(&w[4..14]), snd(&w[14..24]));
            format!("{}\t{}", b(adoptable!(hand, turn, tv, cl, c, f)), b(adoptable!(sol, turn, tv, cl, c, f)))
        }
        "T" => { let x = steer(&w[1..]); format!("{}\t{}", b(steerable!(hand, x)), b(steerable!(sol, x))) }
        "C" => {
            let (live, c, tv, f) = (int(w[1]), snd(&w[2..12]), int(w[12]), snd(&w[13..23]));
            format!("{}\t{}", claim!(hand, live, c, tv, f), claim!(sol, live, c, tv, f))
        }
        "R" => {
            let (live, c, s) = (int(w[1]), snd(&w[2..12]), snd(&w[12..22]));
            format!("{}\t{}", release!(hand, live, c, s), release!(sol, live, c, s))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(s: &mut u64) -> String {
    let (a, b) = (xs(s), xs(s));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

struct Ids { sess: Vec<String>, turn: Vec<String>, chain: Vec<String>, dev: Vec<String> }

// a sender of a random kind over small UUID pools (so same-origin pairs occur): none / local / remote / remote ai / ai
fn gen_root(s: &mut u64, ids: &Ids) -> Snd {
    let r = xs(s);
    let none = Snd { via: -1, rvia: -1, sched: false, dev: String::new(), rai: false, title: None, sess: String::new(),
                     turn: String::new(), chain: String::new(), count: 0 };
    match r % 4 {
        0 | 1 => Snd { via: 0, sched: (r >> 8) % 3 == 0, ..none },
        2 => Snd { via: 1, dev: ids.dev[((r >> 8) % 3) as usize].clone(), ..none },
        _ => Snd { via: 1, dev: ids.dev[((r >> 8) % 3) as usize].clone(), rai: true,
                   title: if (r >> 12) % 2 == 0 { None } else { Some("다른 대화".to_string()) }, ..none },
    }
}
fn gen_snd(s: &mut u64, ids: &Ids) -> Snd {
    let r = xs(s);
    if r % 10 == 0 {
        return Snd { via: -1, rvia: -1, sched: false, dev: String::new(), rai: false, title: None, sess: String::new(),
                     turn: String::new(), chain: String::new(), count: 0 };
    }
    let root = gen_root(s, ids);
    if r % 10 < 5 {
        return root;
    }
    Snd { via: 2, rvia: root.via, sess: ids.sess[((r >> 8) % 3) as usize].clone(), turn: ids.turn[((r >> 12) % 3) as usize].clone(),
          chain: ids.chain[((r >> 16) % 3) as usize].clone(), count: 1 + ((r >> 20) % 5) as i64, ..root }
}

const POOL: usize = 1024;

fn pools() -> (Vec<(Snd, Snd)>, Vec<Steer>) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let ids = Ids { sess: (0..3).map(|_| uuid(&mut s)).collect(), turn: (0..3).map(|_| uuid(&mut s)).collect(),
                    chain: (0..3).map(|_| uuid(&mut s)).collect(), dev: (0..3).map(|_| uuid(&mut s)).collect() };
    let mut same = Vec::new();
    let mut steers = Vec::new();
    for _ in 0..POOL {
        let a = gen_snd(&mut s, &ids);
        let b = if xs(&mut s) % 2 == 0 { a.clone() } else { gen_snd(&mut s, &ids) };
        same.push((a, b));
        let t = gen_snd(&mut s, &ids);
        let r = xs(&mut s);
        // from: the turn's root (a person of the same device), a first ai step of the same session, or any sender
        let f = match r % 3 {
            0 if t.via == 2 => Snd { via: t.rvia, rvia: -1, sess: String::new(), turn: String::new(), chain: String::new(), count: 0, ..t.clone() },
            1 if t.via == 2 => Snd { count: 1 + ((r >> 4) % 2) as i64, ..t.clone() },
            _ => gen_snd(&mut s, &ids),
        };
        let bud = |k: u64| if k % 3 == 0 { None } else { Some(ids.sess[(k % 3) as usize].clone()) };
        steers.push(Steer { turn: (r >> 8) % 16 != 0, t, ta: ((r >> 12) % 4) as i64 - 1, tbs: bud(r >> 16), tbi: bud(r >> 18),
                            claim: (r >> 20) % 4 == 0, c: gen_root(&mut s, &ids), f, approval: ((r >> 22) % 3) as i64,
                            bs: bud(r >> 24), bi: bud(r >> 26) });
    }
    (same, steers)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (same, steers) = pools();
    let (sp, tp) = (&same, &steers);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("same_hand", Box::new(move || (0..n).map(|i| { let (a, b) = &sp[i % POOL]; same!(hand, black_box(a), black_box(b)) as u64 }).sum())),
        ("same_pruv", Box::new(move || (0..n).map(|i| { let (a, b) = &sp[i % POOL]; same!(sol, black_box(a), black_box(b)) as u64 }).sum())),
        ("steer_hand", Box::new(move || (0..n).map(|i| steerable!(hand, *black_box(&tp[i % POOL])) as u64).sum())),
        ("steer_pruv", Box::new(move || (0..n).map(|i| steerable!(sol, *black_box(&tp[i % POOL])) as u64).sum())),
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
