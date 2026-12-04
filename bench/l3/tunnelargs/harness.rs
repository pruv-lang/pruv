#![allow(dead_code, unused_imports)]
// LMAP-U harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (everything above the ARGS line on rs/llvm) and @TXT@ (the six *Args entries, bare
// Vec<String> results: the same file on rs/rust, a stub on rs/llvm where they wait on LG-27 / LG-25, so TXT_WAIT is true).
// The hand Rust is @HAND@. Text results are printed as hex, so any byte survives the line format.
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
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn opt(r: Option<String>) -> String { match r { Some(s) => format!("S{}", hx(&s)), None => "N".into() } }
fn b(x: bool) -> u8 { x as u8 }
// An owned Pruv text result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl).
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
                4 => words(hand::run_args(port, &s[0], &s[1])),
                _ => words(hand::run_token_args(port)),
            };
            let p = if TXT_WAIT { "wait".into() } else {
                match k {
                    0 => words(txt::login_args()),
                    1 => words(txt::create_args(&s[0], &s[1], &s[2])),
                    2 => words(txt::route_dns_args(&s[0], &s[1], &s[2])),
                    3 => words(txt::delete_args(&s[0], &s[1])),
                    4 => words(txt::run_args(port, &s[0], &s[1])),
                    _ => words(txt::run_token_args(port)),
                }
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

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let sum_o = |r: Option<String>| r.map(|s| s.len() as u64).unwrap_or(1);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("parse_hand", Box::new(|| (0..n).map(|i| sum_o(hand::parse_cloudflared_version(black_box(&it.outs[i])))
            + sum_o(hand::parse_login_url(black_box(&it.logins[i])))).sum())),
        ("parse_pruv", Box::new(|| (0..n).map(|i| sum_o(sol::parse_cloudflared_version(black_box(&it.outs[i])))
            + sum_o(sol::parse_login_url(black_box(&it.logins[i])))).sum())),
        ("names_hand", Box::new(|| (0..n).map(|i| hand::version_at_least(black_box(&it.vers[i].0), &it.vers[i].1) as u64
            + hand::is_domain_name(black_box(&it.names[i])) as u64 * 2
            + hand::default_subdomain(black_box(&it.comps[i].0), &it.comps[i].1).len() as u64
            + hand::tunnel_cname_target(black_box(&it.comps[i].1)).len() as u64).sum())),
        ("names_pruv", Box::new(|| (0..n).map(|i| sol::version_at_least(black_box(&it.vers[i].0), &it.vers[i].1) as u64
            + sol::is_domain_name(black_box(&it.names[i])) as u64 * 2
            + sol::default_subdomain(black_box(&it.comps[i].0), &it.comps[i].1).text().len() as u64
            + sol::tunnel_cname_target(black_box(&it.comps[i].1)).text().len() as u64).sum())),
    ];
    if !TXT_WAIT {
        lanes.push(("args_hand", Box::new(|| (0..n).map(|i| hand::create_args(black_box("/home/u/.cloudflared/cert.pem"),
            &it.comps[i].1, &it.names[i]).len() as u64).sum())));
        lanes.push(("args_pruv", Box::new(|| (0..n).map(|i| txt::create_args(black_box("/home/u/.cloudflared/cert.pem"),
            &it.comps[i].1, &it.names[i]).len() as u64).sum())));
        lanes.push(("run_hand", Box::new(|| (0..n).map(|i| hand::run_args(black_box(20000 + i as i64),
            "/home/u/.lair/cloudflared.yml", &it.comps[i].1)[5].len() as u64).sum())));
        lanes.push(("run_pruv", Box::new(|| (0..n).map(|i| txt::run_args(black_box(20000 + i as i64),
            "/home/u/.lair/cloudflared.yml", &it.comps[i].1)[5].len() as u64).sum())));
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
