#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::str::SplitWhitespace;
use std::time::Instant;

struct Input<'a>(SplitWhitespace<'a>);

impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn n(&mut self) -> i64 { self.word().parse().unwrap() }
    fn b(&mut self) -> bool { self.n() != 0 }
    fn s(&mut self) -> String {
        let hex = self.word().strip_prefix('x').unwrap();
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Vec<String> { (0..self.n()).map(|_| self.s()).collect() }
    fn numbers(&mut self) -> Vec<i64> { (0..self.n()).map(|_| self.n()).collect() }
}

trait Text {
    fn utf8(&self) -> &str;
}
impl Text for String {
    fn utf8(&self) -> &str { self }
}

trait Ints {
    fn ints(&self) -> &[i64];
}
impl Ints for Vec<i64> {
    fn ints(&self) -> &[i64] { self }
}

#[cfg(tabcopy_llvm)]
impl Text for sol::pruv_owned::PruvOwned<u8> {
    fn utf8(&self) -> &str { std::str::from_utf8(self.as_slice()).unwrap() }
}
#[cfg(tabcopy_llvm)]
impl Ints for sol::pruv_owned::PruvOwned<i64> {
    fn ints(&self) -> &[i64] { self.as_slice() }
}

fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for byte in s.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn bump<T>(items: &mut Vec<T>, found: i64, drop: i64, value: T) {
    if found >= 0 { items.remove(found as usize); }
    items.push(value);
    items.drain(..drop as usize);
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let answer = match input.word() {
            "K" => show(&[$lane::body_cap() as i64, $lane::entry_cap() as i64,
                $lane::session_cap() as i64, $lane::check_cap(), $lane::attachment_cap() as i64]),
            "B" => {
                let truncated = input.b();
                let result = $lane::body_of(&input.strings(), truncated);
                format!("{},{}", i64::from(result.cut), hex(&result.body))
            }
            "P" => $lane::project_key_choice(&input.s(), input.n(), &input.strings()).to_string(),
            "A" => $lane::access_code(input.b(), input.b(), input.b(), input.b()).to_string(),
            "E" => $lane::read_precheck(input.b(), input.b(), input.b()).to_string(),
            "V" => $lane::read_validity(input.b(), input.b(), input.b(), input.b(), input.b(), input.b()).to_string(),
            "G" => i64::from($lane::read_again(input.n(), input.b())).to_string(),
            "U" => i64::from($lane::usable(input.b(), input.b())).to_string(),
            "T" => {
                let (usable, cut, body) = (input.b(), input.b(), input.s());
                hex($lane::copy_text(&input.s(), &input.s(), &input.s(), &input.s(), usable,
                    &input.s(), &input.s(), &input.s(), &input.s(), &input.s(), &input.s(), &body, cut).utf8())
            }
            "M" => {
                let r = $lane::remember_plan(&input.s(), &input.strings(), &input.s(), &input.strings());
                show(&[r.found_entry, r.entry_drop, r.found_session, r.session_drop])
            }
            "R" => {
                let mut sessions: Vec<String> = Vec::new();
                let mut lists: Vec<Vec<String>> = Vec::new();
                let mut plans = Vec::new();
                for _ in 0..input.n() {
                    let (id, sid) = (input.s(), input.s());
                    let empty = Vec::new();
                    let entries = sessions.iter().position(|key| key == &sid)
                        .map_or(&empty, |index| &lists[index]);
                    let r = $lane::remember_plan(&id, entries, &sid, &sessions);
                    plans.push(show(&[r.found_entry, r.entry_drop, r.found_session, r.session_drop]));
                    let mut mine = if r.found_session >= 0 {
                        lists[r.found_session as usize].clone()
                    } else {
                        Vec::new()
                    };
                    bump(&mut mine, r.found_entry, r.entry_drop, id);
                    bump(&mut lists, r.found_session, r.session_drop, mine);
                    bump(&mut sessions, r.found_session, r.session_drop, sid);
                }
                plans.join("/")
            }
            "D" => {
                let ids = input.strings();
                let dropped = $lane::prune_plan(&ids, &input.strings());
                let gone = $lane::session_gone(ids.len() as i64, dropped.ints().len() as i64);
                let mut result = vec![i64::from(gone)];
                result.extend_from_slice(dropped.ints());
                show(&result)
            }
            "I" => $lane::check_item(input.n(), input.n()).to_string(),
            "S" => $lane::read_state(input.n()).to_string(),
            "C" => show($lane::check_states(&input.numbers(), &input.numbers()).ints()),
            kind => panic!("unknown case {kind}"),
        };
        assert!(input.0.next().is_none());
        answer
    }};
}

fn smoke(name: &str, rounds: usize, hand: impl Fn(), pruv: impl Fn()) {
    let mut times = [Vec::new(), Vec::new()];
    let lanes: [&dyn Fn(); 2] = [&hand, &pruv];
    for lane in lanes { lane(); }
    for round in 0..rounds {
        for index in [round % 2, 1 - round % 2] {
            let start = Instant::now();
            for _ in 0..300 { lanes[index](); }
            times[index].push(start.elapsed().as_nanos());
        }
    }
    let [h, p] = times.map(|mut values| {
        values.sort_unstable();
        values[rounds / 2]
    });
    println!("{name} smoke  hand {h} ns  Pruv {p} ns  ratio {:.3}", p as f64 / h.max(1) as f64);
}

fn perf(rounds: usize) {
    let under = vec!["한a".repeat(1024), "read".repeat(1024)];
    let over = vec!["x".repeat(32767), "한�".repeat(11000)];
    let flags = [1, 3, 1, 9, 1, 0, 1, 1, 1, 137, 65, 1, 3, 1, 1, 1];
    let reads = [1; 16];
    let entries: Vec<_> = (0..32).map(|i| format!("attachment-{i}")).collect();
    let sessions: Vec<_> = (0..50).map(|i| format!("session-{i}")).collect();
    macro_rules! body { ($lane:ident, $lines:expr) => { || {
        black_box($lane::body_of(black_box($lines), black_box(false)));
    } }; }
    macro_rules! checks { ($lane:ident) => { || {
        black_box($lane::check_states(black_box(&flags), black_box(&reads)));
    } }; }
    macro_rules! remember { ($lane:ident) => { || {
        black_box($lane::remember_plan(black_box("new"), black_box(&entries),
            black_box("session-49"), black_box(&sessions)));
    } }; }
    smoke("body_of M", rounds, body!(hand, &under), body!(sol, &under));
    smoke("body_of L", rounds, body!(hand, &over), body!(sol, &over));
    smoke("check_states M", rounds, checks!(hand), checks!(sol));
    smoke("remember_plan M", rounds, remember!(hand), remember!(sol));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let file = std::fs::read_to_string(&args[2]).unwrap();
            for line in file.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        mode => panic!("unknown mode {mode}"),
    }
}
