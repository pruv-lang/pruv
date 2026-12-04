#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-ES harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <l_mac> <l_btime> <l_claim>` times
// both lanes. @SOL@ is the compiled root.pruv, @HAND@ the hand Rust. The harness is the host: run.py has already parsed
// the claim JSON and the pid / number values and passes flags, codes and texts (`x` + hex of the UTF-8 bytes); the
// harness calls the entries in the TS order, the same composition for both lanes (macro `lane!`).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::hint::black_box;
use std::time::Instant;

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);
impl<'a> Words<'a> {
    fn w(&mut self) -> &'a str { self.0.next().expect("short line") }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() != 0 }
    fn t(&mut self) -> String {
        let h = &self.w()[1..];
        String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
    }
}

// The Linux start read of one pid: the stat code, the stat start text, and /proc/stat (None: the read throws).
struct Linux { stat: i64, start: String, proc: Option<String> }
fn linux(w: &mut Words) -> Linux {
    let stat = w.i();
    let start = w.t();
    let ok = w.b();
    let proc = w.t();
    Linux { stat, start, proc: if ok { Some(proc) } else { None } }
}
// The claim fields as the host read them from the JSON text.
struct Claim { parsed: bool, has_pid: bool, pid: i64, has_start: bool, start_safe: bool, start: i64 }
fn claim(w: &mut Words) -> Claim {
    Claim { parsed: w.b(), has_pid: w.b(), pid: w.i(), has_start: w.b(), start_safe: w.b(), start: w.i() }
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use super::$m as m;

            pub fn linux_start(l: &Linux) -> i64 {
                // TS reads /proc/stat only when the stat is alive with a digit start.
                let ticks = m::ticks_of(&l.start);
                let btime = match &l.proc { Some(p) => m::btime_of(p), None => -1 };
                m::linux_start_ms(l.stat, ticks, btime)
            }

            pub fn linux_claim(c: &Claim, l: &Linux) -> i64 {
                if !c.parsed { return 3; }
                let live = if c.has_pid && c.pid > 0 && c.has_start { linux_start(l) } else { -2 };
                m::linux_claim_code(c.has_pid, c.pid, c.has_start, c.start_safe, c.start, live)
            }

            // `<kind>:<ms>` (ms only for a start).
            pub fn mac(has_error: bool, exit_code: i64, killed: bool, signaled: bool, s: &str) -> String {
                let k = m::mac_start_code(has_error, exit_code, killed, signaled, s);
                if k == 0 { format!("0:{}", m::mac_start_ms(s)) } else { k.to_string() }
            }

            pub fn win(has_error: bool, s: &str) -> String {
                let k = m::windows_start_code(has_error, s);
                if k == 0 { format!("0:{}", m::windows_start_ms(s)) } else { k.to_string() }
            }
        }
    };
}
lane!(lane_hand, hand);
lane!(lane_sol, sol);

fn case(line: &str) -> String {
    let mut w = Words(line.split_ascii_whitespace());
    match w.w() {
        "L" => { let l = linux(&mut w); format!("{}|{}", lane_hand::linux_start(&l), lane_sol::linux_start(&l)) }
        "C" => {
            let c = claim(&mut w);
            let live = w.i();
            let (h, s) = if !c.parsed { (3, 3) } else {
                (hand::linux_claim_code(c.has_pid, c.pid, c.has_start, c.start_safe, c.start, live),
                 sol::linux_claim_code(c.has_pid, c.pid, c.has_start, c.start_safe, c.start, live))
            };
            format!("{h}|{s}")
        }
        "A" => {
            let (i, p, k) = (w.b(), w.i(), w.i());
            format!("{}|{}", hand::pid_alive_of(i, p, k), sol::pid_alive_of(i, p, k))
        }
        "S" => {
            let (a, b, p) = (w.i(), w.i(), w.i());
            format!("{}|{}", hand::same_start(a, b, p), sol::same_start(a, b, p))
        }
        "M" => {
            let (e, x, k, g, s) = (w.b(), w.i(), w.b(), w.b(), w.t());
            format!("{}|{}", lane_hand::mac(e, x, k, g, &s), lane_sol::mac(e, x, k, g, &s))
        }
        "W" => {
            let (e, s) = (w.b(), w.t());
            format!("{}|{}", lane_hand::win(e, &s), lane_sol::win(e, &s))
        }
        "R" => {
            let (p, i, v) = (w.i(), w.b(), w.i());
            format!("{}|{}", hand::start_route(p, i, v), sol::start_route(p, i, v))
        }
        "K" => {
            let (plat, read_err) = (w.i(), w.i());
            let c = claim(&mut w);
            let l = linux(&mut w);
            let (present, win_err, mac_status) = (w.b(), w.i(), w.i());
            let (lh, ls) = (lane_hand::linux_claim(&c, &l), lane_sol::linux_claim(&c, &l));
            format!("{}|{}", hand::claim_code(plat, read_err, lh, present, win_err, mac_status),
                sol::claim_code(plat, read_err, ls, present, win_err, mac_status))
        }
        "H" => {
            let (cl, st, i, p, k) = (w.i(), w.b(), w.b(), w.i(), w.i());
            format!("{}|{}", hand::helper_state_code(cl, st, hand::pid_alive_of(i, p, k)),
                sol::helper_state_code(cl, st, sol::pid_alive_of(i, p, k)))
        }
        x => panic!("bad case {x}"),
    }
}

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

