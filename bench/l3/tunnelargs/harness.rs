#![allow(dead_code, unused_imports)]
// LMAP-U harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> <what> <lane>` times one
// lane of one cell. The compiled Pruv module is @SOL@, the hand Rust @HAND@. Text results are printed as hex, so any
// byte survives the line format.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }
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

// V hex            parseCloudflaredVersion
// U hex            parseLoginUrl
// A hex hex        versionAtLeast(a, b)
// N hex            isSubdomainLabel isDomainName tunnelCnameTarget
// D hex hex        defaultSubdomain(computerName, hostId)
// F hex hex        fqdnOf(subdomain, zone)
// G k port hex*    *Args: k 0 login, 1 create(cert, cred, name), 2 routeDns(cert, id, fqdn), 3 delete(cert, id),
//                  4 run(port, config, id), 5 runToken(port); unused words are `-`
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "V" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::parse_cloudflared_version(&t)), opt(sol::parse_cloudflared_version(&t))) }
        "U" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::parse_login_url(&t)), opt(sol::parse_login_url(&t))) }
        "A" => {
            let (x, y) = (unhex(w[1]), unhex(w[2]));
            format!("{}\t{}", b(hand::version_at_least(&x, &y)), b(sol::version_at_least(&x, &y)))
        }
        "N" => {
            let v = unhex(w[1]);
            let h = format!("{} {} {}", b(hand::is_subdomain_label(&v)), b(hand::is_domain_name(&v)), hx(&hand::tunnel_cname_target(&v)));
            let p = format!("{} {} {}", b(sol::is_subdomain_label(&v)), b(sol::is_domain_name(&v)), hx(&sol::tunnel_cname_target(&v).text()));
            format!("{h}\t{p}")
        }
        "D" => {
            let (x, y) = (unhex(w[1]), unhex(w[2]));
            format!("{}\t{}", hx(&hand::default_subdomain(&x, &y)), hx(&sol::default_subdomain(&x, &y).text()))
        }
        "F" => {
            let (x, y) = (unhex(w[1]), unhex(w[2]));
            format!("{}\t{}", hx(&hand::fqdn_of(&x, &y)), hx(&sol::fqdn_of(&x, &y).text()))
        }
        "G" => {
            let k: i64 = w[1].parse().unwrap();
            let port: i64 = w[2].parse().unwrap();
            let s: Vec<String> = w[3..6].iter().map(|x| if *x == "-" { String::new() } else { unhex(x) }).collect();
            let h = match k {
                0 => words(hand::login_args()),
                1 => words(hand::create_args(&s[0], &s[1], &s[2])),
                2 => words(hand::route_dns_args(&s[0], &s[1], &s[2])),
                3 => words(hand::delete_args(&s[0], &s[1])),
                4 => words(hand::run_args(&hand::RunOptions { metrics_port: port, config_path: s[0].clone(), tunnel_id: s[1].clone() })),
                _ => words(hand::run_token_args(hand::RunTokenOptions { metrics_port: port })),
            };
            let p = match k {
                0 => words(sol::login_args()),
                1 => words(sol::create_args(&s[0], &s[1], &s[2])),
                2 => words(sol::route_dns_args(&s[0], &s[1], &s[2])),
                3 => words(sol::delete_args(&s[0], &s[1])),
                4 => words(sol::run_args(&sol::RunOptions { metrics_port: port, config_path: s[0].clone(), tunnel_id: s[1].clone() })),
                _ => words(sol::run_token_args(sol::RunTokenOptions { metrics_port: port })),
            };
            format!("{h}\t{p}")
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n cloudflared outputs, n login texts, n version pairs, n host names, n (computer name, host id) pairs
struct Inputs { outs: Vec<String>, logins: Vec<String>, vers: Vec<(String, String)>, names: Vec<String>, comps: Vec<(String, String)> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut it = Inputs { outs: vec![], logins: vec![], vers: vec![], names: vec![], comps: vec![] };
    for i in 0..n {
        let r = xs(&mut s);
        it.outs.push(format!("cloudflared version {}.{}.{} (built {}-{:02}-{:02}-{:04} UTC)", 2020 + r % 6, (r >> 8) % 13,
            (r >> 12) % 10, 2020 + (r >> 16) % 6, 1 + (r >> 20) % 12, 1 + (r >> 24) % 28, (r >> 28) % 10000));
        it.logins.push(format!("Please open the following URL and log in with your Cloudflare account:\n\n\
            https://dash.cloudflare.com/argotunnel?aud=&callback=https%3A%2F%2Flogin.cloudflareaccess.org%2F{:016x}\n\n\
            Leave cloudflared running to download the cert automatically.", r));
        it.vers.push((format!("{}.{}.{}", 2024 + r % 3, (r >> 4) % 12, (r >> 8) % 4), format!("2025.{}.{}", (r >> 12) % 12, (r >> 16) % 4)));
        it.names.push(match r % 3 {
            0 => format!("lair-host-{}.example{}.com", (r >> 8) % 1000, i % 7),
            1 => format!("Bad_Name{}.-x", i % 9),
            _ => format!("pc{}.ts.net", (r >> 8) % 100000),
        });
        it.comps.push((format!("{}'s MacBook Pro ({}).local", ["Ann", "BOB", "Chloé", "dev-01"][(r % 4) as usize], (r >> 8) % 10),
            format!("{:08X}-{:04x}-4abc", (r >> 16) as u32, (r >> 48) as u16)));
    }
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, what: &str, lane: &str) {
    let it = inputs(n);
    let sum_o = |r: Option<String>| r.map(|s| s.len() as u64).unwrap_or(1);
    let cert = "/home/u/.cloudflared/cert.pem";
    let yml = "/home/u/.lair/cloudflared.yml";
    let f: Box<dyn Fn() -> u64 + '_> = match (what, lane) {
        ("parse", "hand") => Box::new(|| (0..n).map(|i| sum_o(hand::parse_cloudflared_version(black_box(&it.outs[i])))
            + sum_o(hand::parse_login_url(black_box(&it.logins[i])))).sum()),
        ("parse", "pruv") => Box::new(|| (0..n).map(|i| sum_o(sol::parse_cloudflared_version(black_box(&it.outs[i])))
            + sum_o(sol::parse_login_url(black_box(&it.logins[i])))).sum()),
        ("names", "hand") => Box::new(|| (0..n).map(|i| hand::version_at_least(black_box(&it.vers[i].0), &it.vers[i].1) as u64
            + hand::is_domain_name(black_box(&it.names[i])) as u64 * 2
            + hand::default_subdomain(black_box(&it.comps[i].0), &it.comps[i].1).len() as u64
            + hand::tunnel_cname_target(black_box(&it.comps[i].1)).len() as u64).sum()),
        ("names", "pruv") => Box::new(|| (0..n).map(|i| sol::version_at_least(black_box(&it.vers[i].0), &it.vers[i].1) as u64
            + sol::is_domain_name(black_box(&it.names[i])) as u64 * 2
            + sol::default_subdomain(black_box(&it.comps[i].0), &it.comps[i].1).text().len() as u64
            + sol::tunnel_cname_target(black_box(&it.comps[i].1)).text().len() as u64).sum()),
        ("args", "hand") => Box::new(|| (0..n).map(|i| hand::create_args(black_box(cert), &it.comps[i].1, &it.names[i]).len() as u64).sum()),
        ("args", "pruv") => Box::new(|| (0..n).map(|i| sol::create_args(black_box(cert), &it.comps[i].1, &it.names[i]).len() as u64).sum()),
        ("run", "hand") => Box::new(|| (0..n).map(|i| hand::run_args(black_box(&hand::RunOptions { metrics_port: 20000 + i as i64,
            config_path: String::from(yml), tunnel_id: it.comps[i].1.clone() }))[5].len() as u64).sum()),
        ("run", "pruv") => Box::new(|| (0..n).map(|i| sol::run_args(black_box(&sol::RunOptions { metrics_port: 20000 + i as i64,
            config_path: String::from(yml), tunnel_id: it.comps[i].1.clone() }))[5].len() as u64).sum()),
        _ => panic!("bad lane {what} {lane}"),
    };
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let base = CUR.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        sum = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - base;
    let m = median(times);
    println!("{{\"median_ns\":{m},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"max_rss_raw\":{},\"check\":{sum}}}",
        max_rss_raw());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4], &args[5]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <what> <lane>"),
    }
}
