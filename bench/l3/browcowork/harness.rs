#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-FB harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// run.py fills in the paths of the compiled Pruv module and the hand Rust. Pruv takes `&Vec<i64>` / `&Vec<bool>` on
// rs/rust and `&PruvOwned<i64>` / `&PruvOwned<bool>` on rs/llvm (`SolInts` / `SolBools`, filled in by run.py); results are read through
// the `Codes` / `Text` traits. Case lines are the judge's host prep (judge.mjs); strings are `x<UTF-8 hex>`.
// The same driver (a macro) runs over both modules.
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

fn unhex(h: &str) -> String {
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hx(b: &[u8]) -> String { let mut o = String::new(); for c in b { o.push_str(&format!("{c:02x}")); } o }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hand_ints(v: &[i64]) -> Vec<i64> { v.to_vec() }
fn hand_bools(v: &[bool]) -> Vec<bool> { v.to_vec() }
fn join(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

struct Toks<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Toks<'a> {
    fn w(&mut self) -> &'a str { self.0.next().unwrap() }
    fn s(&mut self) -> String { let w = self.w(); assert!(w.starts_with('x'), "{w}"); unhex(&w[1..]) }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() == 1 }
    fn ints(&mut self) -> Vec<i64> { let n = self.i(); (0..n).map(|_| self.i()).collect() }
    fn modes(&mut self) -> Vec<i64> { (0..8).map(|_| self.i()).collect() }
}

macro_rules! driver {
    ($m:ident, $name:ident, $ints:ident, $bools:ident) => {
        mod $name {
            use super::*;
            // part kinds_ok n kinds.. count_kind count section index_kind index -> '-' or the codes
            fn fill(t: &mut Toks) -> String {
                let (part, ok, kinds) = (t.i(), t.b(), t.ints());
                let (ck, cv, sec, ik, iv) = (t.i(), t.i(), t.i(), t.i(), t.i());
                let r = $m::fill_codes(part, ok, &$ints(&kinds), ck, cv, sec, ik, iv);
                if r.codes().is_empty() { "-".to_string() } else { join(r.codes()) }
            }
            pub fn case(line: &str) -> String {
                let mut t = Toks(line.split(' ').collect::<Vec<_>>().into_iter());
                match t.w() {
                    "S" => {
                        let (dropped, has) = (t.i(), t.b());
                        let n = t.i();
                        let images: Vec<bool> = (0..n).map(|_| t.b()).collect();
                        join($m::step_push(dropped, &$bools(&images), has).codes())
                    }
                    "A" => {
                        let (ok, project, remember, cwd) = (t.b(), t.b(), t.b(), t.b());
                        let (risks, modes) = (t.ints(), t.modes());
                        let (r, md) = ($ints(&risks), $ints(&modes));
                        let site = if ok { join($m::site_risks(&r, &md).codes()) } else { String::new() };
                        let rem = $m::remember_flag(ok, &r, &md);
                        let scope = $m::action_scope(project, remember, cwd, ok, &r, &md);
                        format!("{site};{};{scope}", rem as i64)
                    }
                    "F" => fill(&mut t),
                    "G" => {
                        let (aop, token, rop) = (t.i(), t.s(), t.i());
                        let (risks, modes) = (t.ints(), t.modes());
                        let origin = t.s();
                        let has_target = t.b();
                        let (role, name, dest, text, dialog) = (t.s(), t.s(), t.s(), t.s(), t.s());
                        let fill = fill(&mut t);
                        let has_rect = t.b();
                        let (fx, fy, fw, fh) = (t.b(), t.b(), t.b(), t.b());
                        let has_files = t.b();
                        let n = t.i();
                        let mut names = Vec::new();
                        let mut sizes = Vec::new();
                        for _ in 0..n { names.push(t.s()); sizes.push((t.i(), t.i())); }
                        if !$m::can_grant(aop, &token) { return "R".to_string(); }
                        let cleaned = $m::risks_clean(&$ints(&risks));
                        let target = if $m::target_kept(has_target, rop) {
                            format!("{},{}", hx($m::clip_field(1, &role).bytes()), hx($m::clip_field(2, &name).bytes()))
                        } else { "-".to_string() };
                        let rect = has_rect && $m::rect_kept(fx, fy, fw, fh);
                        let mut files = "-".to_string();
                        if $m::files_for(rop) && has_files {
                            let keep = $m::files_keep(&names);
                            if !keep.codes().is_empty() {
                                files = keep.codes().iter().map(|&i| {
                                    let (k, v) = sizes[i as usize];
                                    format!("{}:{}", hx($m::file_name(&names[i as usize]).bytes()), $m::file_bytes(k, v))
                                }).collect::<Vec<_>>().join(",");
                            }
                        }
                        let remember = $m::remember_flag(true, &$ints(cleaned.codes()), &$ints(&modes));
                        [join(cleaned.codes()), hx($m::clip_field(0, &origin).bytes()), target, fill,
                         hx($m::clip_field(3, &dest).bytes()), hx($m::clip_field(4, &text).bytes()), hx($m::clip_field(5, &dialog).bytes()),
                         (rect as i64).to_string(), files, (remember as i64).to_string()].join(";")
                    }
                    "Z" => { let (k, v) = (t.i(), t.i()); $m::image_size(k, v).to_string() }
                    "L" => { let s = t.s(); hx($m::reason_label(&s).bytes()) }
                    k => panic!("case kind {k}"),
                }
            }
        }
    };
}
driver!(hand, dh, hand_ints, hand_bools);
driver!(sol, ds, sol_ints, sol_bools);

