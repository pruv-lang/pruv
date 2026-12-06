#![allow(dead_code)]
// One case per stdin line, with hand|pruv on stdout. Text travels as UTF-8 hex.
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn unhex(token: &str) -> String {
    if token == "-" { return String::new(); }
    let bytes: Vec<u8> = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// A String result is a String on rs/rust and a PruvOwned<u8> on rs/llvm; both are read as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn hex<T: Text>(text: &T) -> String {
    let bytes = text.bytes();
    if bytes.is_empty() { return "-".to_owned(); }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn flag(&mut self) -> bool { self.word() == "1" }
    fn text(&mut self) -> String { unhex(self.word()) }
    fn flags(&mut self) -> Vec<i64> {
        match self.word() {
            "-" => Vec::new(),
            word => word.split(',').map(|flag| flag.parse().unwrap()).collect(),
        }
    }
}

// Peak resident set of this process (Linux VmHWM); 0 elsewhere, where the runner falls back to the child's rusage.
fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap()))
        .unwrap_or(0)
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            match input.word() {
                "name_chars" => $module::name_chars().to_string(),
                "os_chars" => $module::os_chars().to_string(),
                "version_chars" => $module::version_chars().to_string(),
                "detail_chars" => $module::detail_chars().to_string(),
                "check_rows" => $module::check_rows().to_string(),
                "device_id_max" => $module::device_id_max().to_string(),
                "listen_state" => $module::listen_state(input.flag(), input.flag(), input.flag(), input.flag(), input.flag()).to_string(),
                "live_devices" => $module::live_devices(&input.flags()).to_string(),
                "open_invites" => $module::open_invites(&input.flags()).to_string(),
                "device_id_code" => $module::device_id_code(input.flag(), &input.text()).to_string(),
                "name_code" => $module::name_code(input.flag(), &input.text()).to_string(),
                "name_trimmed" => hex(&$module::name_trimmed(&input.text())),
                "needs_human" => $module::needs_human(&input.text(), input.flag(), input.flag()).to_string(),
                "device_live_code" => $module::device_live_code(input.flag(), input.flag()).to_string(),
                "settle_code" => $module::settle_code(input.flag(), input.flag(), input.flag()).to_string(),
                op => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let at_limit = format!("\u{feff}{}\u{200a}", "😀".repeat(40));
            let over_limit = format!("{}x\u{3000}", "😀".repeat(40));
            let iterations: u32 = if cell == "name_code-M" { 50_000 } else { 2_000_000 };
            let start = Instant::now();
            match cell {
                "name_code-M" => {
                    for i in 0..iterations {
                        let text = if i & 1 == 0 { &at_limit } else { &over_limit };
                        black_box($module::name_code(black_box(true), black_box(text.as_str())));
                    }
                }
                "needs_human-tiny" => {
                    for i in 0..iterations {
                        black_box($module::needs_human(black_box("conflict"), black_box(i & 1 != 0), black_box(false)));
                    }
                }
                "listen_state-tiny" => {
                    for i in 0..iterations {
                        black_box($module::listen_state(black_box(i & 1 == 0), black_box(true),
                            black_box(i & 2 == 0), black_box(true), black_box(i & 4 == 0)));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        }
    };
}

lane!(hand, hand_case, hand_bench);
lane!(sol, pruv_case, pruv_bench);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            "pruv" => pruv_bench,
            _ => panic!("unknown lane"),
        };
        let ns = bench(&args[3]);
        println!("{} {}", ns, peak_kib());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
