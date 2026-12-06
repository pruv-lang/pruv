#[path = "@HAND@"]
#[allow(dead_code)]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
#[allow(dead_code)]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// Pruv Vec<i64> results are Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm (run.py fills @OUTIMPL@ for llvm).
trait Ints { fn i64s(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn i64s(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn list<T: Ints>(value: T) -> String {
    let words: Vec<String> = value.i64s().iter().map(|v| v.to_string()).collect();
    if words.is_empty() { "-".to_string() } else { words.join(",") }
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag"),
    }
}

// scene flags: a string of 0 / 1 digits, "-" for none.
fn digits(word: &str) -> Vec<i64> {
    if word == "-" { return Vec::new(); }
    word.bytes().map(|b| i64::from(b - b'0')).collect()
}

fn ints(word: &str) -> Vec<i64> {
    if word == "-" { return Vec::new(); }
    word.split(',').map(|v| v.parse().unwrap()).collect()
}

// Host model of createCheckSlots: the queue, the counted flags and the event trace stay here; every transition is decided by an entry.
#[cfg(piece_slots)]
macro_rules! sim {
    ($module:ident, $name:ident) => {
        fn $name(limit: i64, script: &str) -> String {
            use std::collections::BTreeMap;
            let (mut used, mut closed) = (0i64, false);
            let mut queue: Vec<(i64, i64)> = Vec::new();
            let mut running: BTreeMap<i64, bool> = BTreeMap::new();
            let mut events: Vec<String> = Vec::new();
            for op in script.split(',') {
                let args: Vec<i64> = if op.len() > 1 { op[1..].split('.').map(|v| v.parse().unwrap()).collect() } else { Vec::new() };
                match op.as_bytes()[0] {
                    b'R' => {
                        let (r, key, aborted) = (args[0], args[1], args[2] != 0);
                        match $module::slot_enter(used, closed, aborted, limit) {
                            2 => events.push(format!("x{r}")),
                            0 => { used += 1; running.insert(r, true); events.push(format!("s{r}")); }
                            1 => queue.push((r, key)),
                            _ => panic!("bad enter"),
                        }
                    }
                    b'F' => {
                        if let Some(counted) = running.remove(&args[0]) {
                            events.push(format!("f{}", args[0]));
                            match $module::slot_finish(counted, queue.len() as i64) {
                                0 => {}
                                1 => { let (w, _) = queue.remove(0); running.insert(w, true); events.push(format!("s{w}")); }
                                2 => used -= 1,
                                _ => panic!("bad finish"),
                            }
                        }
                    }
                    b'A' => {
                        if let Some(at) = queue.iter().position(|q| q.0 == args[0]) {
                            queue.remove(at);
                            events.push(format!("x{}", args[0]));
                        }
                    }
                    b'P' => {
                        let keys: Vec<i64> = queue.iter().map(|q| q.1).collect();
                        for _ in 0..$module::slot_promote(&keys, args[0]) {
                            let at = queue.iter().position(|q| q.1 == args[0]).unwrap();
                            let (w, _) = queue.remove(at);
                            running.insert(w, false);
                            events.push(format!("s{w}"));
                        }
                    }
                    b'C' => {
                        closed = true;
                        for _ in 0..$module::slot_clear(queue.len() as i64) {
                            let (w, _) = queue.remove(0);
                            events.push(format!("x{w}"));
                        }
                    }
                    _ => panic!("bad op"),
                }
            }
            if events.is_empty() { "-".to_string() } else { events.join(",") }
        }
    };
}
#[cfg(piece_slots)]
sim!(hand, sim_hand);
#[cfg(all(piece_slots, not(hand_only)))]
sim!(sol, sim_pruv);

#[cfg(piece_attach)]
macro_rules! lane {
    ($module:ident, $evaluate:ident, $sim:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["P", a, p] => $module::path_verdict(flag(a), &decode(p)).to_string(),
                ["I", st, so, ar, n, po, ug, ut, uo] => $module::import_input_verdict(flag(st), flag(so), flag(ar),
                    n.parse().unwrap(), flag(po), flag(ug), flag(ut), flag(uo)).to_string(),
                ["S", f, e] => $module::session_verdict(flag(f), flag(e)).to_string(),
                ["L", p, n] => $module::limit_verdict(p.parse().unwrap(), n.parse().unwrap()).to_string(),
                ["N", flags, count] => list($module::scene_plan(&digits(flags), count.parse().unwrap())),
                _ => panic!("invalid wire input"),
            }
        }
    };
}

