#![allow(dead_code, unused_imports)]
// LMAP-DZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n_fold> <n_iso>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex (README.md "Entries").
//   D has text now                  -> arm_delay
//   S start has_edge op...          -> the host loop below (one per lane) over fold_stamps; op = k,now,closed,nk,text
// The host keeps the timer (pending instant, last instant), answers arm requests with closed / next, logs edge calls in
// judge.mjs's format and refolds the op prefix after each op (fold_stamps is online: the prefix output is a prefix of
// the whole output). fold_stamps returns Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both read via as_slice().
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
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Op { k: u8, now: i64, closed: i64, nk: i64, text: String }

fn parse_op(w: &str) -> Op {
    let f: Vec<&str> = w.split(',').collect();
    Op { k: f[0].as_bytes()[0], now: f[1].parse().unwrap(), closed: f[2].parse().unwrap(), nk: f[3].parse().unwrap(),
         text: unhex(f[4]) }
}

macro_rules! host {
    ($m:ident, $start:expr, $has_edge:expr, $xs:expr) => {{
        let (start, has_edge, xs): (i64, bool, &[Op]) = ($start, $has_edge, $xs);
        let mut log: Vec<String> = Vec::new();
        let (mut ops, mut args): (Vec<i64>, Vec<i64>) = (Vec::new(), Vec::new());
        let (mut pending, mut last): (Option<i64>, Option<i64>) = (None, None);
        let mut disposed = false;
        let mut seen = 0;
        for x in xs {
            let mut a = [0i64; 3];
            let code = match x.k {
                b'm' => 1, b'e' => 2, b'r' => 3, b'f' => 4,
                b'x' => match pending.take() { Some(at) => { a = [at, x.now, x.closed]; 5 } None => continue },
                b'l' => match last { Some(at) if disposed => { a = [at, x.now, x.closed]; 5 } _ => continue },
                b'd' => { pending = None; disposed = true; 6 }
                _ => panic!("op"),
            };
            ops.push(code);
            args.extend_from_slice(&a);
            let out = $m::fold_stamps(start, &ops, &args);
            let o = out.as_slice();
            let fire = code == 5;
            let mut j = seen;
            while j < o.len() {
                let c = o[j];
                if fire && j == seen && c != 4 {
                    log.push("C".into());
                }
                if c == 1 {
                    pending = None;
                    if has_edge {
                        log.push("C".into());
                        if x.closed == 0 {
                            log.push("N".into());
                            let (has, text) = if x.nk == 1 { (1, x.text.as_str()) } else { (0, "") };
                            let at = $m::next_at_ms(has, text);
                            let d = $m::arm_delay(has, text, x.now);
                            assert_eq!(d == -1, at == i64::MIN);
                            if d >= 0 {
                                log.push(format!("T{d}"));
                                pending = Some(at);
                                last = Some(at);
                            }
                        }
                    }
                } else if c == 2 {
                    log.push(format!("F{},{},{},{}", o[j + 1], o[j + 2], o[j + 3], o[j + 4]));
                    j += 4;
                } else if c == 3 {
                    log.push("Y".into());
                }
                j += 1;
            }
            seen = o.len();
        }
        if log.is_empty() { "_".to_string() } else { log.join(" ") }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "D" => {
            let (has, t, now): (i64, String, i64) = (w[1].parse().unwrap(), unhex(w[2]), w[3].parse().unwrap());
            format!("{}\t{}", hand::arm_delay(has, &t, now), sol::arm_delay(has, &t, now))
        }
        "S" => {
            let (start, edge): (i64, bool) = (w[1].parse().unwrap(), w[2] == "1");
            let xs: Vec<Op> = w[3..].iter().map(|s| parse_op(s)).collect();
            format!("{}\t{}", host!(hand, start, edge, &xs), host!(sol, start, edge, &xs))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n ops: mostly fields reads (every snapshot) and memory / rules changes, ~1/20 fires (half due), rare closed / dispose
fn stream(n: usize) -> (Vec<i64>, Vec<i64>) {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let t0: i64 = 1_780_000_000_000;
    let (mut ops, mut args) = (Vec::with_capacity(n), Vec::with_capacity(3 * n));
    for i in 0..n {
        let r = xs(&mut s) % 100;
        let op = if r < 50 { 4 } else if r < 70 { 1 } else if r < 75 { 2 } else if r < 94 { 3 } else if r < 99 { 5 }
                 else if i + 1 == n { 6 } else { 4 };
        ops.push(op);
        let now = t0 + i as i64 * 10;
        let at = if xs(&mut s) % 2 == 0 { now - 5 } else { now + 5 };
        args.extend_from_slice(&[at, now, (xs(&mut s) % 200 == 0) as i64]);
    }
    (ops, args)
}

fn isos(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        let ms = 1_700_000_000_000i64 + (r % 100_000_000_000) as i64;
        let day = ms.div_euclid(86_400_000);
        let rem = ms.rem_euclid(86_400_000);
        // civil_from_days (Hinnant)
        let z = day + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + (m <= 2) as i64;
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3_600_000, rem / 60_000 % 60, rem / 1000 % 60, rem % 1000)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().fold(0u64, |a, &x| a.wrapping_mul(31).wrapping_add(x as u64)) }

fn perf(rounds: usize, n_fold: usize, n_iso: usize) {
    let (ops, args) = stream(n_fold);
    let texts = isos(n_iso);
    let (o, a, t) = (&ops, &args, &texts);
    let now: i64 = 1_750_000_000_000;
    let lanes: Vec<(&str, usize, Box<dyn Fn() -> u64>)> = vec![
        ("fold_hand", n_fold, Box::new(move || sum(hand::fold_stamps(1, black_box(o), black_box(a)).as_slice()))),
        ("fold_pruv", n_fold, Box::new(move || sum(sol::fold_stamps(1, black_box(o), black_box(a)).as_slice()))),
        ("arm_hand", n_iso, Box::new(move || black_box(t).iter().map(|x| hand::arm_delay(1, x, now) as u64).sum())),
        ("arm_pruv", n_iso, Box::new(move || black_box(t).iter().map(|x| sol::arm_delay(1, x, now) as u64).sum())),
    ];
    // rounds interleave the lanes (one timed call of each per round): a lane run after another lane's large free
    // measured up to 3x slower than the same lane run first (NOTES.md "Perf"), so no lane gets a fixed position
    for (_, _, f) in lanes.iter() {
        black_box(f());
    }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut allocs = vec![0u64; lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for k in 0..lanes.len() {
            let x = (k + r) % lanes.len();
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            checks[x] = black_box((lanes[x].2)());
            times[x].push(t.elapsed().as_nanos());
            allocs[x] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for (x, (name, n, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
            m as f64 / *n as f64, allocs[x] / rounds as u64, checks[x]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n_fold> <n_iso>"),
    }
}
