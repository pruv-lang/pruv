#![allow(dead_code, unused_imports)]
// LMAP-Q harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (validators) and @TXT@ (text entries: the same file on rs/rust, a stub on rs/llvm
// where those entries wait on L-LG11 / L-LG13 / LG-25, so TXT_WAIT is true there). The hand Rust is @HAND@.
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const TXT_WAIT: bool = @TXTWAIT@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt(r: Option<String>) -> String { match r { Some(s) => format!("S{s}"), None => "N".into() } }
fn opti(r: Option<i64>) -> String { match r { Some(v) => format!("S{v}"), None => "N".into() } }
fn b(x: bool) -> u8 { x as u8 }

// Q hex            isValidSshHost isIpv4 isTailscaleAddress keyType of one text
// P port           isValidSshPort
// K hex            parseSshPublicKey (driver `type|base64|line`)
// L hex port hex   buildKnownHostsLine(host, port, hostKey)
// M ids avail      pickPackageManager (ids: comma-separated hex or -, avail: comma-separated codes or -)
// E m installed hex buildLinuxEnableCommand (m: code or -)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let pw = |s: String| if TXT_WAIT { "wait".to_string() } else { s };
    match w[0] {
        "Q" => {
            let v = unhex(w[1]);
            let h = format!("{} {} {} {}", b(hand::is_valid_ssh_host(&v)), b(hand::is_ipv4(&v)), b(hand::is_tailscale_address(&v)),
                hand::key_type_of(&v));
            let p = format!("{} {} {} {}", b(sol::is_valid_ssh_host(&v)), b(sol::is_ipv4(&v)), b(sol::is_tailscale_address(&v)),
                sol::key_type_of(&v));
            format!("{h}\t{p}")
        }
        "P" => {
            let port: i64 = w[1].parse().unwrap();
            format!("{}\t{}", b(hand::is_valid_ssh_port(port)), b(sol::is_valid_ssh_port(port)))
        }
        "K" => {
            let t = unhex(w[1]);
            format!("{}\t{}", opt(hand::parse_test(&t)), pw(opt(txt::parse_test(&t))))
        }
        "L" => {
            let (h, port, k) = (unhex(w[1]), w[2].parse::<i64>().unwrap(), unhex(w[3]));
            format!("{}\t{}", opt(hand::build_known_hosts_line(&h, port, &k)), pw(opt(txt::build_known_hosts_line(&h, port, &k))))
        }
        "M" => {
            let ids: Vec<String> = if w[1] == "-" { vec![] } else { w[1].split(',').map(unhex).collect() };
            let avail: Vec<i64> = if w[2] == "-" { vec![] } else { w[2].split(',').map(|x| x.parse().unwrap()).collect() };
            format!("{}\t{}", opti(hand::pick_package_manager(&ids, &avail)), pw(opti(txt::pick_package_manager(&ids, &avail))))
        }
        "E" => {
            let m = if w[1] == "-" { None } else { Some(w[1].parse::<i64>().unwrap()) };
            let inst = w[2] == "1";
            let u = unhex(w[3]);
            format!("{}\t{}", opt(hand::build_linux_enable_command(m, inst, &u)), pw(opt(txt::build_linux_enable_command(m, inst, &u))))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// n hosts (Tailscale IPv4, other IPv4, host names, some bad), n keys (ed25519 / rsa lines with a comment, some bad),
// n ports, n units.
struct Inputs { hosts: Vec<String>, keys: Vec<String>, ports: Vec<i64>, units: Vec<String>, ids: Vec<Vec<String>> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut it = Inputs { hosts: vec![], keys: vec![], ports: vec![], units: vec![], ids: vec![] };
    let names = ["ubuntu", "debian", "fedora", "opensuse-leap", "arch", "alpine", "rocky", "linuxmint"];
    for i in 0..n {
        let r = xs(&mut s);
        it.hosts.push(match r % 4 {
            0 => format!("100.{}.{}.{}", 64 + (r >> 8) % 64, (r >> 16) % 256, (r >> 24) % 256),
            1 => format!("192.168.{}.{}", (r >> 8) % 300, (r >> 16) % 256),
            2 => format!("host-{}.example{}.local", (r >> 8) % 1000, i % 7),
            _ => format!("bad_host{}.-x", i % 9),
        });
        let mut k = if r & 16 == 0 { String::from("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5") } else { String::from("ssh-rsa AAAAB3NzaC1yc2E") };
        let body = if r & 16 == 0 { 47 } else { 354 };
        let mut t = r;
        for _ in 0..body { xs(&mut t); k.push(B64[(t % 64) as usize] as char); }
        if r & 16 == 0 { k.push_str("A"); } else { k.push_str("AA="); }
        if (r >> 5) % 5 == 0 { k.push('!'); }
        k.push_str(" user@machine\n");
        it.keys.push(k);
        it.ports.push(if r & 32 == 0 { 22 } else { 1 + ((r >> 12) % 70000) as i64 });
        it.units.push(if r & 64 == 0 { "ssh.service".into() } else { format!("sshd{}", i % 3) });
        it.ids.push(vec![names[((r >> 20) % 8) as usize].to_string(), names[((r >> 23) % 8) as usize].to_string()]);
    }
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let itr = &it;
    let avail: [i64; 3] = [3, 1, 0];
    let sum_o = |r: Option<String>| r.map(|s| s.len() as u64).unwrap_or(1);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("hosts_hand", Box::new(|| it.hosts.iter().map(|h| hand::is_valid_ssh_host(black_box(h)) as u64 * 2
            + hand::is_tailscale_address(black_box(h)) as u64).sum())),
        ("hosts_pruv", Box::new(|| it.hosts.iter().map(|h| sol::is_valid_ssh_host(black_box(h)) as u64 * 2
            + sol::is_tailscale_address(black_box(h)) as u64).sum())),
    ];
    if !TXT_WAIT {
        lanes.push(("known_hand", Box::new(move || (0..n).map(|i| sum_o(hand::build_known_hosts_line(black_box(&itr.hosts[i]), itr.ports[i], &itr.keys[i]))).sum())));
        lanes.push(("known_pruv", Box::new(move || (0..n).map(|i| sum_o(txt::build_known_hosts_line(black_box(&itr.hosts[i]), itr.ports[i], &itr.keys[i]))).sum())));
        lanes.push(("pick_hand", Box::new(move || itr.ids.iter().map(|v| hand::pick_package_manager(black_box(v), &avail).unwrap_or(9) as u64).sum())));
        lanes.push(("pick_pruv", Box::new(move || itr.ids.iter().map(|v| txt::pick_package_manager(black_box(v), &avail).unwrap_or(9) as u64).sum())));
        lanes.push(("enable_hand", Box::new(move || (0..n).map(|i| sum_o(hand::build_linux_enable_command(Some((i % 4) as i64), i % 3 == 0, black_box(&itr.units[i])))).sum())));
        lanes.push(("enable_pruv", Box::new(move || (0..n).map(|i| sum_o(txt::build_linux_enable_command(Some((i % 4) as i64), i % 3 == 0, black_box(&itr.units[i])))).sum())));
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
