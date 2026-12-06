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

fn enc<T: Bytes>(value: T) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in value.u8s().iter() {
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

// "-" is an empty list.
fn ints(word: &str) -> Vec<i64> {
    if word == "-" {
        return Vec::new();
    }
    word.split(',').map(|w| w.parse().unwrap()).collect()
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            // One riskGate run as the host drives it: early ladder, frame and url reads, the read, the final verdict.
            // 0 run, 1 stale, 2 needs approval.
            fn drive(op: i64, grant: bool, submit: bool, accept: bool, dialog: bool, press: bool, ref_frame: bool, origin_null: bool,
                     origin_local: bool, frame_url: bool, top_url: bool, top_gated: bool, has_xy: bool, read_none: bool,
                     risks_n: usize, covered: bool, matched: bool, takeover: bool, user_turn: bool, human: bool) -> i64 {
                let e = $module::gate_early(op, grant, submit, accept, dialog, press);
                if e == 0 || e == 1 { return 0; }
                if e == 2 { return 1; }
                let framed = $module::frame_pick($module::uses_ref(op, has_xy) && ref_frame, origin_null, origin_local);
                let p = $module::gate_pass(grant, !$module::url_present(framed, frame_url, top_url, top_gated));
                if p != 3 { return if p == 1 { 0 } else { 1 }; }
                if op != 4 {
                    let p = $module::gate_pass(grant, read_none);
                    if p != 3 { return if p == 1 { 0 } else { 1 }; }
                }
                $module::gate_final(grant, matched, takeover, user_turn, human, risks_n, covered)
            }
            match fields {
                ["G", op, g, sb, ac, dl, pr, rf, on, ol, fu, tu, tg, xy, rn, rs, cv, mt, tk, ut, hu] => drive(
                    op.parse().unwrap(), flag(g), flag(sb), flag(ac), flag(dl), flag(pr), flag(rf), flag(on), flag(ol), flag(fu),
                    flag(tu), flag(tg), flag(xy), flag(rn), rs.parse().unwrap(), flag(cv), flag(mt), flag(tk), flag(ut), flag(hu)).to_string(),
                ["U", g, kn, on, ol, fu, tu, tg, cv, mt, tk, ut, hu] => {
                    let framed = $module::frame_pick(flag(kn), flag(on), flag(ol));
                    if !$module::url_present(framed, flag(fu), flag(tu), flag(tg)) {
                        return (if flag(g) { 1 } else { 0 }).to_string();
                    }
                    $module::upload_final(flag(g), flag(mt), flag(tk), flag(ut), flag(hu), flag(cv)).to_string()
                }
                ["B", kn, on, ol, fu, tu, tg] => {
                    let framed = $module::frame_pick(flag(kn), flag(on), flag(ol));
                    i64::from($module::url_present(framed, flag(fu), flag(tu), flag(tg))).to_string()
                }
                ["S", hf, sig, hn, id] => enc($module::target_signature_text(flag(hf), &decode(sig), flag(hn), id.parse().unwrap())),
                ["F", hf, fid, ho, org, key, main] => enc($module::token_frame_text(
                    flag(hf), &decode(fid), flag(ho), &decode(org), &decode(key), &decode(main))),
                ["C", files, ends, sizes, shas, sha_ends] => enc($module::upload_copies_text(
                    &decode(files), &ints(ends), &ints(sizes), &decode(shas), &ints(sha_ends))),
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
    let mut files = String::new();
    let mut ends = Vec::new();
    let mut shas = String::new();
    let mut sha_ends = Vec::new();
    let mut sizes = Vec::new();
    for i in 0..2000 {
        files.push_str(&format!("/tmp/lair-upload/session-{i}/dir \"q\"\\n/file{i}.txt"));
        ends.push(files.len() as i64);
        shas.push_str(&"0123456789abcdef".repeat(4));
        sha_ends.push(shas.len() as i64);
        sizes.push(1000 + i as i64);
    }
    smoke_cell("upload_copies_text L", rounds, 30,
        || { black_box(hand::upload_copies_text(black_box(files.as_str()), black_box(&ends), black_box(&sizes), black_box(shas.as_str()), black_box(&sha_ends))); },
        || { black_box(sol::upload_copies_text(black_box(files.as_str()), black_box(&ends), black_box(&sizes), black_box(shas.as_str()), black_box(&sha_ends))); });
    let sig = "button|Send message|submit|form-post|".repeat(20);
    smoke_cell("target_signature_text M", rounds, 200_000,
        || { black_box(hand::target_signature_text(black_box(true), black_box(sig.as_str()), black_box(true), black_box(48213))); },
        || { black_box(sol::target_signature_text(black_box(true), black_box(sig.as_str()), black_box(true), black_box(48213))); });
    smoke_cell("gate_early/gate_final tiny", rounds, 2_000_000,
        || {
            black_box(hand::gate_early(black_box(3), black_box(false), black_box(true), black_box(false), black_box(false), black_box(false)));
            black_box(hand::gate_final(black_box(true), black_box(true), black_box(false), black_box(false), black_box(false), black_box(1), black_box(false)));
        },
        || {
            black_box(sol::gate_early(black_box(3), black_box(false), black_box(true), black_box(false), black_box(false), black_box(false)));
            black_box(sol::gate_final(black_box(true), black_box(true), black_box(false), black_box(false), black_box(false), black_box(1), black_box(false)));
        });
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
