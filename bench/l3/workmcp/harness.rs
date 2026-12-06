// run.py substitutes the generated and hand module paths.
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@/workmcp.rs"]
mod hd;

use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

fn hex(value: &str) -> String {
    if value.is_empty() { return "-".into(); }
    let mut encoded = String::new();
    for byte in value.bytes() {
        write!(encoded, "{byte:02x}").unwrap();
    }
    encoded
}

fn unhex(value: &str) -> String {
    if value == "-" { return String::new(); }
    String::from_utf8((0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()).unwrap()
}

const OUTCOMES: [&str; 4] = ["imported", "already", "failed", "needs_action"];
const CODES: [&str; 4] = ["", "", "other-code", "mcp-secret-failed"];

struct Row {
    result: i64,
    id: u8,
    options: u8,
    code: usize,
    final_code: usize,
    key: String,
}

impl Row {
    fn parse(text: &str) -> Self {
        let fields: Vec<_> = text.split(',').collect();
        Self {
            result: fields[0].parse().unwrap(),
            id: fields[1].parse().unwrap(),
            options: fields[2].parse().unwrap(),
            code: fields[3].parse().unwrap(),
            final_code: fields[4].parse().unwrap(),
            key: unhex(fields[5]),
        }
    }
}

fn undo(flags: i64, has_keys: bool) -> String {
    let mut baseline = String::from(r#"{"revision":7,"label":"L","slug":"S","enabled":false,"defaultPolicy":"ask","scope":"user""#);
    if flags & 1 != 0 { baseline.push_str(r#","auth":"a""#); }
    if flags & 2 != 0 { baseline.push_str(r#","confirmWrites":true"#); }
    let keys = if has_keys { r#"["k"]"# } else { "[]" };
    format!(r#"{{"created":true,"baseline":{baseline}}},"secretKeys":{keys}}}"#)
}

fn complete(trace: &mut Vec<String>, seq: usize, outcome: usize, target: bool, undo: Option<&str>, code: Option<&str>) {
    let mut item = format!(r#"{{"outcome":"{}""#, OUTCOMES[outcome]);
    if target { write!(item, r#","targetRef":"s{seq}""#).unwrap(); }
    if let Some(code) = code { write!(item, r#","code":"{code}""#).unwrap(); }
    if let Some(undo) = undo { write!(item, r#","undo":{undo}"#).unwrap(); }
    trace.push(format!("complete:r:{seq}:{item}}}"));
}

macro_rules! host {
    ($port:ident, $flags:expr, $rows:expr) => {{
        let flags = $flags;
        let rows = $rows;
        let has_line = flags & 4 != 0;
        let scan = if has_line { "present" } else { "gone" };
        let mut trace = vec![format!("scan:{scan}")];
        let refusal = $port::import_refusal(flags & 1 != 0, flags & 2 != 0, has_line);
        let recorded = flags & 8 != 0;
        if refusal != 0 {
            let refused = ["", "busy", "scan-gone"][refusal as usize];
            trace.push(format!("return:{refused}:-"));
        } else {
            let mut undo_by_seq = vec![None; rows.len()];
            if recorded {
                trace.push(r#"run:{"id":"r","kind":"mcp","startedAt":"t","folders":1}"#.into());
                for (index, row) in rows.iter().enumerate() {
                    let seq = index + 1;
                    let end = $port::source_kind_end(&row.key) as usize;
                    let kind = hex(&row.key[..end]);
                    let title = if row.options & 16 != 0 { "" } else { "N" };
                    trace.push(format!(r#"item:r:[{seq},"mcp","{}","/m","{title}","{kind}"]"#, hex(&row.key)));
                    let plan = $port::outcome_plan(row.result, row.id == 1, row.options & 1 != 0, row.code >= 2);
                    let initial_undo = if plan & 8 != 0 {
                        let baseline = $port::baseline_flags(row.options & 2 != 0, row.options & 4 != 0);
                        undo_by_seq[index] = Some(baseline);
                        Some(undo(baseline, row.options & 8 != 0))
                    } else {
                        None
                    };
                    complete(&mut trace, seq, (plan & 3) as usize, plan & 4 != 0,
                        initial_undo.as_deref(), (plan & 16 != 0).then_some(CODES[row.code]));
                }
                trace.push(r#"finish:["r","done","t"]"#.into());
            }
            if $port::committed_verdict(recorded) == 0 {
                trace.push(format!("return:none:{}", rows.len()));
            } else {
                for (index, row) in rows.iter().enumerate() {
                    let baseline = undo_by_seq[index];
                    let fix = $port::secret_fix(row.final_code == 3, baseline.is_some());
                    if fix & 1 != 0 {
                        let fixed_undo = if fix & 2 != 0 { baseline.map(|bits| undo(bits, false)) } else { None };
                        complete(&mut trace, index + 1, 3, false, fixed_undo.as_deref(), Some(CODES[row.final_code]));
                    }
                }
                trace.push(r#"read:["r",0]"#.into());
                trace.push(format!("return:view:{}", rows.len()));
            }
        }
        trace.join("|")
    }};
}

fn measure<F, G>(cell: &str, rounds: usize, hand: F, pruv: G)
where
    F: Fn() -> u64,
    G: Fn() -> u64,
{
    fn sample(run: impl FnOnce() -> u64) -> (u128, u64) {
        let start = Instant::now();
        let check = black_box(run());
        (start.elapsed().as_nanos(), check)
    }

    let mut hand_ns = Vec::with_capacity(rounds);
    let mut pruv_ns = Vec::with_capacity(rounds);
    let mut check = 0;
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            (sample(&hand), sample(&pruv))
        } else {
            let p = sample(&pruv);
            (sample(&hand), p)
        };
        assert_eq!(h.1, p.1);
        check = h.1;
        hand_ns.push(h.0);
        pruv_ns.push(p.0);
    }
    hand_ns.sort_unstable();
    pruv_ns.sort_unstable();
    for (lane, times) in [("hand", hand_ns), ("pruv", pruv_ns)] {
        println!(r#"{{"lane":"{cell}_{lane}","median_ns":{},"check":{check}}}"#, times[rounds / 2]);
    }
}

macro_rules! timed {
    ($port:ident, $cell:expr, $keys:expr) => {{
        let mut check = 0;
        match $cell {
            "outcome_plan" => for n in 0..1_000_000 {
                let n = black_box(n);
                check += $port::outcome_plan(n % 3, n & 4 != 0, n & 8 != 0, n & 16 != 0) as u64;
            },
            "import_refusal" => for n in 0..1_000_000 {
                let n = black_box(n);
                check += $port::import_refusal(n & 1 != 0, n & 2 != 0, n & 4 != 0) as u64;
            },
            "source_kind_end_m" => for key in $keys {
                check += $port::source_kind_end(black_box(key.as_str())) as u64;
            },
            _ => panic!("unknown perf cell"),
        }
        check
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            let mut output = String::new();
            for line in input.lines() {
                let mut fields = line.split_whitespace();
                let flags: u8 = fields.next().unwrap().parse().unwrap();
                let rows: Vec<_> = fields.map(Row::parse).collect();
                writeln!(output, "{}\t{}", host!(hd, flags, &rows), host!(sol, flags, &rows)).unwrap();
            }
            print!("{output}");
        }
        "perf" => {
            let rounds: usize = args[2].parse().unwrap();
            assert!(rounds > 0);
            let cell = args[3].as_str();
            let keys: Vec<_> = (0..8192).map(|n| {
                let key = "한a".repeat(n % 127);
                if n % 3 == 0 { key } else { format!("{key}:suffix") }
            }).collect();
            measure(cell, rounds, || timed!(hd, cell, &keys), || timed!(sol, cell, &keys));
        }
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}