// Deterministic perf input. step: a record of 199 steps that all hold an image (the largest record that still takes a
// step, so the image count walks all 199), the pushed step with an image. clip: texts around the 500-unit cap (ASCII,
// Hangul, emoji). fill: kinds lists of 0..20 codes (some out of the table, some repeated) with mixed count / section /
// index values.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let images = vec![true; 199];
    let (himg, simg) = (hand_bools(&images), sol_bools(&images));
    let texts: Vec<String> = (0..64).map(|k| match k % 4 {
        0 => "a".repeat(400 + pick(&mut s, 200)),
        1 => "가".repeat(400 + pick(&mut s, 200)),
        2 => format!("{}{}", "b".repeat(498), "😀".repeat(1 + pick(&mut s, 3))),
        _ => format!("Save card ending {}", "12 ab 가 ".repeat(pick(&mut s, 90))),
    }).collect();
    let fills: Vec<(i64, Vec<i64>, i64, i64, i64)> = (0..64).map(|_| {
        let kinds: Vec<i64> = (0..pick(&mut s, 21)).map(|_| pick(&mut s, 15) as i64 - 1).collect();
        (pick(&mut s, 3) as i64, kinds, pick(&mut s, 40) as i64 - 5, pick(&mut s, 5) as i64 - 1, pick(&mut s, 24) as i64 - 1)
    }).collect();
    let hk: Vec<Vec<i64>> = fills.iter().map(|f| hand_ints(&f.1)).collect();
    let sk: Vec<SolInts> = fills.iter().map(|f| sol_ints(&f.1)).collect();
    let (ts, fs, hk, sk, himg, simg) = (&texts, &fills, &hk, &sk, &himg, &simg);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("step_hand", &|| (0..n).map(|k| hand::step_push(black_box(k as i64 & 7), black_box(himg), true).codes()[0] as u64).sum()),
        ("step_pruv", &|| (0..n).map(|k| sol::step_push(black_box(k as i64 & 7), black_box(simg), true).codes()[0] as u64).sum()),
        ("clip_hand", &|| (0..n).map(|k| hand::clip_text(black_box(&ts[k % 64]), 500).bytes().len() as u64).sum()),
        ("clip_pruv", &|| (0..n).map(|k| sol::clip_text(black_box(&ts[k % 64]), 500).bytes().len() as u64).sum()),
        ("fill_hand", &|| (0..n).map(|k| { let f = &fs[k % 64]; hand::fill_codes(f.0, true, black_box(&hk[k % 64]), 1, f.2, f.3, 1, f.4).codes().len() as u64 }).sum()),
        ("fill_pruv", &|| (0..n).map(|k| { let f = &fs[k % 64]; sol::fill_codes(f.0, true, black_box(&sk[k % 64]), 1, f.2, f.3, 1, f.4).codes().len() as u64 }).sum()),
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
