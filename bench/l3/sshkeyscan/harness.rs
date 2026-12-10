#![allow(dead_code, unused_imports)]
// LMAP-BV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm
// result type (`PruvText`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1.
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
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }

// the case text `type|base64|line` is built here from the record; the judge's numbers for enums live only here
macro_rules! type_name {
    ($m:ident, $k:expr) => {{
        match $k {
            $m::SshKeyType::Ed25519 => "ssh-ed25519",
            $m::SshKeyType::EcdsaNistp256 => "ecdsa-sha2-nistp256",
            $m::SshKeyType::Rsa => "ssh-rsa",
        }
    }};
}
macro_rules! keyscan {
    ($m:ident, $o:expr) => {{
        match $m::parse_keyscan_output($o) {
            Some(k) => hx(format!("{}|{}|{}", type_name!($m, k.key_type), k.base64.as_str(), k.line.as_str()).as_bytes()),
            None => "N".into(),
        }
    }};
}
macro_rules! verdict {
    ($m:ident, $v:expr) => {{
        match $v {
            $m::XpropVerdict::Read => 0u64,
            $m::XpropVerdict::Mismatch => 1,
            $m::XpropVerdict::Failed => 2,
        }
    }};
}
// the host's l126-129 around the pure steps: pattern = known_hosts_pattern(route), then the some() over the read text
macro_rules! known {
    ($m:ident, $host:expr, $port:expr, $ty:expr, $b64:expr, $text:expr) => {{
        let p = $m::known_hosts_pattern($host, $port);
        let ps = std::str::from_utf8(p.text()).unwrap();
        format!("{}|{}", hx(p.text()), $m::known_text_has($text, ps, $ty, $b64) as u8)
    }};
}
macro_rules! forb {
    ($m:ident, $port:expr, $ts:expr) => {{
        format!("{}|{}", $m::forbidden_remote_port($port, $ts) as u8, $m::ssh_forbidden_remote_port())
    }};
}
// read: `0|fullscreen|atoms`; mismatch / failed: `1|-|-` / `2|-|-`
macro_rules! xprop {
    ($m:ident, $out:expr, $pid:expr) => {{
        let v = verdict!($m, $m::xprop_verdict($out, $pid));
        if v == 0 {
            let a = $m::xprop_atoms($out);
            format!("0|{}|{}", $m::xprop_fullscreen($out) as u8, hx(a.text()))
        } else {
            format!("{v}|-|-")
        }
    }};
}

// K output | H host port type base64 text | U text | P link | C code | F port has tailscale | X stdout pid
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "K" => { let t = unhex(w[1]); (keyscan!(hand, &t), keyscan!(sol, &t)) }
        "H" => {
            let (host, port, ty, b, text) = (unhex(w[1]), w[2].parse::<i64>().unwrap(), unhex(w[3]), unhex(w[4]), unhex(w[5]));
            (known!(hand, &host, port, &ty, &b, &text), known!(sol, &host, port, &ty, &b, &text))
        }
        "U" => { let t = unhex(w[1]); ((hand::uuid_ok(&t) as u8).to_string(), (sol::uuid_ok(&t) as u8).to_string()) }
        "P" => { let t = unhex(w[1]); ((hand::pair_link_ok(&t) as u8).to_string(), (sol::pair_link_ok(&t) as u8).to_string()) }
        "C" => { let t = unhex(w[1]); ((hand::pair_code_ok(&t) as u8).to_string(), (sol::pair_code_ok(&t) as u8).to_string()) }
        "F" => {
            let (port, has, ts) = (w[1].parse::<i64>().unwrap(), w[2] == "1", w[3].parse::<i64>().unwrap());
            let ts = if has { Some(ts) } else { None };
            (forb!(hand, port, ts), forb!(sol, port, ts))
        }
        "X" => { let (t, pid) = (unhex(w[1]), w[2].parse::<i64>().unwrap()); (xprop!(hand, &t, pid), xprop!(sol, &t, pid)) }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const ED: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIHq3m2Vd0b8nE6yqf9Xc3hTzv2YpQ1kLrJ0aBcDeFgHi";

// ssh-keyscan output: M = a comment line and the key line; L = 10,000 lines (comments and other key types), the
// ed25519 line last
fn perf_keyscan(lines: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut t = String::new();
    for i in 0..lines - 1 {
        match xs(&mut s) % 3 {
            0 => t.push_str(&format!("# 100.64.{}.{}:2222 SSH-2.0-OpenSSH_9.6p1 Ubuntu-3ubuntu13\n", i % 250, i % 7)),
            1 => t.push_str(&format!("100.64.{}.9 ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTY{i}\r\n", i % 250)),
            _ => t.push_str(&format!("100.64.{}.9 ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQC{i}\n", i % 250)),
        }
    }
    t.push_str(&format!("100.64.0.9 ssh-ed25519 {ED}\n"));
    t
}

