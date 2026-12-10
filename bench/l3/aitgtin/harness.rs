#![allow(dead_code, unused_imports)]
// LMAP-DP / LMAP-AAP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both
// lanes, hand and Pruv alternating round by round; `mem <n> <lane>` runs one call and prints allocations and peak heap.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods; conversions between the line encoding and
// their types happen only here.
// Line formats (texts hex UTF-8, `-` the empty text; <flags> the 10 enabled flags in ENGINE_IDS order; an engine is its
// ENGINE_IDS position):
//   T <flags>
//   W <flags> <model> <model rows> <account model rows>          rows: `-` or `<engine>:<id>` joined by `/`
//   D <flags> <account engines>                                  `-` or engines joined by `,`
//   A <flags> <engines>   engines: 10 `<kind>:<limits>:<removed>:<state>:<avail>:<ready>:<extras>` joined by `/`,
//                         extras `-` or `<provider>.<providerInvalid>.<auth kind>` joined by `,`;
//                         kind: 0 other string, 1 'api-key', 2 'bedrock', 3 absent
// The host composes the A output from the verdicts (state / available / ready / readyReason override, extra kind from
// the provider flag it passed): record assembly stays on the host.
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! lane_mod {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            use super::unhex;
            use std::hint::black_box;

            fn engine(k: usize) -> m::Engine {
                [m::Engine::Codex, m::Engine::Claude, m::Engine::Agy, m::Engine::Grok, m::Engine::Opencode,
                 m::Engine::Kiro, m::Engine::Qwen, m::Engine::Gemini, m::Engine::Copilot, m::Engine::Cursor]
                    .into_iter().nth(k).unwrap()
            }
            fn pos(e: &m::Engine) -> usize {
                match e {
                    m::Engine::Codex => 0, m::Engine::Claude => 1, m::Engine::Agy => 2, m::Engine::Grok => 3,
                    m::Engine::Opencode => 4, m::Engine::Kiro => 5, m::Engine::Qwen => 6, m::Engine::Gemini => 7,
                    m::Engine::Copilot => 8, m::Engine::Cursor => 9,
                }
            }
            fn enabled(t: &str) -> m::EngineEnabled {
                let f: Vec<bool> = t.bytes().map(|b| b == b'1').collect();
                m::EngineEnabled { codex: f[0], claude: f[1], agy: f[2], grok: f[3], opencode: f[4], kiro: f[5],
                                   qwen: f[6], gemini: f[7], copilot: f[8], cursor: f[9] }
            }
            fn kind(t: &str) -> Option<m::AuthKind> {
                match t {
                    "0" => Some(m::AuthKind::Other), "1" => Some(m::AuthKind::ApiKey), "2" => Some(m::AuthKind::Bedrock),
                    "3" => None, _ => panic!("bad kind {t}"),
                }
            }
            fn rows(t: &str) -> Vec<m::ModelRow> {
                if t == "-" { return Vec::new(); }
                t.split('/').map(|item| {
                    let (e, x) = item.split_once(':').unwrap();
                    m::ModelRow { id: unhex(x), engine: engine(e.parse().unwrap()) }
                }).collect()
            }
            fn joined(r: &[m::Engine]) -> String { r.iter().map(|e| pos(e).to_string()).collect::<Vec<_>>().join(",") }

            // One case on this lane. Output forms as judge.mjs.
            pub fn case(line: &str) -> String {
                let t: Vec<&str> = line.split(' ').collect();
                let en = enabled(t[1]);
                match t[0] {
                    "T" => joined(&m::target_engine_ids(en)),
                    "W" => {
                        let model = unhex(t[2]);
                        let (r, a) = (rows(t[3]), rows(t[4]));
                        joined(&m::engines_with_model(en, &model, &r, &a))
                    }
                    "D" => {
                        let acc: Vec<m::AccountOwner> = if t[2] == "-" { Vec::new() } else {
                            t[2].split(',').map(|e| m::AccountOwner { engine: engine(e.parse().unwrap()) }).collect()
                        };
                        (m::has_delegable_extra_account(en, &acc) as u8).to_string()
                    }
                    "A" => {
                        let engines: Vec<Vec<&str>> = t[2].split('/').map(|e| e.split(':').collect()).collect();
                        let mut out: Vec<String> = Vec::new();
                        for id in m::target_engine_ids(en).iter().map(pos) {
                            let f: &Vec<&str> = &engines[id];
                            let limits = f[1] == "1";
                            let v = m::default_account(kind(f[0]), limits, f[2] == "1");
                            let state = if v.removed { "removed" } else { f[3] };
                            let avail = if v.removed { 0 } else { f[4].parse::<i64>().unwrap() };
                            let (ready, reason) = if v.ready_off { (0, "engine-login-removed") }
                                else if f[5] == "1" { (1, "-") } else { (0, "not-ready") };
                            let acc: Vec<m::ExtraAccount> = if f[6] == "-" { Vec::new() } else {
                                f[6].split(',').map(|x| {
                                    let p: Vec<&str> = x.split('.').collect();
                                    m::ExtraAccount { provider: p[0] == "1", provider_invalid: p[1] == "1", auth: kind(p[2]) }
                                }).collect()
                            };
                            let la = m::extra_limits_applicable(limits, &acc);
                            assert_eq!(la.len(), acc.len());
                            let ex: Vec<String> = acc.iter().zip(la.iter())
                                .map(|(a, l)| format!("{}.{}", if a.provider { "provider" } else { "extra" }, *l as u8)).collect();
                            out.push(format!("{}:default:{}:{}:{}:{}:{}:{}", id, state, avail, v.limits_applicable as u8,
                                             ready, reason, if ex.is_empty() { "-".to_string() } else { ex.join(",") }));
                        }
                        out.join("/")
                    }
                    p => panic!("bad case {p}"),
                }
            }

            // ------------------------------------------------ perf inputs
            fn all_on() -> m::EngineEnabled { enabled("1111111111") }

            // one perf call set: `kind` over an input of n elements, repeated `reps` times
            pub fn perf(kind_: &str, n: usize, reps: usize) -> Box<dyn Fn() -> u64> {
                match kind_ {
                    // engines_with_model: n model ids over the 10 engines (half engine models, half account models), all
                    // engines enabled; the model sits at the end of engine 3's engine-model rows and engine 8's
                    // account-model rows, so most rows are compared and two engines are found late.
                    "with_model" => {
                        let model = "gpt-5-target".to_string();
                        let half = n / 2;
                        let (mut r, mut a) = (Vec::new(), Vec::new());
                        for k in 0..half {
                            let e = k % 10;
                            r.push(m::ModelRow { id: if e == 3 && k + 10 >= half { model.clone() } else { format!("gpt-5-{:06}", k) }, engine: engine(e) });
                            a.push(m::ModelRow { id: if e == 8 && k + 10 >= half { model.clone() } else { format!("gpt-5-{:06}", k) }, engine: engine(e) });
                        }
                        Box::new(move || {
                            let mut sum = 0u64;
                            for _ in 0..reps {
                                let out = m::engines_with_model(all_on(), black_box(model.as_str()), &r, &a);
                                sum += out.len() as u64 * 100 + out.iter().map(|e| pos(e) as u64).sum::<u64>();
                            }
                            sum
                        })
                    }
                    // extra_limits_applicable: n accounts, mixed provider / providerInvalid / auth kinds
                    "extra" => {
                        let acc: Vec<m::ExtraAccount> = (0..n).map(|k| m::ExtraAccount {
                            provider: k % 5 == 4, provider_invalid: k % 7 == 6,
                            auth: kind(["0", "1", "2"][k % 3]) }).collect();
                        Box::new(move || {
                            let mut sum = 0u64;
                            for _ in 0..reps {
                                let out = m::extra_limits_applicable(black_box(true), &acc);
                                sum += out.iter().filter(|x| **x).count() as u64;
                            }
                            sum
                        })
                    }
                    // has_delegable_extra_account: n accounts all on the one disabled engine (the whole list is walked)
                    "delegable" => {
                        let acc: Vec<m::AccountOwner> = (0..n).map(|_| m::AccountOwner { engine: engine(9) }).collect();
                        Box::new(move || {
                            let mut sum = 0u64;
                            for _ in 0..reps {
                                sum += m::has_delegable_extra_account(black_box(enabled("1111111110")), &acc) as u64 + 1;
                            }
                            sum
                        })
                    }
                    k => panic!("bad perf kind {k}"),
                }
            }
        }
    };
}
lane_mod!(hand_lane, hand);
lane_mod!(sol_lane, sol);

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let reps = (100_000 / n).max(1);
    let mut kinds = vec!["with_model", "extra"];
    if n >= 100_000 { kinds.push("delegable"); }
    for kind in kinds {
        let lanes = [hand_lane::perf(kind, n, reps), sol_lane::perf(kind, n, reps)];
        let (mut times, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2]);
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for r in 0..rounds {
            for j in 0..2 {
                let k = if r % 2 == 0 { j } else { 1 - j };
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{reps},\"check\":{}}}",
                m as f64 / reps as f64, sums[k]);
        }
    }
}

// one call of one lane (`<kind>_hand` / `<kind>_pruv`): its allocations and peak heap above the input
fn mem(n: usize, lane: &str) {
    let (kind, tag) = lane.rsplit_once('_').unwrap();
    let f = if tag == "hand" { hand_lane::perf(kind, n, 1) } else { sol_lane::perf(kind, n, 1) };
    let (a0, base) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
    PEAK.store(base, Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", hand_lane::case(line), sol_lane::case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
