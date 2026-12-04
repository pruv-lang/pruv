#![allow(dead_code, unused_imports)]
// LMAP-DH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both lanes on
// app_action_effect and always_ask_action, hand and Pruv alternating round by round. The compiled Pruv module and the
// hand Rust are the two `#[path]` mods. Every entry is bool / i64, so no result impls are needed (the OUTIMPL slot
// stays empty). Line formats (texts hex UTF-8, `-` the empty text; key `-` with key_is 0 is None):
//   T <name>
//   A <name> <has_auth> <server_auth> <approval> <has_account> <target> <key_is> <key> <choice_extend> <on_not_false>
//   F <name> <approval> <target> <key_is> <key> <consent> <action> <seen> <refresh_true> <dry_run> <base>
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
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn key(&mut self) -> Option<String> { let is = self.flag(); let k = unhex(self.next()); if is { Some(k) } else { None } }
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        let p = t.next();
        let name = unhex(t.next());
        match p {
            "T" => [$m::is_read_correction(&name), $m::is_low_change(&name), $m::is_permission_widening(&name),
                    $m::is_cardless_action(&name), $m::is_plan_alone_action(&name), $m::is_narrow_only(&name),
                    $m::may_close_by_args(&name)].iter().map(|b| (*b as i64).to_string()).collect::<Vec<_>>().join(","),
            "A" => {
                let (has_auth, server_auth, approval, has_account, target) = (t.flag(), t.flag(), t.int(), t.flag(), t.int());
                let key = t.key();
                let (choice_extend, on_not_false) = (t.flag(), t.flag());
                ($m::always_ask_action(&name, has_auth, server_auth, approval, has_account, target, &key, choice_extend,
                                       on_not_false) as i64).to_string()
            }
            "F" => {
                let (approval, target) = (t.int(), t.int());
                let key = t.key();
                let (consent, action, seen, refresh, dry, base) = (t.flag(), t.int(), t.int(), t.flag(), t.flag(), t.int());
                format!("{},{}", $m::app_action_effect(&name, approval, target, &key, consent, action, seen, refresh, dry, base),
                        $m::app_action_closed_rule(&name, approval, target, &key, consent, action))
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// a deterministic input mix: every table name (closed rows, closed-by-args, read corrections, low changes, always-ask,
// tables) plus request.* / changes.* names outside the tables and near misses, each with a rotating arg mix
struct In { name: String, approval: i64, target: i64, key: Option<String>, consent: bool, action: i64, seen: i64,
            refresh: bool, dry: bool, base: i64, has_auth: bool, server_auth: bool, has_account: bool, choice: bool, on: bool }
fn perf_inputs(names: &[String], n: usize) -> Vec<In> {
    let keys = [None, Some("srv/oauth/client-secret".to_string()), Some("srv/env/TOKEN".to_string()), Some("x/oauth/token".to_string())];
    (0..n).map(|k| {
        let r = k.wrapping_mul(2654435761) >> 7;
        In { name: names[k % names.len()].clone(), approval: (r % 5) as i64, target: ((r >> 3) % 4) as i64,
             key: keys[(r >> 5) % 4].clone(), consent: (r >> 7) % 3 == 0, action: ((r >> 9) % 3) as i64,
             seen: ((r >> 11) % 4) as i64, refresh: (r >> 13) % 2 == 0, dry: (r >> 14) % 2 == 0,
             base: if (r >> 15) % 2 == 0 { 0 } else { 2 }, has_auth: (r >> 16) % 3 == 0, server_auth: (r >> 17) % 4 == 0,
             has_account: (r >> 18) % 2 == 0, choice: (r >> 19) % 2 == 0, on: (r >> 20) % 3 != 0 }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $kind:expr, $ins:expr) => {{
        let ins: &'static Vec<In> = $ins;
        let f: Box<dyn Fn() -> u64> = if $kind == "effect" {
            Box::new(move || {
                let mut sum = 0u64;
                for i in ins.iter() {
                    sum += $m::app_action_effect(black_box(i.name.as_str()), i.approval, i.target, &i.key, i.consent, i.action,
                                                 i.seen, i.refresh, i.dry, i.base) as u64;
                }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for i in ins.iter() {
                    sum += $m::always_ask_action(black_box(i.name.as_str()), i.has_auth, i.server_auth, i.approval,
                                                 i.has_account, i.target, &i.key, i.choice, i.on) as u64;
                }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, calls: usize, names_file: &str) {
    let names: Vec<String> = std::fs::read_to_string(names_file).unwrap().lines().map(unhex).collect();
    let ins: &'static Vec<In> = Box::leak(Box::new(perf_inputs(&names, calls)));
    for kind in ["effect", "always_ask"] {
        let lanes = [lane!(hand, kind, ins), lane!(sol, kind, ins)];
        let (mut times, mut allocs, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2]);
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for r in 0..rounds {
            for j in 0..2 {
                let k = if r % 2 == 0 { j } else { 1 - j };
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{calls},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, sums[k]);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <calls> <names file>"),
    }
}
