#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-FN harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <l_fix> <l_canon> <m_zoned>` times
// both lanes. @SOL@ is the compiled root.pruv, @HAND@ the hand Rust. The harness is the host: texts come as `x` + hex
// of the UTF-8 bytes, and for `F` the host's local ms and same flag (the local Date half, LMAPBB-G2) come with the line.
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

fn opt_s(x: Option<String>) -> String { x.unwrap_or_else(|| "-".into()) }
fn opt_t(x: Option<String>) -> String { x.unwrap_or_else(|| "none".into()) }
fn opt_i(x: Option<i64>) -> String { x.map(|v| v.to_string()).unwrap_or_else(|| "none".into()) }
// local_parts returns Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are read through `as_slice()`.
fn parts(v: &[i64]) -> String {
    if v.is_empty() { "none".into() } else { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }
}

fn case(line: &str) -> String {
    let mut w = Words(line.split_ascii_whitespace());
    match w.w() {
        "F" => {
            let (s, ms, same) = (w.t(), w.i(), w.b());
            format!("{}|{}", opt_s(hand::fix_row(&s, ms, same)), opt_s(sol::fix_row(&s, ms, same)))
        }
        "C" => { let s = w.t(); format!("{}|{}", hand::is_canonical(&s), sol::is_canonical(&s)) }
        "Z" => { let s = w.t(); format!("{}|{}", opt_i(hand::zoned_ms(&s)), opt_i(sol::zoned_ms(&s))) }
        "P" => { let s = w.t(); format!("{}|{}", parts(hand::local_parts(&s).as_slice()), parts(sol::local_parts(&s).as_slice())) }
        "T" => {
            let ms = w.i();
            format!("{}|{}", opt_t(hand::canonical_text(ms)), opt_t(sol::canonical_text(ms)))
        }
        x => panic!("bad case {x}"),
    }
}

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

// Smoke cells (loaded host): fix_row over l_fix mixed rows (canonical / +09:00 / +0900 / Z / local / unreadable),
// is_canonical over l_canon texts, zoned_ms over m_zoned texts. Prints `<cell> <ns>` (median of rounds).
fn perf(rounds: usize, l_fix: usize, l_canon: usize, m_zoned: usize) {
    let rows = ["2026-12-01T14:59:00.000Z", "2026-12-01T23:59:00+09:00", "2026-12-01 23:59+0900", " 2026-12-01t23:59:59.5z ",
                "2026-12-01", "2026-12-01 23:59", "2026-02-30", "soon"];
    let zoned = ["2026-12-01T23:59:00+09:00", "2026-12-01T14:59:00.123456Z", "2026-12-01 23:59-0530", "2026-12-01"];
    let mut cells: Vec<(String, Box<dyn Fn() -> f64>)> = vec![];
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut n = 0usize;
            for i in 0..l_fix {
                let s = black_box(rows[i % 8]);
                let v = if hand_lane { hand::fix_row(s, 1_796_144_340_000, true) } else { sol::fix_row(s, 1_796_144_340_000, true) };
                n += v.map_or(0, |x| x.len());
            }
            assert_eq!(n, (l_fix / 8) * 24 * 5);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("fix_row_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("fix_row_L_pruv".into(), Box::new(move || run(false))));
    }
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut n = 0usize;
            for i in 0..l_canon {
                let s = black_box(rows[i % 4]);
                n += (if hand_lane { hand::is_canonical(s) } else { sol::is_canonical(s) }) as usize;
            }
            assert_eq!(n, l_canon / 4);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("is_canonical_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("is_canonical_L_pruv".into(), Box::new(move || run(false))));
    }
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut n = 0usize;
            for i in 0..m_zoned {
                let s = black_box(zoned[i % 4]);
                n += (if hand_lane { hand::zoned_ms(s) } else { sol::zoned_ms(s) }).is_some() as usize;
            }
            assert_eq!(n, (m_zoned / 4) * 3);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("zoned_ms_M_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("zoned_ms_M_pruv".into(), Box::new(move || run(false))));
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
        _ => panic!("usage: cases <file> | perf <rounds> <l_fix> <l_canon> <m_zoned>"),
    }
}
