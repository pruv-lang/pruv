#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() != 0
    }

    fn text(&mut self) -> String {
        let hex = self.0.next().unwrap().strip_prefix('x').unwrap().as_bytes();
        assert_eq!(hex.len() % 2, 0);
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn list<T>(&mut self, parse: impl Fn(&str) -> T) -> Vec<T> {
        let word = self.0.next().unwrap();
        if word == "-" { return Vec::new(); }
        word.split(',').map(parse).collect()
    }

    fn numbers(&mut self) -> Vec<i64> {
        self.list(|word| word.parse().unwrap())
    }

    fn flags(&mut self) -> Vec<bool> {
        self.list(|word| word.parse::<i64>().unwrap() != 0)
    }
}

fn bit(value: bool) -> String {
    i64::from(value).to_string()
}

fn csv(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "undo_order" => { let (k, s) = (input.numbers(), input.numbers()); csv($module::undo_order(&k, &s).as_slice()) }
            "is_open" => bit($module::is_open(input.flag(), input.flag())),
            "is_target" => bit($module::is_target(input.flag(), input.flag(), input.flag())),
            "empty_value" => bit($module::empty_value(input.number(), input.number())),
            "foreign_field" => { let (a, e) = (input.flags(), input.flags()); $module::foreign_field(&a, &e).to_string() }
            "thread_fields" => {
                let (a, e, t) = (input.flags(), input.flags(), input.flags());
                $module::thread_fields(&a, &e, &t).to_string()
            }
            "judge_thread" => {
                let (found, blocked, bad, draft, attach, changed) = (input.flag(), input.flag(), input.flag(), input.flag(), input.flag(), input.flag());
                let (bobj, bsame, src, folder, origin) = (input.flag(), input.flag(), input.text(), input.flag(), input.flag());
                let (othread, imported, started, path) = (input.text(), input.number(), input.number(), input.flag());
                let (count, present, sthread, last, lref, lstore) = (input.number(), input.flag(), input.text(), input.flag(), input.flag(), input.flag());
                $module::judge_thread(found, blocked, bad, draft, attach, changed, bobj, bsame, &src, folder, origin, &othread,
                                      imported, started, path, count, present, &sthread, last, lref, lstore).to_string()
            }
            "judge_mcp" => $module::judge_mcp(input.flag(), input.flag(), input.flag(), input.flag(), input.flag(), input.flag(), input.flag()).to_string(),
            "judge_memory" => $module::judge_memory(input.flag(), input.flag(), input.flag()).to_string(),
            "judge_project" => {
                let (found, created, started) = (input.flag(), input.number(), input.number());
                let (chats, sources, folders, rules, foreign) = (input.flag(), input.flag(), input.flag(), input.number(), input.number());
                let (name, path) = (input.flag(), input.flag());
                let (wt, sc, bk, cp, pr, rt, dg) = (input.number(), input.number(), input.number(), input.number(), input.number(), input.number(), input.number());
                let (memory, comments, mcp, skill, people, busy) = (input.flag(), input.flag(), input.flag(), input.flag(), input.number(), input.flag());
                $module::judge_project(found, created, started, chats, sources, folders, rules, foreign, name, path,
                                       wt, sc, bk, cp, pr, rt, dg, memory, comments, mcp, skill, people, busy).to_string()
            }
            entry => panic!("unknown entry {entry}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

#[cfg(pruv)]
fn measure_cell(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> i64, pruv: impl Fn() -> i64) {
    use std::time::Instant;
    fn sample(run: &impl Fn() -> i64) -> (f64, i64) {
        let start = Instant::now();
        let checksum = std::hint::black_box(run());
        (start.elapsed().as_nanos() as f64, checksum)
    }

    assert!(rounds > 0);
    let mut hand_times = Vec::new();
    let mut pruv_times = Vec::new();
    for round in 0..rounds {
        let (hand_sample, pruv_sample) = if round % 2 == 0 {
            let hand_sample = sample(&hand);
            (hand_sample, sample(&pruv))
        } else {
            let pruv_sample = sample(&pruv);
            (sample(&hand), pruv_sample)
        };
        assert_eq!(hand_sample.1, pruv_sample.1, "{name}, round {round}");
        hand_times.push(hand_sample.0 / calls as f64);
        pruv_times.push(pruv_sample.0 / calls as f64);
    }
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0
    };
    let hand_ns = median(hand_times);
    let pruv_ns = median(pruv_times);
    println!("{name}: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x", pruv_ns / hand_ns);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::hint::black_box;
    let mut state: u64 = 0x9E3779B97F4A7C15;
    let mut next = move || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; state };
    // undo_order L: 50,000 ledger items, kinds 0..=4 (4 is dropped), random sequence numbers.
    let kinds: Vec<i64> = (0..50_000).map(|_| (next() % 5) as i64).collect();
    let seqs: Vec<i64> = (0..50_000).map(|_| (next() % 1_000_000) as i64).collect();
    // Ladder inputs: 100k tuples of flags, numbers and text indexes.
    struct Tuple { f: [bool; 24], n: [i64; 8], t: [usize; 3] }
    let tuples: Vec<Tuple> = (0..100_000).map(|_| {
        let r = next();
        let mut f = [false; 24];
        for (k, slot) in f.iter_mut().enumerate() { *slot = (r >> k) & 1 == 1; }
        // Mostly-passing flags so the ladders run deep, as a clean import would.
        let pass = next() % 4 != 0;
        if pass { for k in [0usize, 6, 7, 9, 10, 14, 16, 18, 20, 21] { f[k] = true; } for k in [1usize, 2, 3, 4, 5, 19, 22, 23] { f[k] = false; } }
        let base = (next() % 1000) as i64;
        Tuple { f, n: [base + 1000, base + 500 + (next() % 1000) as i64, (next() % 3) as i64, (next() % 4) as i64, (next() % 3) as i64, 0, 1, (next() % 5) as i64 - 1], t: [(next() % 6) as usize, (next() % 6) as usize, (next() % 6) as usize] }
    }).collect();
    let texts = ["x\nthread-one", "path\nthread-two-longer-id", "a\nb\nc", "noline", "p\n", "\nth"];
    let threads = ["thread-one", "thread-two-longer-id", "b\nc", "th", "", "thread-x"];
    // Field arrays for the two walks, 12 fields each.
    let walks: Vec<([bool; 12], [bool; 12], [bool; 12])> = (0..100_000).map(|_| {
        let r = next();
        let (mut a, mut e, mut t) = ([false; 12], [false; 12], [false; 12]);
        for k in 0..12 { a[k] = (r >> k) & 1 == 1; e[k] = (r >> (12 + k)) % 5 != 0; t[k] = (r >> (24 + k)) & 3 == 0; }
        for k in 0..12 { if !a[k] && !e[k] && next() % 8 != 0 { e[k] = true; } }
        (a, e, t)
    }).collect();
    macro_rules! order {
        ($m:ident) => {{
            let out = $m::undo_order(black_box(&kinds), black_box(&seqs));
            let out = black_box(out.as_slice());
            out.len() as i64 + out[0] + out[out.len() / 2] + out[out.len() - 1]
        }};
    }
    macro_rules! threads {
        ($m:ident) => {
            black_box(&tuples).iter().map(|x| $m::judge_thread(x.f[0], x.f[1], x.f[2], x.f[3], x.f[4], x.f[5], x.f[6], x.f[7],
                texts[x.t[0]], x.f[8], x.f[9], threads[x.t[1]], x.n[0], x.n[1], x.f[10], x.n[2], x.f[11], threads[x.t[2]],
                x.f[12], x.f[13], x.f[14])).sum()
        };
    }
    macro_rules! mcps {
        ($m:ident) => {
            black_box(&tuples).iter().map(|x| $m::judge_mcp(x.f[0], x.f[1], x.f[2], x.f[6], x.f[7], x.f[5], x.f[15])).sum()
        };
    }
    macro_rules! memories {
        ($m:ident) => {
            black_box(&tuples).iter().map(|x| $m::judge_memory(x.f[0], x.f[6], x.f[7])).sum()
        };
    }
    macro_rules! projects {
        ($m:ident) => {
            black_box(&tuples).iter().map(|x| $m::judge_project(x.f[0], x.n[0], x.n[1], x.f[1], x.f[2], x.f[3], x.n[2] % 3, x.n[7],
                x.f[4], x.f[5], x.n[5], x.n[5], x.n[5], x.n[5], x.n[5], x.n[5], x.n[5], x.f[16], x.f[17], x.f[18], x.f[19],
                x.n[5], x.f[20])).sum()
        };
    }
    macro_rules! foreign {
        ($m:ident) => {
            black_box(&walks).iter().map(|(a, e, _)| $m::foreign_field(a, e)).sum()
        };
    }
    macro_rules! fields {
        ($m:ident) => {
            black_box(&walks).iter().map(|(a, e, t)| $m::thread_fields(a, e, t)).sum()
        };
    }
    macro_rules! empties {
        ($m:ident) => {
            black_box(&tuples).iter().map(|x| i64::from($m::empty_value(x.n[3], x.n[2] % 2))).sum()
        };
    }
    macro_rules! targets {
        ($m:ident) => {
            black_box(&tuples).iter().map(|x| i64::from($m::is_target(x.f[0], x.f[1], x.f[2]))).sum()
        };
    }
    measure_cell("undo_order L", rounds, 1, || order!(hand), || order!(sol));
    measure_cell("judge_thread M", rounds, tuples.len(), || threads!(hand), || threads!(sol));
    measure_cell("judge_mcp M", rounds, tuples.len(), || mcps!(hand), || mcps!(sol));
    measure_cell("judge_memory M", rounds, tuples.len(), || memories!(hand), || memories!(sol));
    measure_cell("judge_project M", rounds, tuples.len(), || projects!(hand), || projects!(sol));
    measure_cell("foreign_field M", rounds, walks.len(), || foreign!(hand), || foreign!(sol));
    measure_cell("thread_fields M", rounds, walks.len(), || fields!(hand), || fields!(sol));
    measure_cell("empty_value tiny", rounds, tuples.len(), || empties!(hand), || empties!(sol));
    measure_cell("is_target tiny", rounds, tuples.len(), || targets!(hand), || targets!(sol));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                let expected = run_case!(hand, line);
                #[cfg(pruv)]
                println!("{}|{}", expected, run_case!(sol, line));
                #[cfg(not(pruv))]
                println!("{}", expected);
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
