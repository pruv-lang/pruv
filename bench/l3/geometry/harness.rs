#![allow(dead_code, unused_imports)]
// LMAP-F harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Every f64 travels as its 16 hex digit bit pattern.
// @ZOOM_SOL@ / @STEP_SOL@ / @SELECT_SOL@ are the Pruv zoom_layout / step_zoom / selection_crop calls on rs/rust and "skip" on rs/llvm (LG-26: those
// cells are left there; perf then runs the step and select lanes on hand only).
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

fn b(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn f(s: &str) -> f64 { f64::from_bits(u64::from_str_radix(s, 16).unwrap()) }
fn i(s: &str) -> i64 { s.parse().unwrap() }

fn zoom_sol(w: f64, h: f64, t: Option<f64>, u: f64) -> String {
    @ZOOM_SOL@
}

fn step_sol(cur: f64, step: &str) -> String {
    @STEP_SOL@
}

fn select_sol(fw: i64, fh: i64, vw: i64, vh: i64, ax: f64, ay: f64, cx: f64, cy: f64) -> String {
    @SELECT_SOL@
}

fn select_line(size: (i64, i64), crop: Option<(i64, i64, i64, i64)>, region: Option<[f64; 4]>) -> String {
    match (crop, region) {
        (Some((x, y, w, h)), Some(r)) => format!("{} {} {} {} {} {} {} {} {} {}", size.0, size.1, x, y, w, h, b(r[0]), b(r[1]), b(r[2]), b(r[3])),
        _ => format!("{} {} none", size.0, size.1),
    }
}

fn cpu_split(n: usize, v: &[f64]) -> [Vec<f64>; 5] {
    // per core: user nice sys idle irq
    let mut out: [Vec<f64>; 5] = Default::default();
    for c in 0..n { for k in 0..5 { out[k].push(v[5 * c + k]); } }
    out
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "Z" => {
            let (wd, ht, u) = (f(w[1]), f(w[2]), f(w[5]));
            let t = if w[3] == "1" { Some(f(w[4])) } else { None };
            let z = hand::zoom_layout(wd, ht, t, u);
            format!("{} {} {} {} {}|{}", b(z.view_width), z.offset, b(z.factor), z.css_width, z.css_height, zoom_sol(wd, ht, t, u))
        }
        "S" => {
            let cur = f(w[1]);
            let sh = match w[2] { "in" => hand::ZoomStep::In, "out" => hand::ZoomStep::Out, _ => hand::ZoomStep::Reset };
            format!("{}|{}", b(hand::step_zoom(cur, sh)), step_sol(cur, w[2]))
        }
        "E" => {
            let (a, c) = (f(w[1]), f(w[2]));
            format!("{}|{}", hand::same_zoom(a, c), sol::same_zoom(a, c))
        }
        "P" => {
            let (fw, fh, vw, vh) = (i(w[1]), i(w[2]), i(w[3]), i(w[4]));
            let (ax, ay, cx, cy) = (f(w[5]), f(w[6]), f(w[7]), f(w[8]));
            let hs = hand::selection_size(fw, fh, vw, vh, ax, ay, cx, cy);
            let hc = hand::selection_crop(fw, fh, vw, vh, ax, ay, cx, cy);
            let hr = hc.map(|c| hand::record_region(fw, fh, c));
            format!("{}|{}",
                select_line((hs.w, hs.h), hc.map(|c| (c.x, c.y, c.w, c.h)), hr.map(|r| [r.x, r.y, r.w, r.h])),
                select_sol(fw, fh, vw, vh, ax, ay, cx, cy))
        }
        "G" => {
            let (fw, fh) = (i(w[1]), i(w[2]));
            let (x, y, ww, hh) = (f(w[3]), f(w[4]), f(w[5]), f(w[6]));
            let h = hand::grab_crop(fw, fh, hand::Region { x, y, w: ww, h: hh });
            let p = sol::grab_crop(fw, fh, sol::Region { x, y, w: ww, h: hh });
            format!("{} {} {} {}|{} {} {} {}", h.x, h.y, h.w, h.h, p.x, p.y, p.w, p.h)
        }
        "C" => {
            let seen = w[1] == "1";
            let n: usize = w[2].parse().unwrap();
            let vals: Vec<f64> = w[3..].iter().map(|s| f(s)).collect();
            let [bu, bn, bs, bi, bq] = cpu_split(n, &vals[..5 * n]);
            let [nu, nn, ns, ni, nq] = cpu_split(n, &vals[5 * n..]);
            let hb = hand::cpu_totals(&bu, &bn, &bs, &bi, &bq);
            let hn = hand::cpu_totals(&nu, &nn, &ns, &ni, &nq);
            let hand_out = if hand::cpu_known(seen, hb, hn) { b(hand::cpu_percent(hb, hn)) } else { "null".into() };
            let sb = sol::cpu_totals(&bu, &bn, &bs, &bi, &bq);
            let sn = sol::cpu_totals(&nu, &nn, &ns, &ni, &nq);
            let sol_out = if sol::cpu_known(seen, sb, sn) { b(sol::cpu_percent(sb, sn)) } else { "null".into() };
            format!("{}|{}", hand_out, sol_out)
        }
        _ => panic!("bad case {line}"),
    }
}

