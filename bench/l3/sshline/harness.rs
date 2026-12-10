#![allow(dead_code, unused_imports)]
// LMAP-Q harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes in
// alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads max RSS).
// The compiled Pruv module is @SOL@, the hand Rust @HAND@.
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

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
// A String result is String on rs/rust and PruvText on rs/llvm (K14G2-S1): both read through as_str().
macro_rules! opt { ($r:expr) => { match $r { Some(s) => format!("S{}", s.as_str()), None => "N".to_string() } } }
macro_rules! sum_o { ($r:expr) => { match $r { Some(s) => s.as_str().len() as u64, None => 1 } } }
fn opti(r: Option<usize>) -> String { match r { Some(v) => format!("S{v}"), None => "N".into() } }

// The enums of both sides <-> the judge's integers (KEY_TYPES order; the manager union order). Only here.
const TYPE_NAMES: [&str; 3] = ["ssh-ed25519", "ecdsa-sha2-nistp256", "ssh-rsa"];
macro_rules! enum_maps {
    ($m:ident, $kind:ident, $manager:ident, $index:ident) => {
        fn $kind(k: $m::SshKeyType) -> usize {
            match k { $m::SshKeyType::Ed25519 => 0, $m::SshKeyType::EcdsaNistp256 => 1, $m::SshKeyType::Rsa => 2 }
        }
        fn $manager(i: usize) -> $m::PackageManager {
            match i { 0 => $m::PackageManager::AptGet, 1 => $m::PackageManager::Dnf, 2 => $m::PackageManager::Zypper,
                3 => $m::PackageManager::Pacman, _ => panic!("manager {i}") }
        }
        fn $index(m: $m::PackageManager) -> usize {
            match m { $m::PackageManager::AptGet => 0, $m::PackageManager::Dnf => 1, $m::PackageManager::Zypper => 2,
                $m::PackageManager::Pacman => 3 }
        }
    };
}
enum_maps!(hand, hand_kind, hand_manager, hand_index);
enum_maps!(sol, sol_kind, sol_manager, sol_index);
// `type|base64|line` from the record
macro_rules! key_text {
    ($r:expr, $kind:ident) => {
        match $r {
            Some(k) => format!("S{}|{}|{}", TYPE_NAMES[$kind(k.key_type)], k.base64.as_str(), k.line.as_str()),
            None => "N".to_string(),
        }
    };
}
fn b(x: bool) -> u8 { x as u8 }

