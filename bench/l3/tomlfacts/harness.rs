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

    fn text(&mut self) -> String {
        decode(self.0.next().unwrap())
    }

    fn texts(&mut self) -> Vec<String> {
        let word = self.0.next().unwrap();
        if word == "-" { return Vec::new(); }
        word.split(',').map(decode).collect()
    }
}

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap().as_bytes();
    assert_eq!(hex.len() % 2, 0);
    let bytes = hex.chunks_exact(2).map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn plain(names: &[String]) -> String {
    if names.is_empty() { return "-".into(); }
    names.join(",")
}

fn packed(count: i64, more: bool, names: &[String]) -> String {
    if count == 0 { return "-".into(); }
    let hexed: Vec<String> = names.iter().map(|n| n.bytes().map(|b| format!("{b:02x}")).collect()).collect();
    format!("{}:{}:{}", count, i64::from(more), if hexed.is_empty() { "-".to_string() } else { hexed.join(",") })
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "toml_facts" => $module::toml_facts(&input.text()).to_string(),
            "toml_hooks_events" => plain(&$module::toml_hooks_events(&input.text())),
            "pack_names" => {
                let found = input.texts();
                packed($module::pack_names_count(&found), $module::pack_names_more(&found), &$module::pack_names_list(&found))
            }
            "pack_hooks" => {
                let (count, events) = (input.number(), input.texts());
                packed($module::pack_hooks_count(count), $module::pack_hooks_more(count), &$module::pack_hooks_names(&events))
            }
            "pack_verdict" => $module::pack_verdict(input.number(), input.number(), input.number(), input.number()).to_string(),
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
    // toml_hooks_count L: a 4,000-block config (about 0.5 MB): handler tables, inline groups, strings, comments.
    let events = ["PreToolUse", "PostToolUse", "Stop", "SessionStart", "Notification", "UserPromptSubmit"];
    let mut big = String::from("model = \"gpt-5\"\n[features]\nhooks = true\n[skills]\nconfig = []\n");
    for k in 0..4000 {
        let event = events[(next() % 6) as usize];
        match next() % 3 {
            0 => big.push_str(&format!("[[hooks.{event}]]\nmatcher = \"Bash # {k}\" # note\n[[hooks.{event}.hooks]]\ntype = \"command\"\ncommand = 'run {k} \"x\"'\ntimeout = 30\n")),
            1 => big.push_str(&format!("[[hooks.{event}]]\nhooks = [\n  {{ type = \"command\", command = \"a{k}\" }},\n  {{ type = \"command\", command = \"b{k}\" }},\n]\n")),
            _ => big.push_str(&format!("[other{k}]\nnote = \"\"\"\nmulti [[hooks.Fake]]\n\"\"\"\nvalue = {k}\n")),
        }
    }
    // toml_hooks_events M: 64 configs of about 40 lines with 12 distinct events each.
    let configs: Vec<String> = (0..64).map(|c| {
        let mut text = String::new();
        for k in 0..10 {
            let name = format!("{}{}", events[(next() % 6) as usize], ["", "A", "Bz", "q"][(next() % 4) as usize]);
            text.push_str(&format!("[[hooks.{name}]]\nmatcher = \"m{c}\"\n[[hooks.{name}.hooks]]\ncommand = \"c{k}\"\n"));
        }
        text
    }).collect();
    let states: Vec<[i64; 4]> = (0..100_000).map(|_| [(next() % 3) as i64, (next() % 3) as i64, (next() % 3) as i64, (next() % 3) as i64]).collect();
    macro_rules! counts {
        ($m:ident) => { $m::toml_hooks_count(black_box(&big)) };
    }
    macro_rules! eventsets {
        ($m:ident) => {
            black_box(&configs).iter().map(|text| { let e = $m::toml_hooks_events(text); e.len() as i64 + e[0].len() as i64 }).sum()
        };
    }
    macro_rules! verdicts {
        ($m:ident) => {
            black_box(&states).iter().map(|s| $m::pack_verdict(s[0], s[1], s[2], s[3])).sum()
        };
    }
    measure_cell("toml_hooks_count L", rounds, 1, || counts!(hand), || counts!(sol));
    measure_cell("toml_hooks_events M", rounds, configs.len(), || eventsets!(hand), || eventsets!(sol));
    measure_cell("pack_verdict tiny", rounds, states.len(), || verdicts!(hand), || verdicts!(sol));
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
