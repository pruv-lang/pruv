#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

trait Out { fn out(&self) -> &[u8]; }
impl Out for String { fn out(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Out for sol::pruv_owned::PruvOwned<u8> { fn out(&self) -> &[u8] { self.as_slice() } }

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static CUR: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let now = CUR.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CUR.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if new >= l.size() {
            let now = CUR.fetch_add(new - l.size(), Ordering::Relaxed) + new - l.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        } else {
            CUR.fetch_sub(l.size() - new, Ordering::Relaxed);
        }
        System.realloc(p, l, new)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn number(words: &mut std::str::SplitAsciiWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}
fn flag(words: &mut std::str::SplitAsciiWhitespace<'_>) -> bool { number(words) != 0 }

fn unhex(value: &str) -> Vec<u8> {
    if value == "-" { return Vec::new(); }
    (0..value.len()).step_by(2).map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect()
}
fn text(words: &mut std::str::SplitAsciiWhitespace<'_>) -> String {
    String::from_utf8(unhex(words.next().unwrap())).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn list(items: &[String]) -> String {
    items.iter().map(|s| hex(s.as_bytes())).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let answer = match op {
            "cand" => {
                let name = text(&mut words);
                let win = flag(&mut words);
                let root = text(&mut words);
                let exts = text(&mut words);
                let path = text(&mut words);
                let delim = number(&mut words) as usize;
                list(&$lane::tool_candidates(&name, win, &root, &exts, &path, delim))
            }
            "app" => { let which = number(&mut words); let win = flag(&mut words); let dir = text(&mut words); hex($lane::app_path(&dir, which, win).out()) }
            "key" => hex($lane::key_comment(&text(&mut words)).out()),
            "pat" => { let host = text(&mut words); hex($lane::known_pattern(&host, number(&mut words)).out()) }
            "kh" => { let e = text(&mut words); let p = text(&mut words); let l = text(&mut words); hex($lane::known_hosts_after(&e, &p, &l).out()) }
            _ => panic!("unknown operation {op}"),
        };
        assert!(words.next().is_none(), "unused input in {}", $line);
        answer
    }};
}

struct Sample { ns: u128, allocs: usize, peak: usize }

fn smoke(label: &str, rounds: usize, hand: impl Fn() -> u64, pruv: impl Fn() -> u64) {
    assert_eq!(hand(), pruv(), "{label}: lanes disagree");
    let measure = |f: &dyn Fn() -> u64| {
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let c0 = CUR.load(Ordering::Relaxed);
        PEAK.store(c0, Ordering::Relaxed);
        let start = Instant::now();
        black_box(f());
        let ns = start.elapsed().as_nanos();
        Sample { ns, allocs: ALLOCS.load(Ordering::Relaxed) - a0, peak: PEAK.load(Ordering::Relaxed) - c0 }
    };
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        if round % 2 == 0 { h.push(measure(&hand)); p.push(measure(&pruv)); }
        else { p.push(measure(&pruv)); h.push(measure(&hand)); }
    }
    h.sort_by_key(|s| s.ns);
    p.sort_by_key(|s| s.ns);
    let (h, p) = (&h[rounds / 2], &p[rounds / 2]);
    println!("{label}: hand={}ns pruv={}ns ratio={:.3} allocs {}/{} peak_heap {}/{} bytes",
        h.ns, p.ns, p.ns as f64 / h.ns.max(1) as f64, p.allocs, h.allocs, p.peak, h.peak);
}

fn perf(rounds: usize) {
    // known_hosts: about 1 MiB, comma lists, blank lines, CRLF, a share of lines that the pattern drops.
    let mut hosts = String::new();
    let mut i = 0usize;
    while hosts.len() < (1 << 20) - 200 {
        match i % 5 {
            0 => hosts.push_str(&format!("host{i}.example.com,10.0.{}.{} ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{i:08}\r\n", i % 250, i % 200)),
            1 => hosts.push_str(&format!("[host{i}.example.com]:2222,[10.0.0.{}]:2222 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{i:08}\n", i % 250)),
            2 => hosts.push_str(&format!("target.example.com,alias{i} ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{i:08}\n")),
            3 => hosts.push_str("\n"),
            _ => hosts.push_str(&format!("  \t|1|abcdefghij{i}|klmnopqrst{i} ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQ{i:08}\r\n")),
        }
        i += 1;
    }
    let dirs: Vec<String> = (0..200).map(|k| format!("C:\\Program Files\\Tool{k}\\bin")).collect();
    let win_path = dirs.join(";");
    let posix_path = (0..200).map(|k| format!("/opt/tool{k}/bin")).collect::<Vec<_>>().join(":");
    let exts = ".COM;.EXE;.BAT;.CMD;.VBS;.JS;.WSF;.MSC";
    let digest = |items: &[String]| items.iter().map(|s| s.len() as u64 * 31 + s.as_bytes().last().map_or(0, |b| u64::from(*b))).sum::<u64>();
    smoke("known_hosts_after L (about 1 MiB, ~11000 lines)", rounds,
        || hand::known_hosts_after(black_box(&hosts), "target.example.com", "line").len() as u64,
        || sol::known_hosts_after(black_box(&hosts), "target.example.com", "line").out().len() as u64);
    smoke("tool_candidates M (win32 PATH of 200 dirs x 8 PATHEXT, 20 calls)", rounds,
        || (0..20).map(|_| digest(&hand::tool_candidates("ssh", true, "C:\\Windows", exts, black_box(&win_path), 59))).sum(),
        || (0..20).map(|_| digest(&sol::tool_candidates("ssh", true, "C:\\Windows", exts, black_box(&win_path), 59))).sum());
    smoke("tool_candidates posix M (PATH of 200 dirs, 200 calls)", rounds,
        || (0..200).map(|_| digest(&hand::tool_candidates("ssh", false, "", "", black_box(&posix_path), 58))).sum(),
        || (0..200).map(|_| digest(&sol::tool_candidates("ssh", false, "", "", black_box(&posix_path), 58))).sum());
    let names = ["Spica's MacBook Pro", "desktop-01", "\u{d55c}\u{ae00}-laptop", "a-very-long-device-name-that-goes-past-the-forty-eight-byte-limit-for-sure"];
    smoke("key_comment tiny (200000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..200_000usize { n += hand::key_comment(black_box(names[k % 4])).len() as u64; }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..200_000usize { n += sol::key_comment(black_box(names[k % 4])).out().len() as u64; }
        n
    });
    smoke("app_path win tiny (100000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..100_000i64 { n += hand::app_path(black_box("C:\\Users\\someone\\AppData\\Roaming\\Lair"), k % 3, true).len() as u64; }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..100_000i64 { n += sol::app_path(black_box("C:\\Users\\someone\\AppData\\Roaming\\Lair"), k % 3, true).out().len() as u64; }
        n
    });
    smoke("known_pattern tiny (500000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..500_000i64 { n += hand::known_pattern(black_box("host.example.com"), if k % 2 == 0 { 22 } else { 2000 + k % 100 }).len() as u64; }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..500_000i64 { n += sol::known_pattern(black_box("host.example.com"), if k % 2 == 0 { 22 } else { 2000 + k % 100 }).out().len() as u64; }
        n
    });
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("perf") {
        perf(std::env::args().nth(2).unwrap().parse().unwrap());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", case!(hand, line), case!(sol, line));
    }
}
