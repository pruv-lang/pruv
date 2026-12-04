#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EJ harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. The index lists are Vec<i64> on rs/rust and
// PruvOwned<i64> on rs/llvm; both are read through `as_slice()`. Case lines are the judge's host prep (judge.mjs); strings
// are `x<UTF-8 hex>`, numbers are `<value> <ok>`. The same driver (a macro) runs over both modules.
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hexs(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }

struct Toks<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Toks<'a> {
    fn s(&mut self) -> String { unhex(self.0.next().unwrap()) }
    fn i(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() == 1 }
    fn tag(&mut self, t: &str) { assert_eq!(self.0.next().unwrap(), t); }
}

struct Tm { state: String, reason: String, version: String, chars: i64, chars_ok: bool, has_items: bool,
    ids: Vec<String>, scopes: Vec<String>, revs: Vec<i64>, rev_oks: Vec<i64> }
fn read_tm(t: &mut Toks) -> Tm {
    t.tag("T");
    let (state, reason, version) = (t.s(), t.s(), t.s());
    let (chars, chars_ok, has_items, n) = (t.i(), t.b(), t.b(), t.i());
    let mut r = Tm { state, reason, version, chars, chars_ok, has_items, ids: vec![], scopes: vec![], revs: vec![], rev_oks: vec![] };
    for _ in 0..n { r.ids.push(t.s()); r.scopes.push(t.s()); r.revs.push(t.i()); r.rev_oks.push(t.i()); }
    r
}

struct Mc { is_array: bool, keys: Vec<String>, texts: Vec<String>, scopes: Vec<String>, expiry: Vec<i64>, rules: Vec<i64>,
    projects: Vec<String>, sens: Vec<String> }
fn read_mc(t: &mut Toks) -> Mc {
    t.tag("M");
    let (is_array, n) = (t.b(), t.i());
    let mut r = Mc { is_array, keys: vec![], texts: vec![], scopes: vec![], expiry: vec![], rules: vec![], projects: vec![], sens: vec![] };
    for _ in 0..n {
        r.keys.push(t.s()); r.texts.push(t.s()); r.scopes.push(t.s()); r.expiry.push(t.i()); r.rules.push(t.i());
        r.projects.push(t.s()); r.sens.push(t.s());
    }
    r
}

macro_rules! driver {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::*;
            pub fn tm(r: &Tm) -> String {
                let code = $m::turn_memory_code(&r.state, &r.reason, &r.version, r.chars, r.chars_ok);
                if code == 0 { return "0".into(); }
                if !r.has_items { return format!("{code};-"); }
                let idx = $m::pick_items(&r.ids, &r.scopes, &r.revs, &r.rev_oks).as_slice().to_vec();
                format!("{code};{}", idx.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))
            }
            pub fn mc_kept(r: &Mc) -> Vec<i64> {
                if !r.is_array { return vec![]; }
                $m::pick_candidates(&r.keys, &r.texts, &r.scopes, &r.expiry, &r.rules).as_slice().to_vec()
            }
            pub fn mc(r: &Mc) -> String {
                let kept = mc_kept(r);
                if kept.is_empty() { return "-".into(); }
                kept.iter().map(|&i| {
                    let i = i as usize;
                    let text = $m::normalize_memory_text(&r.texts[i]).unwrap();
                    format!("{}:{}:{}:{}:{}:{}", i, $m::candidate_code(&r.scopes[i], r.rules[i] == 1, r.expiry[i]),
                        $m::id_text_ok(&r.projects[i]) as i64, $m::sensitive_ok(&r.sens[i]) as i64,
                        (r.expiry[i] == 1) as i64, hexs(&text))
                }).collect::<Vec<_>>().join(",")
            }
            pub fn case(line: &str) -> String {
                let mut t = Toks(line.split(' ').collect::<Vec<_>>().into_iter());
                match line.as_bytes()[0] {
                    b'T' => tm(&read_tm(&mut t)),
                    b'M' => mc(&read_mc(&mut t)),
                    b'F' => {
                        t.tag("F");
                        let (mp, ap, at, cp) = (t.b(), t.b(), t.b(), t.b());
                        let r = read_tm(&mut t);
                        let c = read_mc(&mut t);
                        let mk = $m::turn_memory_code(&r.state, &r.reason, &r.version, r.chars, r.chars_ok) != 0;
                        let ck = !mc_kept(&c).is_empty();
                        $m::memory_fields_code(mp, mk, ap, at, cp, ck).to_string()
                    }
                    b'O' => { t.tag("O"); let (c, u, k) = (t.i(), t.i(), t.b()); $m::over_limit_code(c, u, k).to_string() }
                    b'D' => { t.tag("D"); let (s, h) = (t.s(), t.s()); $m::decision_code(&s, &h).to_string() }
                    b'U' => {
                        t.tag("U");
                        let v: Vec<bool> = (0..6).map(|_| t.b()).collect();
                        $m::undo_code(v[0], v[1], v[2], v[3], v[4], v[5]).to_string()
                    }
                    b'E' => {
                        t.tag("E");
                        let key = t.s();
                        let n = t.i();
                        let ends: Vec<String> = (0..n).map(|_| t.s()).collect();
                        $m::expiry_slot(&ends, &key).to_string()
                    }
                    _ => panic!("case kind"),
                }
            }
        }
    };
}
driver!(hand, dh);
driver!(sol, ds);