// known_hosts text of `lines` lines, the match on the last line
fn perf_known(lines: usize) -> String {
    let mut t = String::new();
    for i in 0..lines - 1 {
        t.push_str(&format!("[100.64.{}.{}]:2222,host{} ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{:08}\n", i % 250, i % 9, i, i));
    }
    t.push_str(&format!("box,[100.64.0.9]:2222 ssh-ed25519 {ED}\n"));
    t
}

// xprop outputs: read (with and without fullscreen), not found, mismatch
fn perf_xprop(count: usize) -> Vec<String> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    (0..count).map(|i| match xs(&mut s) % 4 {
        0 => "_NET_WM_PID(CARDINAL) = 41234\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_MAXIMIZED_VERT, _NET_WM_STATE_MAXIMIZED_HORZ, _NET_WM_STATE_FULLSCREEN\n".to_string(),
        1 => "_NET_WM_PID(CARDINAL) = 41234\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_MAXIMIZED_VERT, _NET_WM_STATE_FOCUSED\n".to_string(),
        2 => "_NET_WM_PID(CARDINAL) = 41234\n_NET_WM_STATE:  not found.\n".to_string(),
        _ => format!("_NET_WM_PID(CARDINAL) = {}\n_NET_WM_STATE(ATOM) = _NET_WM_STATE_HIDDEN\n", 41234 + i),
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! xprop_sum {
    ($m:ident, $outs:expr) => {{
        $outs.iter().map(|o| {
            let o = black_box(o.as_str());
            let v = verdict!($m, $m::xprop_verdict(o, 41234));
            v + $m::xprop_fullscreen(o) as u64 + $m::xprop_atoms(o).text().len() as u64
        }).sum::<u64>()
    }};
}

struct Inputs { scan: String, reps_scan: usize, known: String, reps_known: usize, outs: Vec<String>, reps_x: usize }
fn inputs(cell: &str) -> Inputs {
    let m = cell == "M";
    let (scan, reps_scan) = if m { (perf_keyscan(2), 4096usize) } else { (perf_keyscan(10000), 4usize) };
    let (known, reps_known) = if m { (perf_known(10), 4096usize) } else { (perf_known(10000), 4usize) };
    let (outs, reps_x) = if m { (perf_xprop(1), 4096usize) } else { (perf_xprop(10000), 1usize) };
    Inputs { scan, reps_scan, known, reps_known, outs, reps_x }
}

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);
fn lanes(it: &Inputs) -> Vec<Lane<'_>> {
    let Inputs { scan, reps_scan, known, reps_known, outs, reps_x } = it;
    let (reps_scan, reps_known, reps_x) = (*reps_scan, *reps_known, *reps_x);
    let pattern = "[100.64.0.9]:2222";
    vec![
        ("keyscan_hand", Box::new(move || (0..reps_scan).map(|_| {
            hand::parse_keyscan_output(black_box(scan.as_str())).map_or(0, |k| (k.base64.as_str().len() + k.line.as_str().len()) as u64)
        }).sum())),
        ("keyscan_pruv", Box::new(move || (0..reps_scan).map(|_| {
            sol::parse_keyscan_output(black_box(scan.as_str())).map_or(0, |k| (k.base64.as_str().len() + k.line.as_str().len()) as u64)
        }).sum())),
        ("known_hand", Box::new(move || (0..reps_known).map(|_| {
            hand::known_text_has(black_box(known.as_str()), pattern, "ssh-ed25519", ED) as u64 + 1
        }).sum())),
        ("known_pruv", Box::new(move || (0..reps_known).map(|_| {
            sol::known_text_has(black_box(known.as_str()), pattern, "ssh-ed25519", ED) as u64 + 1
        }).sum())),
        ("xprop_hand", Box::new(move || (0..reps_x).map(|_| xprop_sum!(hand, outs)).sum())),
        ("xprop_pruv", Box::new(move || (0..reps_x).map(|_| xprop_sum!(sol, outs)).sum())),
    ]
}

fn perf(rounds: usize, cell: &str) {
    let it = inputs(cell);
    let lanes = lanes(&it);
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

// allocations and peak heap of one run of one lane (the runner reads max RSS of this process)
fn mem(cell: &str, lane: &str) {
    let it = inputs(cell);
    let lanes = lanes(&it);
    let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> | mem <M|L> <lane>"),
    }
}
