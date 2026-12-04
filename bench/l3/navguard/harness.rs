#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> nav|oai` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or comma-joined, texts `x` + UTF-8
// hex (README.md "Entries").
//   O origins origin scheme                                    -> origin_allowed_in
//   G tab url web local inside tab_origins project attempt origin scheme owner_live shared_live has_last last_url
//     last_at now kind                                         -> the G row of judge.mjs
// The host part of a G line runs once per lane with that lane's fns: sid_live is owner_live / shared_live picked by the
// lane's `mark_of(tab) / 2` (the sid source), the run's pushed text is `url[..cut]` of a code 3 verdict.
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
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }

struct G {
    tab: i64, url: String, web: i64, local: i64, inside: i64, tab_origins: Vec<String>, project: Vec<String>,
    attempt: Vec<String>, origin: String, scheme: i64, owner_live: i64, shared_live: i64, has_last: i64, last_url: String,
    last_at: i64, now: i64, kind: i64,
}

fn parse_g(w: &[&str]) -> G {
    let i = |k: usize| -> i64 { w[k].parse().unwrap() };
    G { tab: i(1), url: unhex(w[2]), web: i(3), local: i(4), inside: i(5), tab_origins: texts(w[6]), project: texts(w[7]),
        attempt: texts(w[8]), origin: unhex(w[9]), scheme: i(10), owner_live: i(11), shared_live: i(12), has_last: i(13),
        last_url: unhex(w[14]), last_at: i(15), now: i(16), kind: i(17) }
}

macro_rules! guard {
    ($m:ident, $x:expr) => {{
        let x: &G = &$x;
        let b = |v: bool| if v { "1" } else { "0" };
        let mark = $m::mark_of(x.tab);
        let sid_live = match mark / 2 { 1 => x.owner_live, 2 => x.shared_live, _ => 0 };
        let v = $m::navigation_allowed(x.tab, &x.url, x.web, x.local, x.inside, &x.tab_origins, &x.origin, x.scheme,
                                       x.has_last, &x.last_url, x.last_at, x.now);
        let verdict = if v % 4 == 3 && x.tab & 16 != 0 { format!("3:{}", hex(&x.url[..(v / 4) as usize])) }
                      else { (v % 4).to_string() };
        let is_file = $m::is_file_url(&x.url);
        let view = $m::blocked_view(is_file as i64, x.kind, x.inside, sid_live);
        [b($m::human_control(x.tab)).to_string(), b($m::restricted(x.tab)).into(), b($m::agent_uses(x.tab)).into(),
         b($m::agent_busy(x.tab)).into(), b($m::find_blocked(x.tab, sid_live)).into(),
         b($m::human_downloads(x.tab, x.shared_live)).into(), mark.to_string(),
         b($m::navigation_passes(x.tab, &x.url, x.web, x.local, x.inside, &x.tab_origins, &x.origin, x.scheme)).into(),
         b($m::frame_passes(x.tab, &x.url, x.web, x.local, x.inside, &x.tab_origins, &x.origin, x.scheme)).into(),
         b($m::origin_allowed(&x.tab_origins, x.local, &x.origin, x.scheme)).into(),
         b($m::call_allows(&x.project, &x.attempt, x.local, &x.origin, x.scheme)).into(), b(is_file).into(), verdict,
         view.to_string()].join(",")
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "O" => {
            let (o, origin, scheme) = (texts(w[1]), unhex(w[2]), w[3].parse().unwrap());
            format!("{}\t{}", hand::origin_allowed_in(&o, &origin, scheme) as u8, sol::origin_allowed_in(&o, &origin, scheme) as u8)
        }
        "G" => {
            let x = parse_g(&w);
            format!("{}\t{}", guard!(hand, x), guard!(sol, x))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// nav: n navigation_allowed calls on a restricted owner tab (with a run) over a 64-origin allow list; the URLs are 1/2
// allowed origins at a random place in the list, 1/4 outside origins (blocked; half repeat the last block within 500 ms),
// 1/8 local, 1/8 file URLs inside the folder. Origin and scheme are parsed before timing.
// oai: 64 origin_allowed_in calls over a list of n origins: half hits at a random place, half misses.
struct Nav { urls: Vec<String>, origins: Vec<String>, schemes: Vec<i64>, local: Vec<i64>, inside: Vec<i64>, allow: Vec<String>,
             last: Vec<i64> }

fn host(i: u64) -> String { format!("https://h{:x}.example-{}.com", i.wrapping_mul(0x9E3779B97F4A7C15) >> 40, i % 97) }

fn nav_input(n: usize) -> Nav {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let allow: Vec<String> = (0..64).map(host).collect();
    let mut x = Nav { urls: vec![], origins: vec![], schemes: vec![], local: vec![], inside: vec![], allow, last: vec![] };
    for _ in 0..n {
        let r = xs(&mut s);
        let (o, local, file) = match r % 8 {
            0..=3 => (x.allow[((r >> 8) % 64) as usize].clone(), 0, false),
            4 | 5 => (host(1000 + (r >> 8) % 4096), 0, false),
            6 => ("http://localhost:5173".to_string(), 1, false),
            _ => ("null".to_string(), 0, true),
        };
        let url = if file { format!("file:///work/site/page{}.html", r >> 50) } else { format!("{o}/path/{}?q={}", r >> 52, r >> 40) };
        x.schemes.push(if file { 0 } else if o.starts_with("https") { 2 } else { 1 });
        x.urls.push(url);
        x.origins.push(o);
        x.local.push(local);
        x.inside.push(file as i64);
        x.last.push(((r >> 20) % 2) as i64);
    }
    x
}

macro_rules! nav {
    ($m:ident, $x:expr) => {{
        let x: &Nav = $x;
        let mut sum: u64 = 0;
        for i in 0..x.urls.len() {
            let last = if x.last[i] == 1 && i > 0 { &x.urls[i - 1] } else { &x.urls[i] };
            let v = $m::navigation_allowed(4 | 16, &x.urls[i], 1 - x.inside[i], x.local[i], x.inside[i], &x.allow, &x.origins[i],
                                           x.schemes[i], 1, last, 1_780_000_000_000, 1_780_000_000_300 + i as i64);
            sum = sum.wrapping_add(v as u64);
        }
        sum
    }};
}

struct Oai { list: Vec<String>, queries: Vec<String> }

fn oai_input(n: usize) -> Oai {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let list: Vec<String> = (0..n as u64).map(host).collect();
    let queries = (0..64).map(|q| { let r = xs(&mut s); if q % 2 == 0 { list[(r % n as u64) as usize].clone() } else { host(n as u64 + r % 1_000_000) } }).collect();
    Oai { list, queries }
}

macro_rules! oai {
    ($m:ident, $x:expr) => {{
        let x: &Oai = $x;
        x.queries.iter().filter(|q| $m::origin_allowed_in(&x.list, q, 2)).count() as u64
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, cell: &str) {
    let nx = nav_input(if cell == "nav" { n } else { 0 });
    let ox = oai_input(if cell == "oai" { n } else { 1 });
    let (np, op) = (&nx, &ox);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = if cell == "nav" {
        vec![("nav_hand", Box::new(move || nav!(hand, black_box(np)))), ("nav_pruv", Box::new(move || nav!(sol, black_box(np))))]
    } else {
        vec![("oai_hand", Box::new(move || oai!(hand, black_box(op)))), ("oai_pruv", Box::new(move || oai!(sol, black_box(op))))]
    };
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut s = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            s = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{s}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> nav|oai"),
    }
}
