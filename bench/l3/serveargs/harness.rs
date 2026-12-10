#![allow(dead_code, unused_imports)]
// LMAP-W harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes;
// `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS).
// The compiled Pruv module is @SOL@, the hand Rust @HAND@. Text results are printed as hex, so any byte survives.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn opt(r: Option<String>) -> String { match r { Some(s) => format!("S{}", hx(&s)), None => "N".into() } }
fn b(x: bool) -> u8 { x as u8 }
// An owned Pruv text result: String on rs/rust, PruvText on rs/llvm (run.py adds that impl).
trait Out { fn text(self) -> String; }
impl Out for String { fn text(self) -> String { self } }
@OUTIMPL@
// argv -> `W<hex>,<hex>,...` (W alone for no words)
fn words(v: Vec<String>) -> String {
    let mut out = String::from("W");
    for (k, w) in v.iter().enumerate() {
        if k > 0 { out.push(','); }
        out.push_str(&hx(w));
    }
    out
}

// P v              isValidServePort(v), v an i64
// Q                isValidServePort of a value with no i64 form (judge only, KD-4): `x` on both lanes
// S port sp d      tailscaleServeArgs + tailscaleServeCommand; d 1 = the TS default servePort, here
//                  default_tailscale_serve_port()
// O sp d           tailscaleServeOffArgs + tailscaleServeOffCommand
// H hex            remoteHost
// D hex            percentDecodedPath
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "P" => { let v: i64 = w[1].parse().unwrap(); format!("{}\t{}", b(hand::is_valid_serve_port(v)), b(sol::is_valid_serve_port(v))) }
        "Q" => "x\tx".into(),
        "S" => {
            let port: i64 = w[1].parse().unwrap();
            let d = w[3] == "1";
            let (hs, ps) = if d { (hand::default_tailscale_serve_port(), sol::default_tailscale_serve_port()) }
                           else { let sp: i64 = w[2].parse().unwrap(); (sp, sp) };
            let h = format!("{} {}", words(hand::tailscale_serve_args(port, hs)), hx(&hand::tailscale_serve_command(port, hs)));
            let p = format!("{} {}", words(sol::tailscale_serve_args(port, ps)), hx(&sol::tailscale_serve_command(port, ps).text()));
            format!("{h}\t{p}")
        }
        "O" => {
            let d = w[2] == "1";
            let (hs, ps) = if d { (hand::default_tailscale_serve_port(), sol::default_tailscale_serve_port()) }
                           else { let sp: i64 = w[1].parse().unwrap(); (sp, sp) };
            let h = format!("{} {}", words(hand::tailscale_serve_off_args(hs)), hx(&hand::tailscale_serve_off_command(hs)));
            let p = format!("{} {}", words(sol::tailscale_serve_off_args(ps)), hx(&sol::tailscale_serve_off_command(ps).text()));
            format!("{h}\t{p}")
        }
        "H" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::remote_host(&t)), opt(sol::remote_host(&t))) }
        "D" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::percent_decoded_path(&t)), opt(sol::percent_decoded_path(&t))) }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n remote addresses (https / ssh:// / scp / bracket / drive / junk), n paths (mostly escaped, some plain or bad)
struct Inputs { remotes: Vec<String>, paths: Vec<String> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut it = Inputs { remotes: vec![], paths: vec![] };
    for i in 0..n {
        let r = xs(&mut s);
        it.remotes.push(match r % 6 {
            0 => format!("https://user{}:tok{:x}@GitHub.com/org{}/repo-{}.git", i % 9, r >> 20, (r >> 8) % 50, i),
            1 => format!("ssh://git@ssh.github.com:443/org/repo{}.git", (r >> 8) % 1000),
            2 => format!("  git@gitlab-{}.example.com:group/sub/project.git\n", (r >> 8) % 100),
            3 => format!("http://[fd7a:115c:a1e0::{:x}]:8080/x", (r >> 8) % 65536),
            4 => format!("C:\\Users\\dev{}\\repo", i % 7),
            _ => format!("not a remote {}", r % 1000),
        });
        it.paths.push(match r % 5 {
            0 => format!("/Users/dev/My%20Project%20{}/img%2Fa.png", i % 100),
            1 => format!("C:%5CUsers%5C%ED%95%9C%EA%B8%80{}%5Cpic.svg", (r >> 8) % 1000),
            2 => format!("plain/path/{}/file.png", (r >> 8) % 1000),
            3 => format!("/bad%E0%80%80/x{}", i % 9),
            _ => format!("/tmp/%F0%9F%98%80-{}.png", (r >> 8) % 10000),
        });
    }
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

/// `only` = Some(lane): run that lane once and print its memory instead of timing every lane.
fn perf(rounds: usize, n: usize, only: Option<&str>) {
    let it = inputs(n);
    let sum_o = |r: Option<String>| r.map(|s| s.len() as u64).unwrap_or(1);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("host_hand", Box::new(|| (0..n).map(|i| sum_o(hand::remote_host(black_box(&it.remotes[i])))).sum())),
        ("host_pruv", Box::new(|| (0..n).map(|i| sum_o(sol::remote_host(black_box(&it.remotes[i])))).sum())),
        ("decode_hand", Box::new(|| (0..n).map(|i| sum_o(hand::percent_decoded_path(black_box(&it.paths[i])))).sum())),
        ("decode_pruv", Box::new(|| (0..n).map(|i| sum_o(sol::percent_decoded_path(black_box(&it.paths[i])))).sum())),
        ("cmd_hand", Box::new(|| (0..n).map(|i| hand::tailscale_serve_command(black_box(3000 + i as i64 % 60000),
            443 + (i as i64 & 7)).len() as u64 + hand::tailscale_serve_off_args(black_box(8443))[1].len() as u64).sum())),
        ("cmd_pruv", Box::new(|| (0..n).map(|i| sol::tailscale_serve_command(black_box(3000 + i as i64 % 60000),
            443 + (i as i64 & 7)).text().len() as u64 + sol::tailscale_serve_off_args(black_box(8443))[1].len() as u64).sum())),
    ];
    if let Some(lane) = only {
        let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        black_box(run());
        println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
        return;
    }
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), None),
        "mem" => perf(1, args[2].parse().unwrap(), Some(&args[3])),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