// Pruv step_zoom In + Out for perf; u64::MAX on rs/llvm where the cell is left (LG-26).
fn step_perf(z: f64) -> u64 {
    @STEP_PERF@
}

// Pruv selection_crop for perf; u64::MAX on rs/llvm where the cell is left (LG-26).
fn select_perf(d: &[f64; 4]) -> u64 {
    @SELECT_PERF@
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// Deterministic drags, preset regions and zoom values for perf.
fn perf_inputs(n: usize) -> (Vec<[f64; 4]>, Vec<f64>) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut next = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 11) as f64 / (1u64 << 53) as f64 };
    let drags: Vec<[f64; 4]> = (0..n).map(|_| [next() * 1500.0 - 50.0, next() * 900.0 - 50.0, next() * 1500.0 - 50.0, next() * 900.0 - 50.0]).collect();
    let zooms: Vec<f64> = (0..n).map(|_| next() * 5.5).collect();
    (drags, zooms)
}

fn perf_cores(n: usize) -> [Vec<f64>; 5] {
    let mut out: [Vec<f64>; 5] = Default::default();
    for c in 0..n { for k in 0..5 { out[k].push(((c * 7919 + k * 104729) % 1000003) as f64 * 10.0); } }
    out
}

fn perf(rounds: usize, n: usize) {
    let (drags, zooms) = perf_inputs(n);
    let [u, ni, sy, id, iq] = perf_cores(n);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("select_hand", &|| drags.iter().map(|d| {
            let c = hand::selection_crop(black_box(3840), 2160, 1440, 810, d[0], d[1], d[2], d[3]);
            let g = hand::grab_crop(1920, 1080, hand::Region { x: d[0].abs() / 1600.0, y: d[1].abs() / 1000.0, w: 0.5, h: 0.25 });
            c.map_or(0, |c| (c.x + c.w) as u64) + (g.x + g.h) as u64 }).sum()),
        ("select_pruv", &|| drags.iter().map(|d| {
            let g = sol::grab_crop(1920, 1080, sol::Region { x: d[0].abs() / 1600.0, y: d[1].abs() / 1000.0, w: 0.5, h: 0.25 });
            select_perf(d) + (g.x + g.h) as u64 }).sum()),
        ("step_hand", &|| zooms.iter().map(|&z| {
            (hand::step_zoom(black_box(z), hand::ZoomStep::In) * 100.0) as u64
                + (hand::step_zoom(z, hand::ZoomStep::Out) * 100.0) as u64 + hand::same_zoom(z, 1.0) as u64 }).sum()),
        ("step_pruv", &|| zooms.iter().map(|&z| step_perf(black_box(z)) + sol::same_zoom(z, 1.0) as u64).sum()),
        ("cpu_hand", &|| { let t = hand::cpu_totals(black_box(&u), &ni, &sy, &id, &iq);
            let z = hand::CpuTotals { idle: t.idle * 0.5, total: t.total * 0.5 };
            (hand::cpu_percent(z, t) * 10.0) as u64 }),
        ("cpu_pruv", &|| { let t = sol::cpu_totals(black_box(&u), &ni, &sy, &id, &iq);
            let z = sol::CpuTotals { idle: t.idle * 0.5, total: t.total * 0.5 };
            (sol::cpu_percent(z, t) * 10.0) as u64 }),
    ];
    for (name, fun) in lanes.iter() {
        if *name == "step_pruv" && step_perf(1.0) == u64::MAX { continue; }
        if *name == "select_pruv" && select_perf(&[0.0; 4]) == u64::MAX { continue; }
        black_box(fun());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(fun());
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