// Deterministic perf input: 6 candidates (kept, a repeated key, a long text, a bad scope, an unreadable expiry, a rule),
// items and version texts of the shapes a stored turn has.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let keys: Vec<String> = ["m1", "m2", "m1", "m3", "m4", "m5"].iter().map(|x| x.to_string()).collect();
    let texts: Vec<String> = ["  답은 한국어 반말로 한다\n", "빌드가 실패하면 두 번째 단계부터 다시 한다", "다른 글",
        "범위가 틀린 후보", "끝나는 시각을 읽을 수 없는 후보", "규칙: 커밋 메시지는 영어로"].iter().map(|x| x.to_string()).collect();
    let scopes: Vec<String> = ["global", "project", "global", "team", "session", "global"].iter().map(|x| x.to_string()).collect();
    let expiry: Vec<i64> = vec![0, 1, 0, 0, 2, 0];
    let rules: Vec<i64> = vec![0, 0, 0, 0, 0, 1];
    let ids: Vec<String> = (0..64).map(|k| format!("mem-{:08x}", (k as u64).wrapping_mul(0x9E3779B97F4A7C15) >> 32)).collect();
    let item_scopes: Vec<String> = (0..64).map(|k| ["global", "project", "session", "nope"][k % 4].to_string()).collect();
    let versions: Vec<String> = (0..64).map(|k| if k % 5 == 4 { "0123456789aG".to_string() }
        else { format!("{:012x}", (k as u64).wrapping_mul(0x2545F4914F6CDD1D) & 0xffff_ffff_ffff) }).collect();
    let revs: Vec<i64> = (0..64).map(|_| pick(&mut s, 5) as i64).collect();
    let (ks, ts, ss, es, rs) = (&keys, &texts, &scopes, &expiry, &rules);
    let (is, iss, vs, rv) = (&ids, &item_scopes, &versions, &revs);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("cands_hand", &|| (0..n).map(|_| hand::pick_candidates(black_box(ks), black_box(ts), black_box(ss), black_box(es), black_box(rs)).as_slice().len() as u64).sum()),
        ("cands_pruv", &|| (0..n).map(|_| sol::pick_candidates(black_box(ks), black_box(ts), black_box(ss), black_box(es), black_box(rs)).as_slice().len() as u64).sum()),
        ("item_hand", &|| (0..n).map(|k| hand::memory_item_ok(black_box(&is[k % 64]), rv[k % 64], true, black_box(&iss[k % 64])) as u64).sum()),
        ("item_pruv", &|| (0..n).map(|k| sol::memory_item_ok(black_box(&is[k % 64]), rv[k % 64], true, black_box(&iss[k % 64])) as u64).sum()),
        ("version_hand", &|| (0..n).map(|k| hand::version_ok(black_box(&vs[k % 64])) as u64).sum()),
        ("version_pruv", &|| (0..n).map(|k| sol::version_ok(black_box(&vs[k % 64])) as u64).sum()),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}|{}", dh::case(line), ds::case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