// Smoke cells (loaded host): mac_start_ms over l_mac ps lines (4 shapes), btime_of over l_btime /proc/stat texts of
// ~3 KB (btime near the end), linux_claim_code over l_claim inputs. Prints `<cell> <ns>` (median of rounds).
fn perf(rounds: usize, l_mac: usize, l_btime: usize, l_claim: usize) {
    let macs = ["Sat Dec  5 07:15:42 2026", "  Mon Jan 12 23:59:59 2026\n", "Thu Feb 29 00:00:00 2024", "Fri Xyz  1 00:00:00 2026"];
    let mut stat = String::from("cpu  10132153 290696 3084719 46828483 16683 0 25195 0 0 0\n");
    for i in 0..24 { stat.push_str(&format!("cpu{i} 1393280 32966 572056 13343292 6130 0 17875 0 0 0\n")); }
    stat.push_str("intr 1462898 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0\nctxt 115315\n");
    while stat.len() < 3000 { stat.push_str("softirq 1462898 0 0 0 0 0 0 0 0 0\n"); }
    stat.push_str("btime 1764900000\nprocesses 2340\nprocs_running 6\nprocs_blocked 0\n");
    let stats = [stat.clone(), stat.replace("btime", "btimx"), stat.replace("btime 1764900000", "btime 1764900000x"), stat];
    let mut cells: Vec<(String, Box<dyn Fn() -> f64>)> = vec![];
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0i64;
            for i in 0..l_mac {
                let s = black_box(macs[i % 4]);
                let v = if hand_lane { hand::mac_start_ms(s) } else { sol::mac_start_ms(s) };
                ok += (v != hand::no_ms()) as i64;
            }
            assert_eq!(ok, (l_mac as i64 / 4) * 3);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("mac_start_ms_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("mac_start_ms_L_pruv".into(), Box::new(move || run(false))));
    }
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0i64;
            for i in 0..l_btime {
                let s = black_box(stats[i % 4].as_str());
                let v = if hand_lane { hand::btime_of(s) } else { sol::btime_of(s) };
                ok += (v >= 0) as i64;
            }
            assert_eq!(ok, (l_btime as i64 / 4) * 2);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("btime_of_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("btime_of_L_pruv".into(), Box::new(move || run(false))));
    }
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0i64;
            for i in 0..l_claim {
                let k = black_box(i as i64 % 4);
                let live = [1764900000000i64, -1, -2, 1764900000010][k as usize];
                let v = if hand_lane { hand::linux_claim_code(true, 4242 + k, true, true, 1764900000000, live) }
                    else { sol::linux_claim_code(true, 4242 + k, true, true, 1764900000000, live) };
                ok += v;
            }
            assert_eq!(ok, (l_claim as i64 / 4) * 5);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("linux_claim_code_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("linux_claim_code_L_pruv".into(), Box::new(move || run(false))));
    }
    let mut times: Vec<Vec<f64>> = vec![vec![]; cells.len()];
    for _ in 0..rounds {
        for (i, (_, f)) in cells.iter().enumerate() { times[i].push(f()); }
    }
    for (i, (name, _)) in cells.iter().enumerate() { println!("{name} {:.0}", median(times[i].clone())); }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let out: Vec<String> = text.lines().map(case).collect();
            println!("{}", out.join("\n"));
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(),
                       args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <l_mac> <l_btime> <l_claim>"),
    }
}
