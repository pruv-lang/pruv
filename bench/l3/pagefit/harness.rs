#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Debug;
use std::hint::black_box;
use std::str::FromStr;
use std::time::Instant;

fn sol_sizes(values: &[i64]) -> Vec<i64> { values.to_vec() }
@ABI@

macro_rules! lane {
    ($hand:expr, $entry:ident ($($arg:expr),* $(,)?)) => {{
        if $hand { hand::$entry($($arg),*) } else { sol::$entry($($arg),*) }
    }};
}

fn number<T: FromStr>(value: &str) -> T where T::Err: Debug {
    value.parse().unwrap()
}

fn text(value: &str) -> String {
    let hex = value.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn list<T>(value: &str, decode: impl FnMut(&str) -> T) -> Vec<T> {
    if value == "-" { Vec::new() } else { value.split(',').map(decode).collect() }
}

fn mismatch<T: Debug + PartialEq>(want: T, got: T) -> Option<String> {
    (want != got).then(|| format!("expected {want:?}, got {got:?}"))
}

fn cases(hand: bool, path: &str) -> bool {
    let mut count = 0;
    let mut failures = 0;
    for line in std::fs::read_to_string(path).unwrap().lines() {
        count += 1;
        let w: Vec<_> = line.split(' ').collect();
        let diff = match w[0] {
            "cut_end" => mismatch(number(w[3]), lane!(hand, cut_end(&text(w[1]), number(w[2])))),
            "shown" => {
                let want = text(w[3]);
                if hand {
                    mismatch(want.as_bytes(), hand::shown(&text(w[1]), number(w[2])).as_bytes())
                } else {
                    mismatch(want.as_bytes(), result_bytes(&sol::shown(&text(w[1]), number(w[2]))))
                }
            }
            "shown_tail" => {
                let want = text(w[3]);
                if hand {
                    mismatch(want.as_bytes(), hand::shown_tail(&text(w[1]), number(w[2])).as_bytes())
                } else {
                    mismatch(want.as_bytes(), result_bytes(&sol::shown_tail(&text(w[1]), number(w[2]))))
                }
            }
            "shown_reason" => {
                let want = text(w[4]);
                if hand {
                    mismatch(want.as_bytes(), hand::shown_reason(&text(w[1]), &text(w[2]), number(w[3])).as_bytes())
                } else {
                    mismatch(want.as_bytes(), result_bytes(&sol::shown_reason(&text(w[1]), &text(w[2]), number(w[3]))))
                }
            }
            "page_offset" => mismatch(number(w[4]), lane!(hand, page_offset(w[1] == "1", w[2] == "1", number(w[3])))),
            "paged_data" => {
                let sizes = list(w[1], number);
                let want: Vec<i64> = list(w[4], number);
                if hand {
                    mismatch(want.as_slice(), hand::paged_data(&sizes, number(w[2]), number(w[3])).as_slice())
                } else {
                    mismatch(want.as_slice(), sol::paged_data(&sol_sizes(&sizes), number(w[2]), number(w[3])).as_slice())
                }
            }
            "progress_ms" => mismatch(number(w[1]), lane!(hand, progress_ms())),
            "ai_inline_list_bytes" => mismatch(number(w[1]), lane!(hand, ai_inline_list_bytes())),
            "ai_single_item_bytes" => mismatch(number(w[1]), lane!(hand, ai_single_item_bytes())),
            "ai_page_max_items" => mismatch(number(w[1]), lane!(hand, ai_page_max_items())),
            "candidate_ttl_ms" => mismatch(number(w[1]), lane!(hand, candidate_ttl_ms())),
            "ai_folder_head_bytes" => mismatch(number(w[1]), lane!(hand, ai_folder_head_bytes())),
            "screen_command_data_max_bytes" => mismatch(number(w[1]), lane!(hand, screen_command_data_max_bytes())),
            "ai_result_bytes" => mismatch(number(w[1]), lane!(hand, ai_result_bytes())),
            "safe_offset" => mismatch(number(w[3]), lane!(hand, safe_offset(w[1] == "1", number(w[2])))),
            "fit_page" => {
                let sizes = list(w[1], number);
                let want: Vec<i64> = list(w[6], number);
                if hand {
                    mismatch(want.as_slice(), hand::fit_page(&sizes, number(w[2]), number(w[3]), w[4] == "1", number(w[5])).as_slice())
                } else {
                    mismatch(want.as_slice(), sol::fit_page(&sol_sizes(&sizes), number(w[2]), number(w[3]), w[4] == "1", number(w[5])).as_slice())
                }
            }
            "fits_inline" => {
                let sizes = list(w[1], number);
                let got = if hand { hand::fits_inline(&sizes) } else { sol::fits_inline(&sol_sizes(&sizes)) };
                mismatch(w[2] == "1", got)
            }
            "default_path_kept" => mismatch(w[3] == "1", lane!(hand, default_path_kept(&text(w[1]), &text(w[2])))),
            "folder_paths_kept" => mismatch(w[2] == "1", lane!(hand, folder_paths_kept(number(w[1])))),
            "preview_keep" => {
                let sizes = list(w[3], number);
                let (present, inline) = (w[1] == "1", w[2] == "1");
                let got = if hand { hand::preview_keep(present, inline, &sizes) }
                    else { sol::preview_keep(present, inline, &sol_sizes(&sizes)) };
                mismatch(number(w[4]), got)
            }
            "preview_side" => mismatch(w[5] == "1", lane!(hand, preview_side(number(w[1]), number(w[2]), number(w[3]), number(w[4])))),
            "preview_continue" => mismatch(w[3] == "1", lane!(hand, preview_continue(w[1] == "1", number(w[2])))),
            "peer_check" => mismatch(number(w[6]), lane!(hand, peer_check(w[1] == "1", &list(w[2], text), number(w[3]), w[4] == "1", w[5] == "1"))),
            "error_code" => mismatch(number(w[5]), lane!(hand, error_code(&text(w[1]), &text(w[2]), &text(w[3]), &text(w[4])))),
            "progress_action" => mismatch(number(w[5]), lane!(hand, progress_action(w[1] == "1", number(w[2]), number(w[3]), w[4] == "1"))),
            entry => panic!("unknown entry {entry}"),
        };
        if let Some(diff) = diff {
            failures += 1;
            if failures <= 4 {
                println!("case {count} ({}): {diff}", w[0]);
            }
        }
    }
    println!("{count} cases, {failures} mismatches");
    failures == 0
}

fn measure<T>(iterations: usize, mut action: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..iterations { black_box(action()); }
    start.elapsed().as_secs_f64() * 1e9 / iterations as f64
}

fn smoke(rounds: usize, cell: &str, iterations: usize, mut action: impl FnMut(bool) -> f64) {
    for round in 0..rounds {
        let mut elapsed = [0.0; 2];
        for order in 0..2 {
            let side = (round + order) % 2;
            elapsed[side] = action(side == 0);
        }
        println!("smoke {cell} round {} ({iterations} calls): hand {:.0} ns, Pruv {:.0} ns",
            round + 1, elapsed[0], elapsed[1]);
    }
}

fn perf(rounds: usize) {
    let sizes = vec![1; 10_000];
    let medium = vec![3; 74];
    let pruv_sizes = sol_sizes(&sizes);
    let pruv_medium = sol_sizes(&medium);
    let text = "a".repeat(1024 * 1024);
    let max = text.len() as i64;
    // The paging budget fits 1,500 two-byte costs, followed by one failed check.
    smoke(rounds, "paged_data L (1,501 examined / 10,000)", 500,
        |hand| if hand { measure(500, || hand::paged_data(black_box(&sizes), black_box(0), black_box(0))) }
        else { measure(500, || sol::paged_data(black_box(&pruv_sizes), black_box(0), black_box(0))) });
    smoke(rounds, "fit_page L (1,000 examined / 10,000)", 500,
        |hand| if hand { measure(500, || hand::fit_page(black_box(&sizes), black_box(0), black_box(0), black_box(true), black_box(3802))) }
        else { measure(500, || sol::fit_page(black_box(&pruv_sizes), black_box(0), black_box(0), black_box(true), black_box(3802))) });
    smoke(rounds, "shown L (1 MiB)", 25,
        |hand| if hand { measure(25, || hand::shown(black_box(&text), black_box(max))) }
        else { measure(25, || sol::shown(black_box(&text), black_box(max))) });
    smoke(rounds, "fits_inline M (74 examined)", 5_000,
        |hand| if hand { measure(5_000, || hand::fits_inline(black_box(&medium))) }
        else { measure(5_000, || sol::fits_inline(black_box(&pruv_medium))) });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "perf" { perf(number(&args[2])); }
    else if !cases(args[1] == "hand", &args[2]) { std::process::exit(1); }
}