#[cfg(piece_slots)]
macro_rules! lane {
    ($module:ident, $evaluate:ident, $sim:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["T", limit, script] => $sim(limit.parse().unwrap(), script),
                ["E", u, c, a, l] => $module::slot_enter(u.parse().unwrap(), flag(c), flag(a), l.parse().unwrap()).to_string(),
                ["Q", c, w] => $module::slot_finish(flag(c), w.parse().unwrap()).to_string(),
                ["M", keys, key] => $module::slot_promote(&ints(keys), key.parse().unwrap()).to_string(),
                ["Z", w] => $module::slot_clear(w.parse().unwrap()).to_string(),
                _ => panic!("invalid wire input"),
            }
        }
    };
}
#[cfg(piece_attach)]
fn sim_hand() {}
#[cfg(piece_attach)]
#[cfg(not(hand_only))]
fn sim_pruv() {}
lane!(hand, eval_hand, sim_hand);
#[cfg(not(hand_only))]
lane!(sol, eval_pruv, sim_pruv);

fn preview(s: &str) -> &str {
    &s[..s.floor_char_boundary(120)]
}

fn compare(path: &str, evaluate: fn(&[&str]) -> String) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let actual = evaluate(input);
        cases += 1;
        if &actual != expected {
            mismatches += 1;
            if mismatches <= 3 {
                eprintln!("case {} ({}): expected {}, got {}", index + 1, input[0],
                    preview(expected), preview(&actual));
            }
        }
    }
    assert!(cases > 0);
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

fn measure(repetitions: usize, call: &mut impl FnMut()) -> u128 {
    let start = Instant::now();
    for _ in 0..repetitions {
        call();
    }
    start.elapsed().as_nanos()
}

fn smoke_cell(name: &str, rounds: usize, repetitions: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
    hand();
    pruv();
    let (mut h, mut p) = (0, 0);
    for round in 0..rounds {
        if round % 2 == 0 {
            h += measure(repetitions, &mut hand);
            p += measure(repetitions, &mut pruv);
        } else {
            p += measure(repetitions, &mut pruv);
            h += measure(repetitions, &mut hand);
        }
    }
    println!("smoke {name}: {:.3}x Pruv/hand", p as f64 / h as f64);
}

#[cfg(all(piece_attach, not(hand_only)))]
fn smoke(rounds: usize) {
    let flags: Vec<i64> = (0..100_000).map(|i| i64::from(i % 3 != 0)).collect();
    let path = "/".to_string() + &"😀".repeat(4095) + "a";
    smoke_cell("scene_plan L", rounds, 200,
        || { black_box(hand::scene_plan(black_box(&flags), black_box(100_000))); },
        || { black_box(sol::scene_plan(black_box(&flags), black_box(100_000))); });
    smoke_cell("path_verdict M", rounds, 20000,
        || { black_box(hand::path_verdict(black_box(true), black_box(path.as_str()))); },
        || { black_box(sol::path_verdict(black_box(true), black_box(path.as_str()))); });
    smoke_cell("import_input_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::import_input_verdict(black_box(true), true, true, black_box(3), true, false, false, false)); },
        || { black_box(sol::import_input_verdict(black_box(true), true, true, black_box(3), true, false, false, false)); });
    smoke_cell("limit_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::limit_verdict(black_box(5), black_box(3))); },
        || { black_box(sol::limit_verdict(black_box(5), black_box(3))); });
}

#[cfg(all(piece_slots, not(hand_only)))]
fn smoke(rounds: usize) {
    let keys: Vec<i64> = (0..100_000).map(|i| i % 2).collect();
    smoke_cell("slot_promote L", rounds, 500,
        || { black_box(hand::slot_promote(black_box(&keys), black_box(1))); },
        || { black_box(sol::slot_promote(black_box(&keys), black_box(1))); });
    smoke_cell("slot_enter/finish tiny", rounds, 2_000_000,
        || { let v = hand::slot_enter(black_box(2), false, false, black_box(3)); black_box(hand::slot_finish(v == 0, black_box(1))); },
        || { let v = sol::slot_enter(black_box(2), false, false, black_box(3)); black_box(sol::slot_finish(v == 0, black_box(1))); });
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, lane, path] if lane == "hand" => compare(path, eval_hand),
        #[cfg(not(hand_only))]
        [_, lane, path] if lane == "pruv" => compare(path, eval_pruv),
        #[cfg(not(hand_only))]
        [_, lane, rounds] if lane == "perf" => {
            smoke(rounds.parse().unwrap());
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASES or perf ROUNDS"),
    }
}