// Q hex            isValidSshHost isIpv4 isTailscaleAddress keyType of one text
// P port           isValidSshPort
// K hex            parseSshPublicKey (printed `type|base64|line`)
// L hex port hex   buildKnownHostsLine(host, port, hostKey)
// M ids avail      pickPackageManager (ids: comma-separated hex or -, avail: comma-separated codes or -)
// E m installed hex buildLinuxEnableCommand (m: code or -)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "Q" => {
            let v = unhex(w[1]);
            let kh: i64 = match hand::key_type_of(&v) { Some(k) => hand_kind(k) as i64, None => -1 };
            let ks: i64 = match sol::key_type_of(&v) { Some(k) => sol_kind(k) as i64, None => -1 };
            let h = format!("{} {} {} {kh}", b(hand::is_valid_ssh_host(&v)), b(hand::is_ipv4(&v)), b(hand::is_tailscale_address(&v)));
            let p = format!("{} {} {} {ks}", b(sol::is_valid_ssh_host(&v)), b(sol::is_ipv4(&v)), b(sol::is_tailscale_address(&v)));
            format!("{h}\t{p}")
        }
        "P" => {
            let port: i64 = w[1].parse().unwrap();
            format!("{}\t{}", b(hand::is_valid_ssh_port(port)), b(sol::is_valid_ssh_port(port)))
        }
        "K" => {
            let t = unhex(w[1]);
            format!("{}\t{}", key_text!(hand::parse_ssh_public_key(&t), hand_kind), key_text!(sol::parse_ssh_public_key(&t), sol_kind))
        }
        "L" => {
            let (h, port, k) = (unhex(w[1]), w[2].parse::<i64>().unwrap(), unhex(w[3]));
            format!("{}\t{}", opt!(hand::build_known_hosts_line(&h, port, &k)), opt!(sol::build_known_hosts_line(&h, port, &k)))
        }
        "M" => {
            let ids: Vec<String> = if w[1] == "-" { vec![] } else { w[1].split(',').map(unhex).collect() };
            let avail: Vec<usize> = if w[2] == "-" { vec![] } else { w[2].split(',').map(|x| x.parse().unwrap()).collect() };
            let ha: Vec<hand::PackageManager> = avail.iter().map(|&i| hand_manager(i)).collect();
            let sa: Vec<sol::PackageManager> = avail.iter().map(|&i| sol_manager(i)).collect();
            format!("{}\t{}", opti(hand::pick_package_manager(&ids, &ha).map(hand_index)),
                opti(sol::pick_package_manager(&ids, &sa).map(sol_index)))
        }
        "E" => {
            let m: Option<usize> = if w[1] == "-" { None } else { Some(w[1].parse().unwrap()) };
            let inst = w[2] == "1";
            let u = unhex(w[3]);
            format!("{}\t{}", opt!(hand::build_linux_enable_command(m.map(hand_manager), inst, &u)),
                opt!(sol::build_linux_enable_command(m.map(sol_manager), inst, &u)))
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

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

// pairs: hand then Pruv of one lane
fn lanes<'a>(it: &'a Inputs) -> Vec<Lane<'a>> {
    const AVAIL: [usize; 3] = [3, 1, 0];
    let n = it.hosts.len();
    let avail: Vec<hand::PackageManager> = AVAIL.iter().map(|&i| hand_manager(i)).collect();
    let avail2: Vec<sol::PackageManager> = AVAIL.iter().map(|&i| sol_manager(i)).collect();
    vec![
        ("hosts_hand", Box::new(move || it.hosts.iter().map(|h| hand::is_valid_ssh_host(black_box(h)) as u64 * 2
            + hand::is_tailscale_address(black_box(h)) as u64).sum())),
        ("hosts_pruv", Box::new(move || it.hosts.iter().map(|h| sol::is_valid_ssh_host(black_box(h)) as u64 * 2
            + sol::is_tailscale_address(black_box(h)) as u64).sum())),
        ("keys_hand", Box::new(move || it.keys.iter().map(|k| match hand::parse_ssh_public_key(black_box(k)) {
            Some(x) => (x.base64.len() + x.line.len()) as u64, None => 1 }).sum())),
        ("keys_pruv", Box::new(move || it.keys.iter().map(|k| match sol::parse_ssh_public_key(black_box(k)) {
            Some(x) => (x.base64.len() + x.line.len()) as u64, None => 1 }).sum())),
        ("known_hand", Box::new(move || (0..n).map(|i| sum_o!(hand::build_known_hosts_line(black_box(&it.hosts[i]), it.ports[i], &it.keys[i]))).sum())),
        ("known_pruv", Box::new(move || (0..n).map(|i| sum_o!(sol::build_known_hosts_line(black_box(&it.hosts[i]), it.ports[i], &it.keys[i]))).sum())),
        ("pick_hand", Box::new(move || it.ids.iter().map(|v| hand::pick_package_manager(black_box(v), &avail).map(hand_index).unwrap_or(9) as u64).sum())),
        ("pick_pruv", Box::new(move || it.ids.iter().map(|v| sol::pick_package_manager(black_box(v), &avail2).map(sol_index).unwrap_or(9) as u64).sum())),
        ("enable_hand", Box::new(move || (0..n).map(|i| sum_o!(hand::build_linux_enable_command(Some(hand_manager(i % 4)), i % 3 == 0, black_box(&it.units[i])))).sum())),
        ("enable_pruv", Box::new(move || (0..n).map(|i| sum_o!(sol::build_linux_enable_command(Some(sol_manager(i % 4)), i % 3 == 0, black_box(&it.units[i])))).sum())),
    ]
}

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let lanes = lanes(&it);
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for (_, f) in pair { black_box(f()); }
        for r in 0..rounds {
            for k in 0..2 {
                let j = (r + k) % 2;
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{},\"check\":{}}}", pair[j].0, median(times[j].clone()), sums[j]);
        }
    }
}

fn mem(n: usize, lane: &str) {
    let it = inputs(n);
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
