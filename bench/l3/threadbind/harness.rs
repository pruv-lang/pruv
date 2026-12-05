#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::{env, fmt::Display, fs, hint::black_box, str::SplitWhitespace, time::Instant};

trait Output {
    fn values(&self) -> &[i64];
}

impl Output for Vec<i64> {
    fn values(&self) -> &[i64] { self }
}

@OUTIMPL@

fn show(out: impl Output) -> String {
    let values = out.values().iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    format!("[{values}]")
}

fn word<'a>(words: &mut SplitWhitespace<'a>) -> &'a str {
    words.next().unwrap()
}

fn num(words: &mut SplitWhitespace<'_>) -> i64 {
    word(words).parse().unwrap()
}

fn flag(words: &mut SplitWhitespace<'_>) -> bool {
    match word(words) {
        "0" => false,
        "1" => true,
        other => panic!("invalid flag {other}"),
    }
}

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! evaluate {
    ($m:ident, $tag:expr, $words:expr) => {{
        let words = &mut $words;
        match $tag {
            "limit" => $m::external_forks_limit().to_string(),
            "bind" => $m::bind_verdict(flag(words), flag(words), &decode(word(words)),
                &decode(word(words)), flag(words), flag(words), flag(words)).to_string(),
            "fork" => {
                let new_id = decode(word(words));
                let forks: Vec<String> = words.by_ref().map(decode).collect();
                show($m::fork_keep(&forks, &new_id))
            }
            "input" => $m::thread_input_flags(flag(words), flag(words)).to_string(),
            "compact" => $m::compact_gate(flag(words), flag(words)).to_string(),
            "strip" => $m::without_usage_total(num(words)).to_string(),
            "base" => $m::cost_base(flag(words), flag(words), flag(words)).to_string(),
            "cost" => $m::cost_write(num(words), flag(words)).to_string(),
            "usage" => {
                let base = num(words);
                let now: [i64; 4] = std::array::from_fn(|_| num(words));
                let prev: [i64; 4] = std::array::from_fn(|_| num(words));
                show($m::usage_delta(base, &now, &prev))
            }
            "write" => $m::write_back(flag(words), &decode(word(words)),
                &decode(word(words)), flag(words)).to_string(),
            "reason" => show($m::handoff_reason(flag(words), num(words), num(words))),
            "last" => {
                let n = usize::try_from(num(words)).unwrap();
                let [execution, pending, app_exit]: [Vec<bool>; 3] =
                    std::array::from_fn(|_| (0..n).map(|_| flag(words)).collect());
                $m::last_sent(&execution, &pending, &app_exit).to_string()
            }
            "summarizes" => $m::summarizes_thread(num(words)).to_string(),
            "plan" => $m::plan_choice(num(words), num(words), flag(words), flag(words),
                flag(words), flag(words)).to_string(),
            _ => panic!("unknown case tag {}", $tag),
        }
    }};
}

fn cases(path: &str) {
    for row in fs::read_to_string(path).unwrap().lines() {
        let mut words = row.split_whitespace();
        let tag = word(&mut words);
        let mut generated_words = words.clone();
        let hand = evaluate!(hand, tag, words);
        let generated = evaluate!(sol, tag, generated_words);
        assert_eq!(words.next(), None);
        assert_eq!(generated_words.next(), None);
        println!("{hand}\t{generated}");
    }
}

fn time<T>(calls: usize, mut call: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(call());
    }
    start.elapsed().as_secs_f64() * 1e9 / calls as f64
}

fn rounds(label: impl Display, count: usize, hand: impl Fn() -> f64, pruv: impl Fn() -> f64) {
    for round in 0..count {
        let (a, b) = if round % 2 == 0 {
            (hand(), pruv())
        } else {
            let b = pruv();
            (hand(), b)
        };
        let order = if round % 2 == 0 { "hand first" } else { "Pruv first" };
        println!("{label} round {} ({order}): hand {a:.1} ns/call, Pruv {b:.1} ns/call, {:.3}x",
            round + 1, b / a);
    }
}

fn perf(count: usize) {
    let now = [200, 17, 41, 1];
    let prev = [198, 13, 30, 0];
    let hand_usage = || hand::usage_delta(black_box(2), black_box(&now), black_box(&prev));
    let pruv_usage = || sol::usage_delta(black_box(2), black_box(&now), black_box(&prev));
    assert_eq!(hand_usage().values(), pruv_usage().values());
    rounds("usage_delta M", count,
        || time(1_000_000, hand_usage), || time(1_000_000, pruv_usage));

    let mut execution = vec![false; 100_000];
    execution[1] = true;
    let pending = vec![false; execution.len()];
    let app_exit = vec![false; execution.len()];
    let hand_last = || hand::last_sent(black_box(&execution), black_box(&pending), black_box(&app_exit));
    let pruv_last = || sol::last_sent(black_box(&execution), black_box(&pending), black_box(&app_exit));
    assert_eq!(hand_last(), pruv_last());
    rounds("last_sent L", count, || time(1_000, hand_last), || time(1_000, pruv_last));

    let forks: Vec<_> = (0..20).map(|i| format!("fork:{i}")).collect();
    let hand_fork = || hand::fork_keep(black_box(&forks), black_box("fork:5"));
    let pruv_fork = || sol::fork_keep(black_box(&forks), black_box("fork:5"));
    assert_eq!(hand_fork().values(), pruv_fork().values());
    rounds("fork_keep M", count, || time(100_000, hand_fork), || time(100_000, pruv_fork));
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
