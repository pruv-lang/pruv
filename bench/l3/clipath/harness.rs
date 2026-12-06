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

// Pruv String results are String on rs/rust and PruvOwned<u8> on rs/llvm (run.py fills @OUTIMPL@ for llvm).
trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn encode(text: &str) -> String {
    encode_bytes(text.as_bytes())
}

fn enc<T: Bytes>(value: T) -> String {
    encode_bytes(value.u8s())
}

fn encode_bytes(text: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in text.iter() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag"),
    }
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["L", m, s, o] => $module::link_kind(flag(m), flag(s), flag(o)).to_string(),
                ["R", base, target] => enc($module::resolve_posix(&decode(base), &decode(target))),
                ["H", base, link, shell, rt, rs, ok] => i64::from($module::points_at(
                    &decode(base), &decode(link), &decode(shell), &decode(rt), &decode(rs), flag(ok))).to_string(),
                ["O", path, wanted, cwd] =>
                    i64::from($module::on_path(&decode(path), &decode(wanted), &decode(cwd))).to_string(),
                ["S", kind, linux, deb, on] =>
                    $module::unix_status(kind.parse().unwrap(), flag(linux), deb.parse().unwrap(), flag(on)).to_string(),
                ["N", state, failed, eexist] =>
                    $module::install_decide(state.parse().unwrap(), flag(failed), flag(eexist)).to_string(),
                ["U", state, failed] => $module::uninstall_decide(state.parse().unwrap(), flag(failed)).to_string(),
                ["C", raw, kind, bin, mode, ex] => $module::path_edit_code(
                    &decode(raw), kind.parse().unwrap(), &decode(bin), mode.parse().unwrap(), &decode(ex)).to_string(),
                ["Q", raw, kind, bin, mode, ex] => enc($module::path_edit_text(
                    &decode(raw), kind.parse().unwrap(), &decode(bin), mode.parse().unwrap(), &decode(ex))),
                _ => panic!("invalid wire input"),
            }
        }
    };
}
lane!(hand, eval_hand);
#[cfg(not(hand_only))]
lane!(sol, eval_pruv);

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

#[cfg(not(hand_only))]
fn smoke(rounds: usize) {
    let bin = "C:\\Lair\\resources\\bin";
    let mut raw = String::new();
    for i in 0..200 {
        raw.push_str(&format!("C:\\Program Files\\Tool{i};"));
    }
    raw.push_str(bin);
    let removed = raw.clone();
    let expanded = "x\0".repeat(201);
    let mut path = String::new();
    for i in 0..300 {
        path.push_str(&format!("/opt/tool{i}/bin:../rel{i}/./x:"));
    }
    path.push_str("/home/u/.local/bin");
    let target = "../".repeat(60) + "x/./y//z";
    smoke_cell("path_edit M", rounds, 2000,
        || {
            let (r, b, e) = (black_box(raw.as_str()), black_box(bin), black_box(expanded.as_str()));
            black_box(hand::path_edit_code(r, 1, b, 1, e)); black_box(hand::path_edit_text(r, 1, b, 2, e));
            black_box(hand::path_edit_text(removed.as_str(), 0, b, 2, e));
        },
        || {
            let (r, b, e) = (black_box(raw.as_str()), black_box(bin), black_box(expanded.as_str()));
            black_box(sol::path_edit_code(r, 1, b, 1, e)); black_box(sol::path_edit_text(r, 1, b, 2, e));
            black_box(sol::path_edit_text(removed.as_str(), 0, b, 2, e));
        });
    smoke_cell("on_path M", rounds, 300,
        || { black_box(hand::on_path(black_box(path.as_str()), black_box("/home/u/.local/bin"), black_box("/home/u"))); },
        || { black_box(sol::on_path(black_box(path.as_str()), black_box("/home/u/.local/bin"), black_box("/home/u"))); });
    smoke_cell("resolve_posix M", rounds, 20000,
        || { black_box(hand::resolve_posix(black_box("/a/b/c/d/e/f"), black_box(target.as_str()))); },
        || { black_box(sol::resolve_posix(black_box("/a/b/c/d/e/f"), black_box(target.as_str()))); });
    smoke_cell("link_kind tiny", rounds, 2_000_000,
        || { black_box(hand::link_kind(black_box(false), black_box(true), black_box(true))); },
        || { black_box(sol::link_kind(black_box(false), black_box(true), black_box(true))); });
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
