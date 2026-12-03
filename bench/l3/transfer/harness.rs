#![allow(dead_code, unused_imports)]
// LMAP-J harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@.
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

fn unhex(s: &str) -> String {
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hexarg(w: &[&str], i: usize) -> String { if w[i] == "-" { String::new() } else { unhex(w[i]) } }
fn nums(s: &str) -> Vec<i64> { if s == "-" { vec![] } else { s.split(',').map(|x| x.parse().unwrap()).collect() } }

fn err_hand(e: hand::SettingsError) -> &'static str {
    use hand::SettingsError::*;
    match e { PeerOffline => "peer-offline", PeerOutdated => "peer-outdated", Denied => "denied", Failed => "failed" }
}
fn err_sol(e: sol::SettingsError) -> &'static str {
    use sol::SettingsError::*;
    match e { PeerOffline => "peer-offline", PeerOutdated => "peer-outdated", Denied => "denied", Failed => "failed" }
}
fn serr_hand(k: i64) -> Option<hand::SettingsError> {
    use hand::SettingsError::*;
    match k { 0 => Some(PeerOffline), 1 => Some(PeerOutdated), 2 => Some(Denied), 3 => Some(Failed), _ => None }
}
fn serr_sol(k: i64) -> Option<sol::SettingsError> {
    use sol::SettingsError::*;
    match k { 0 => Some(PeerOffline), 1 => Some(PeerOutdated), 2 => Some(Denied), 3 => Some(Failed), _ => None }
}

fn session(n: i64, out: &[i64]) -> String {
    if n < 0 { return "bad".into(); }
    out.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")
}

// S local present phase joined ends permission participant  (strings hex, "-" empty; ends comma list, "-" none)
// E app serr                                                  (serr -1 none, 0..3)
// R op a b c d joined ends                                    (comma lists)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "S" => {
            let (local, present) = (w[1] == "1", w[2] == "1");
            let (phase, joined, perm) = (hexarg(&w, 3), hexarg(&w, 4), hexarg(&w, 6));
            let ends = nums(w[5]);
            let part = w[7] == "1";
            format!("{}|{}", hand::peer_test(local, present, &phase, &joined, &ends, &perm, part),
                sol::peer_test(local, present, &phase, &joined, &ends, &perm, part))
        }
        "E" => {
            let app = hexarg(&w, 1);
            let k: i64 = w[2].parse().unwrap();
            format!("{}|{}", err_hand(hand::error_of(&app, serr_hand(k))), err_sol(sol::error_of(&app, serr_sol(k))))
        }
        "R" => {
            let (op, a, b, c, d) = (nums(w[1]), nums(w[2]), nums(w[3]), nums(w[4]), nums(w[5]));
            let joined = hexarg(&w, 6);
            let ends = nums(w[7]);
            let mut oh = vec![0i64; op.len()];
            let mut op_ = vec![0i64; op.len()];
            let nh = hand::registry_session_test(&op, &a, &b, &c, &d, &joined, &ends, &mut oh);
            let np = sol::registry_session_test(&op, &a, &b, &c, &d, &joined, &ends, &mut op_);
            format!("{}|{}", session(nh, &oh), session(np, &op_))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
struct PeerIn { local: bool, present: bool, phase: &'static str, joined: String, ends: Vec<i64>, perm: &'static str, part: bool }

fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn peer_inputs(n: usize) -> Vec<PeerIn> {
    const PH: [&str; 4] = ["connected", "connected", "connecting", "closed"];
    const FEAT: [&str; 6] = ["remote-screen", "files", "settings-compare", "terminal", "settings-compar", "ai"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        let k = (r % 6) as usize;
        let (mut joined, mut ends) = (String::new(), Vec::new());
        for j in 0..k { joined.push_str(FEAT[(r as usize >> 8).wrapping_add(j * 5) % 6]); ends.push(joined.len() as i64); }
        PeerIn { local: r & 0xff == 0, present: r & 0x700 != 0, phase: PH[(r >> 12) as usize % 4], joined, ends,
            perm: if r & 0x10000 != 0 { "full" } else { "view-only" }, part: r & 0x60000 == 0 }
    }).collect()
}

struct Session { op: Vec<i64>, a: Vec<i64>, b: Vec<i64>, c: Vec<i64>, d: Vec<i64>, joined: String, ends: Vec<i64> }

// A long session over 32 contents ids and 8 windows: adds (some staged), focus, activate, lastFocused; nothing destroyed.
fn session_inputs(n: usize) -> Session {
    const T: [&str; 3] = ["local", "host-a", "host-b"];
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut x = Session { op: vec![], a: vec![], b: vec![], c: vec![], d: vec![], joined: String::new(), ends: vec![] };
    let mut page = vec![0i64; 33];
    let mut next = 0i64;
    for _ in 0..n {
        let r = xs(&mut s);
        let kind = r % 10;
        let (mut op, mut a, mut b, mut c, mut d) = (0i64, (r >> 8) as i64 % 8, 1 + (r >> 16) as i64 % 32, -1i64, 0i64);
        let mut text = "";
        if kind < 3 {
            op = 0; c = ((r >> 24) & 1) as i64; text = T[(r >> 28) as usize % 3]; next += 1; page[b as usize] = next;
        } else if kind < 6 {
            op = 2;
        } else if kind < 8 {
            op = 3; a = page[b as usize]; let o = 1 + (r >> 32) as i64 % 32; c = page[o as usize]; d = o;
        } else {
            op = 6; c = ((r >> 24) & 1) as i64; text = T[(r >> 28) as usize % 3];
        }
        x.op.push(op); x.a.push(a); x.b.push(b); x.c.push(c); x.d.push(d);
        x.joined.push_str(text); x.ends.push(x.joined.len() as i64);
    }
    x
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let ins = peer_inputs(n);
    let ss = session_inputs(n);
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [
        ("peer_hand", &|| ins.iter().map(|p| hand::peer_test(black_box(p.local), p.present, p.phase, &p.joined, &p.ends, p.perm, p.part) as u64).sum()),
        ("peer_pruv", &|| ins.iter().map(|p| sol::peer_test(black_box(p.local), p.present, p.phase, &p.joined, &p.ends, p.perm, p.part) as u64).sum()),
        ("registry_hand", &|| { let mut o = vec![0i64; n];
            hand::registry_session_test(black_box(&ss.op), &ss.a, &ss.b, &ss.c, &ss.d, &ss.joined, &ss.ends, &mut o) as u64 + o.iter().sum::<i64>() as u64 }),
        ("registry_pruv", &|| { let mut o = vec![0i64; n];
            sol::registry_session_test(black_box(&ss.op), &ss.a, &ss.b, &ss.c, &ss.d, &ss.joined, &ss.ends, &mut o) as u64 + o.iter().sum::<i64>() as u64 }),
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
