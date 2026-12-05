#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::hint::black_box;
use std::time::Instant;

trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

#[derive(Clone, Default)]
struct Case {
    kind: char,
    external: bool,
    imported: bool,
    from: i64,
    source: String,
    to: i64,
    has_account: bool,
    account: String,
    slots: Vec<String>,
    has_summary: Vec<bool>,
    discarded: Vec<bool>,
    status: Vec<i64>,
    has_text: Vec<bool>,
    conf_engine: Vec<i64>,
    conf_has_account: Vec<bool>,
    conf_account: Vec<String>,
    ends: Vec<i64>,
}

fn text(hex: &str) -> String {
    if hex == "-" {
        return String::new();
    }
    String::from_utf8((0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn list<T>(word: &str, decode: impl FnMut(&str) -> T) -> Vec<T> {
    if word == "~" {
        return Vec::new();
    }
    word.split(',').map(decode).collect()
}

fn number(word: &str) -> i64 { word.parse().unwrap() }
fn flag(word: &str) -> bool { word == "1" }

fn parse(line: &str) -> Case {
    let mut words = line.split_whitespace();
    let mut next = || words.next().unwrap();
    let mut c = Case { kind: next().chars().next().unwrap(), ..Case::default() };
    if matches!(c.kind, 'I' | 'S') {
        c.external = flag(next());
        c.imported = flag(next());
        c.from = number(next());
        c.source = text(next());
    }
    if c.kind != 'R' {
        c.to = number(next());
        c.has_account = flag(next());
        c.account = text(next());
    }
    if c.kind == 'S' {
        c.slots = list(next(), text);
    }
    if c.kind != 'I' {
        c.has_summary = list(next(), flag);
        c.discarded = list(next(), flag);
    }
    if matches!(c.kind, 'C' | 'S') {
        c.status = list(next(), number);
        if c.kind == 'C' {
            c.has_text = list(next(), flag);
        } else {
            c.has_text = vec![false; c.has_summary.len()];
        }
        c.conf_engine = list(next(), number);
        c.conf_has_account = list(next(), flag);
        c.conf_account = list(next(), text);
        c.ends = list(next(), number);
    }
    assert!(words.next().is_none());
    c
}

macro_rules! summary_rows {
    ($module:ident, $case:expr) => {{
        let c = $case;
        match c.kind {
            'C' | 'S' => Some($module::summary_rows_new(&c.has_summary, &c.discarded,
                &c.status, &c.has_text, &c.conf_engine, &c.conf_has_account,
                c.conf_account.clone(), &c.ends)),
            _ => None,
        }
    }};
}

macro_rules! call {
    ($module:ident, $case:expr, $rows:expr) => {{
        let c = $case;
        match c.kind {
            'I' => ($module::imported_left(c.external, c.imported, c.from, &c.source,
                c.to, c.has_account, &c.account) as i64, 0),
            'R' => ($module::summary_record(&c.has_summary, &c.discarded), 0),
            'S' => {
                let out = $module::state_for($rows.as_ref().unwrap(), c.external, c.imported, c.from,
                    &c.source, c.to, c.has_account, &c.account, &c.slots);
                let pair = out.codes();
                assert_eq!(pair.len(), 2);
                (pair[0], pair[1])
            }
            'C' => ($module::confirmed_record($rows.as_ref().unwrap(), c.to, c.has_account, &c.account), 0),
            _ => panic!("unknown entry {}", c.kind),
        }
    }};
}

fn show(kind: char, (first, second): (i64, i64)) -> String {
    if kind == 'S' { format!("{first},{second}") } else { first.to_string() }
}

macro_rules! perf_lane {
    ($module:ident, $inputs:expr, $calls:expr) => {{
        // Each state_for input shares the same summary columns and varies only the thread slots.
        let rows = summary_rows!($module, black_box(&$inputs[0]));
        let mut check = (0, 0);
        for i in 0..$calls {
            let input = black_box(&$inputs[i % $inputs.len()]);
            let (first, second) = black_box(call!($module, input, rows));
            check.0 += first;
            check.1 += second;
        }
        check
    }};
}

fn perf(rounds: usize) {
    for (kind, records, calls, label) in [
        ('C', 100_000, 1, "confirmed_record L"),
        ('S', 10_000, 3, "state_for M"),
        ('I', 0, 1_000_000, "imported_left M"),
    ] {
        let mut c = Case {
            kind, external: true, imported: true, source: "터미널:계정:work".into(),
            has_account: true, account: "계정:work".into(), to: i64::from(kind == 'S'),
            has_summary: vec![true; records], discarded: vec![kind == 'S'; records],
            status: vec![1; records], has_text: vec![true; records],
            conf_engine: vec![i64::from(kind == 'S'); records * 3], conf_has_account: vec![true; records * 3],
            conf_account: vec!["계정:wore".into(); records * 3],
            ends: (1..=records as i64).map(|i| i * 3).collect(),
            ..Case::default()
        };
        if records > 0 {
            c.discarded[0] = false;
            c.conf_account[2] = c.account.clone();
        }
        let inputs = if kind == 'I' {
            vec![Case { kind: 'I', source: "home".into(), has_account: false, ..Case::default() }, c,
                Case { kind: 'I', external: true, imported: true, source: "prefix:other".into(), ..Case::default() }]
        } else if kind == 'S' {
            vec![
                Case { slots: vec!["other".into(), "claude:계정:work".into()], ..c.clone() },
                Case { slots: vec!["other".into()], ..c.clone() },
                Case { slots: vec!["xlaude:계정:work".into()], ..c },
            ]
        } else {
            vec![c]
        };
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..rounds {
            let mut checks = [(0, 0); 2];
            for offset in 0..2 {
                let lane = (round + offset) % 2;
                let start = Instant::now();
                checks[lane] = if lane == 0 {
                    perf_lane!(hand, inputs, calls)
                } else {
                    perf_lane!(sol, inputs, calls)
                };
                times[lane].push(start.elapsed().as_nanos());
            }
            assert_eq!(checks[0], checks[1]);
        }
        for lane in &mut times {
            lane.sort_unstable();
        }
        let [hand, pruv] = times.map(|lane| lane[rounds / 2]);
        println!("smoke {label} records={records} calls={calls} hand={hand}ns pruv={pruv}ns ratio={:.3}",
            pruv as f64 / hand.max(1) as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                let c = parse(line);
                let hand_rows = summary_rows!(hand, &c);
                let sol_rows = summary_rows!(sol, &c);
                println!("{}\t{}", show(c.kind, call!(hand, &c, hand_rows)),
                    show(c.kind, call!(sol, &c, sol_rows)));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds>"),
    }
}
