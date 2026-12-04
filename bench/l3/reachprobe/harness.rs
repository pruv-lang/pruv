#![allow(dead_code, unused_imports)]
// LMAP-CA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes over n
// responses / n errors. The compiled Pruv module is the SOL path, the hand Rust the HAND path. The OUTIMPL slot adds
// the rs/llvm `PruvOwned<u8>` text result.
// Texts are `<hex>*<count>` runs joined by `+` (`-` for empty); outputs as judge.mjs prints them.
// Case lines:
//   RD <code> <message>                                           reasonItem(error) as `<kind>|<detail>`
//   CV <status> <body> <code> <cf-ray> <server> <address> <location> <location host>
//                                                                 classify as `<verdict>|<detail>`; the host's part:
//   lair = (body == 0), code = lair ? code : '', location host = new URL(location, address).hostname.toLowerCase()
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

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn text_of(w: &str) -> String {
    if w == "-" || w == "~" { return String::new(); }
    let mut s = String::new();
    for c in w.split('+') {
        let (h, k) = c.split_once('*').unwrap();
        s.push_str(&unhex(h).repeat(k.parse().unwrap()));
    }
    s
}
/// hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig)
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return b.iter().map(|x| format!("{x:02x}")).collect(); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = |i: usize| text_of(w[i]);
    match w[0] {
        "RD" => {
            let (cd, m) = (t(1), t(2));
            let h = format!("{}|{}", hand::reason_kind(&cd), dig(hand::reason_detail(&cd, &m).as_bytes()));
            let p = format!("{}|{}", sol::reason_kind(&cd), dig(sol::reason_detail(&cd, &m).bytes()));
            format!("{h}\t{p}")
        }
        "CV" => {
            let status: i64 = w[1].parse().unwrap();
            let lair = w[2] == "0";
            let code = if lair { t(3) } else { String::new() };
            let (cf, server, host) = (w[4] == "1", t(5), t(8));
            let h = format!("{}|{}", hand::classify_verdict(status, lair, &code, cf, &server, &host),
                            dig(hand::classify_detail(status, lair, &code, cf, &server, &host).as_bytes()));
            let p = format!("{}|{}", sol::classify_verdict(status, lair, &code, cf, &server, &host),
                            dig(sol::classify_detail(status, lair, &code, cf, &server, &host).bytes()));
            format!("{h}\t{p}")
        }
        x => panic!("bad case {x}"),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

/// one hand / Pruv lane pair, timed alternately (hand round, Pruv round, ...) so drift hits both: median ns and allocs
/// per round, and a check value folded from the results
fn pair(name: &str, n: &str, rounds: usize, mut fh: impl FnMut() -> u64, mut fp: impl FnMut() -> u64) {
    let (ch, cp) = (fh(), fp());
    let (mut th, mut tp, mut ah, mut ap) = (Vec::new(), Vec::new(), 0u64, 0u64);
    for _ in 0..rounds {
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let t0 = Instant::now();
        black_box(fh());
        th.push(t0.elapsed().as_nanos());
        let a1 = ALLOCS.load(Ordering::Relaxed);
        let t1 = Instant::now();
        black_box(fp());
        tp.push(t1.elapsed().as_nanos());
        ah += a1 - a0;
        ap += ALLOCS.load(Ordering::Relaxed) - a1;
    }
    println!("{{\"lane\":\"{name}_hand\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{ch}}}", median(th), ah / rounds as u64);
    println!("{{\"lane\":\"{name}_pruv\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{cp}}}", median(tp), ap / rounds as u64);
}

struct Resp { status: i64, lair: bool, code: String, cf: bool, server: String, host: String }

/// n responses over every branch: lair no-key / other codes, cf-ray or a Cloudflare server, 3xx with the guarded host
/// and near-miss hosts, plain statuses
fn responses(n: usize) -> Vec<Resp> {
    const ST: [i64; 10] = [401, 403, 302, 301, 399, 200, 404, 500, 300, 400];
    const SV: [&str; 5] = ["cloudflare", "nginx", "", "Cloudflare-nginx", "cloudflar proxy front edge"];
    const HOSTS: [&str; 6] = ["team.cloudflareaccess.com", "cloudflareaccess.com.evil.example", "xcloudflareaccess.com",
                              "cloudflareaccess.com", "lair.example.com", "a.b.cloudflareaccess.co"];
    const CODES: [&str; 3] = ["no-key", "bad-key", "rate-limited"];
    (0..n).map(|k| {
        let lair = k % 4 == 1;
        Resp { status: ST[k % ST.len()], lair, code: if lair { CODES[k / 4 % 3].to_string() } else { String::new() },
               cf: k % 3 == 0, server: SV[k % SV.len()].to_string(), host: HOSTS[k / 2 % HOSTS.len()].to_string() }
    }).collect()
}
/// n errors: OS codes, cert codes and raw messages, long and non-ASCII (astral chars around the 160-unit cut)
fn errors(n: usize) -> Vec<(String, String)> {
    const CD: [&str; 8] = ["ENOTFOUND", "ECONNREFUSED", "EPIPE", "ENETUNREACH", "ERR_TLS_CERT_ALTNAME_INVALID",
                           "DEPTH_ZERO_SELF_SIGNED_CERT", "EPROTO", ""];
    const UNIT: [&str; 3] = ["연결 실패: 원격 주소가 응답하지 않았어 ", "write EPROTO 😀 ssl3_read_bytes:tlsv1 alert ", "x é — "];
    (0..n).map(|k| {
        let mut m = String::new();
        while m.len() < 200 + (k % 7) * 60 { m.push_str(UNIT[(k + m.len()) % 3]); }
        (CD[k % CD.len()].to_string(), m)
    }).collect()
}

fn perf(rounds: usize, n: usize) {
    let rs = responses(n);
    let ns = format!("{n}");
    pair("classify", &ns, rounds,
         || rs.iter().map(|r| hand::classify_verdict(r.status, r.lair, &r.code, r.cf, &r.server, &r.host) as u64
                 + hand::classify_detail(r.status, r.lair, &r.code, r.cf, &r.server, &r.host).len() as u64).sum(),
         || rs.iter().map(|r| sol::classify_verdict(r.status, r.lair, &r.code, r.cf, &r.server, &r.host) as u64
                 + sol::classify_detail(r.status, r.lair, &r.code, r.cf, &r.server, &r.host).bytes().len() as u64).sum());
    let es = errors(n);
    pair("reason", &ns, rounds,
         || es.iter().map(|(c, m)| hand::reason_detail(c, m).len() as u64).sum(),
         || es.iter().map(|(c, m)| sol::reason_detail(c, m).bytes().len() as u64).sum());
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&a[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() { out.push_str(&case(line)); out.push('\n'); }
            print!("{out}");
        }
        "perf" => perf(a[2].parse().unwrap(), a[3].parse().unwrap()),
        x => panic!("bad mode {x}"),
    }
}
