#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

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

fn hexed(names: &[String]) -> String {
    if names.is_empty() { return "-".into(); }
    let words: Vec<String> = names.iter().map(|n| n.bytes().map(|b| format!("{b:02x}")).collect()).collect();
    words.join(",")
}

macro_rules! packed {
    ($pack:expr) => {
        match $pack {
            None => "-".to_string(),
            Some(p) => format!("{}:{}:{}", p.count, u8::from(p.more), hexed(&p.names)),
        }
    };
}

macro_rules! states {
    ($module:ident, $words:expr) => {
        $words.iter().map(|w| match w.as_str() {
            "reads" => $module::ExtState::Reads,
            "off" => $module::ExtState::Off,
            "unknown" => $module::ExtState::Unknown,
            "unread" => $module::ExtState::Unread,
            other => panic!("unknown state {other}"),
        }).collect::<Vec<$module::ExtState>>()
    };
}

macro_rules! verdict_name {
    ($module:ident, $verdict:expr) => {
        match $verdict {
            $module::Verdict::Used => "used",
            $module::Verdict::Only => "only",
            $module::Verdict::Off => "off",
            $module::Verdict::Unknown => "unknown",
            $module::Verdict::Unread => "unread",
        }
    };
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "codex_ext_facts" => {
                let f = $module::codex_ext_facts(&input.text());
                format!("{}{}{} {} {}", u8::from(f.skills_config), u8::from(f.agents_off), u8::from(f.hooks_off),
                        f.hooks.count, plain(&f.hooks.events))
            }
            "codex_ext_count" => $module::codex_ext_count(&input.text()).to_string(),
            "pack_names" => {
                let found = input.texts();
                packed!($module::pack_names(&found))
            }
            "pack_hooks" => {
                let (count, events) = (input.number(), input.texts());
                packed!($module::pack_hooks(count, &events))
            }
            "verdict_of" => {
                let states = states!($module, input.texts());
                verdict_name!($module, $module::verdict_of(&states)).to_string()
            }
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
    // memory of one pass: allocation count and peak heap above the starting level
    let memory = |run: &dyn Fn() -> i64| {
        let (allocs, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
        PEAK.store(live, Ordering::Relaxed);
        std::hint::black_box(run());
        (ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live)
    };
    let (hand_mem, pruv_mem) = (memory(&hand), memory(&pruv));
    println!("{name}: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x; allocs/pass {} vs {}, peak heap {} vs {} B",
             pruv_ns / hand_ns, hand_mem.0, pruv_mem.0, hand_mem.1, pruv_mem.1);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::hint::black_box;
    let mut state: u64 = 0x9E3779B97F4A7C15;
    let mut next = move || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; state };
    // L: a 4,000-block config (about 0.5 MB): handler tables, inline groups, strings, comments.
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
    // M: 64 configs of about 40 lines with 12 distinct events each.
    let configs: Vec<String> = (0..64).map(|c| {
        let mut text = String::new();
        for k in 0..10 {
            let name = format!("{}{}", events[(next() % 6) as usize], ["", "A", "Bz", "q"][(next() % 4) as usize]);
            text.push_str(&format!("[[hooks.{name}]]\nmatcher = \"m{c}\"\n[[hooks.{name}.hooks]]\ncommand = \"c{k}\"\n"));
        }
        text
    }).collect();
    let picks: Vec<[u64; 4]> = (0..100_000).map(|_| [next() % 3, next() % 3, next() % 3, next() % 3]).collect();
    let words: Vec<Vec<String>> = picks.iter().map(|p| {
        let mut list = Vec::new();
        for (k, name) in ["reads", "off", "unknown", "unread"].iter().enumerate() {
            for _ in 0..p[k] { list.push(name.to_string()); }
        }
        list
    }).collect();
    let hand_states: Vec<Vec<hand::ExtState>> = words.iter().map(|w| states!(hand, w)).collect();
    let sol_states: Vec<Vec<sol::ExtState>> = words.iter().map(|w| states!(sol, w)).collect();
    macro_rules! full {
        ($m:ident) => {{
            let f = $m::codex_ext_facts(black_box(&big));
            f.hooks.count as i64 + f.hooks.events.len() as i64
        }};
    }
    macro_rules! counts {
        ($m:ident) => { $m::codex_ext_count(black_box(&big)) as i64 };
    }
    macro_rules! eventsets {
        ($m:ident) => {
            black_box(&configs).iter().map(|text| {
                let f = $m::codex_ext_facts(text);
                f.hooks.events.len() as i64 + f.hooks.events[0].len() as i64
            }).sum()
        };
    }
    macro_rules! verdicts {
        ($m:ident, $lists:expr) => {
            black_box(&$lists).iter().map(|s| verdict_name!($m, $m::verdict_of(s)).len() as i64).sum()
        };
    }
    measure_cell("codex_ext_facts L", rounds, 1, || full!(hand), || full!(sol));
    measure_cell("codex_ext_count L", rounds, 1, || counts!(hand), || counts!(sol));
    measure_cell("codex_ext_facts M", rounds, configs.len(), || eventsets!(hand), || eventsets!(sol));
    measure_cell("verdict_of tiny", rounds, hand_states.len(), || verdicts!(hand, hand_states), || verdicts!(sol, sol_states));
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
