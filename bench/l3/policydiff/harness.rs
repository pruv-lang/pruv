#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { allocated(layout.size()); }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, layout, size);
        if !ptr.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn decode(token: &str) -> String {
    let digits = token.strip_prefix('x').unwrap();
    assert_eq!(digits.len() % 2, 0);
    String::from_utf8((0..digits.len()).step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap())
        .collect()).unwrap()
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut token = String::from("x");
    for byte in text.bytes() {
        write!(token, "{byte:02x}").unwrap();
    }
    token
}

use port as output_types;

macro_rules! input_enum {
    ($name:ident, $ty:ident, {$($key:literal => $variant:ident),+ $(,)?}) => {
        fn $name(key: &str) -> (hand::$ty, port::$ty) {
            match key {
                $($key => (hand::$ty::$variant, port::$ty::$variant),)+
                _ => panic!("unknown {}: {key}", stringify!($ty)),
            }
        }
    };
}
input_enum!(layer, Layer, {"global" => Global, "project" => Project, "session" => Session});
input_enum!(engine, EngineId, {
    "codex" => Codex,
    "claude" => Claude,
    "grok" => Grok,
    "agy" => Agy,
    "opencode" => Opencode,
    "kiro" => Kiro,
    "qwen" => Qwen,
    "gemini" => Gemini,
    "copilot" => Copilot,
    "cursor" => Cursor,
    "none" => Retired,
});

macro_rules! account_output {
    ($name:ident, $module:ident, $ty:ident, $text:ident,
     [$($unit:ident),+], [$($payload:ident),+]) => {
        fn $name(value: $module::$ty) -> String {
            match value {
                $($module::$ty::$unit => stringify!($unit).to_owned(),)+
                $($module::$ty::$payload(name) => format!("{}:{}", stringify!($payload), encode(&$text(name))),)+
            }
        }
    };
}
fn identity(value: String) -> String { value }
account_output!(hand_account, hand, AccountRef, identity, [Default], [Named]);
account_output!(port_account, output_types, AccountRef, identity, [Default], [Named]);
account_output!(hand_kind, hand, EmptyAccountKind, identity, [Auto], [Rep]);
account_output!(port_kind, output_types, EmptyAccountKind, identity, [Auto], [Rep]);

macro_rules! diff_output {
    ($name:ident, $m:ident) => {
        fn $name(diff: $m::Diff) -> String {
            let roles: Vec<&str> = diff.roles.iter().map(|id| match id {
                $m::RoleId::Research => "Research",
                $m::RoleId::Design => "Design",
                $m::RoleId::Implement => "Implement",
                $m::RoleId::Verify => "Verify",
                $m::RoleId::Review => "Review",
                $m::RoleId::Chores => "Chores",
                $m::RoleId::Debate => "Debate",
                $m::RoleId::Docs => "Docs",
                $m::RoleId::Translate => "Translate",
            }).collect();
            let rules: Vec<&str> = diff.rules.iter().map(|key| match key {
                $m::RuleKey::Frequency => "Frequency",
                $m::RuleKey::ReviewRounds => "ReviewRounds",
                $m::RuleKey::AllowWrite => "AllowWrite",
                $m::RuleKey::MainApplies => "MainApplies",
                $m::RuleKey::AllowedTargets => "AllowedTargets",
                $m::RuleKey::Notes => "Notes",
                $m::RuleKey::DelegationAccounts => "DelegationAccounts",
                $m::RuleKey::StartFallback => "StartFallback",
            }).collect();
            format!("{}:{}:{}", diff.count, roles.join(","), rules.join(","))
        }
    };
}
diff_output!(hand_diff, hand);
diff_output!(port_diff, output_types);

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap();
        let (hand, port) = match kind {
            "inherited_account" => {
                let rep = decode(fields.next().unwrap());
                let (h, p) = layer(fields.next().unwrap());
                let present = fields.next().unwrap().parse().unwrap();
                let run_as = fields.next().unwrap().parse().unwrap();
                let matches = fields.next().unwrap().parse().unwrap();
                let account = decode(fields.next().unwrap());
                (
                    hand_account(hand::inherited_account(&rep, h, present, run_as, matches, &account)),
                    port_account(port::inherited_account(&rep, p, present, run_as, matches, &account)),
                )
            }
            "empty_account_kind" => {
                let rep = decode(fields.next().unwrap());
                (hand_kind(hand::empty_account_kind(&rep)), port_kind(port::empty_account_kind(&rep)))
            }
            "target_text" => {
                let (h, p) = engine(fields.next().unwrap());
                let model = decode(fields.next().unwrap());
                let effort = decode(fields.next().unwrap());
                let speed = decode(fields.next().unwrap());
                (
                    encode(&hand::target_text(h, &model, &effort, &speed)),
                    encode(port::target_text(p, &model, &effort, &speed).as_str()),
                )
            }
            "policy_diff" => {
                let mut take = |size| (0..size).map(|_| decode(fields.next().unwrap())).collect::<Vec<String>>();
                let (a, b, c, d) = (take(9), take(9), take(8), take(8));
                (hand_diff(hand::policy_diff(&a, &b, &c, &d)), port_diff(port::policy_diff(&a, &b, &c, &d)))
            }
            _ => panic!("unknown case {kind}"),
        };
        assert!(fields.next().is_none());
        writeln!(out, "{hand}|{port}").unwrap();
    }
}

fn measure(work: impl FnOnce()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    ALLOCS.store(0, Relaxed);
    let start = Instant::now();
    work();
    let elapsed = start.elapsed().as_nanos();
    let calls = ALLOCS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{elapsed} {calls} {peak}");
}

fn perf(lane: &str, cell: &str) {
    match (lane, cell) {
        ("hand", "target_text") | ("pruv", "target_text") => {
            let model = "m".repeat(1_000_000);
            measure(|| for _ in 0..100 {
                if lane == "hand" {
                    black_box(hand::target_text(hand::EngineId::Codex, black_box(&model), "high", "Fast"));
                } else {
                    black_box(port::target_text(port::EngineId::Codex, black_box(&model), "high", "Fast"));
                }
            });
        }
        ("hand", "policy_diff") | ("pruv", "policy_diff") => {
            // canonical strings are prepared on the host
            let (before, after) = (vec!["{}".to_owned(); 9], vec![r#"{"use":"delegate"}"#.to_owned(); 9]);
            let (old, new) = (vec!["{}".to_owned(); 8], vec!["true".to_owned(); 8]);
            measure(|| for _ in 0..100_000 {
                if lane == "hand" {
                    black_box(hand::policy_diff(black_box(&before), black_box(&after), black_box(&old), black_box(&new)));
                } else {
                    black_box(port::policy_diff(black_box(&before), black_box(&after), black_box(&old), black_box(&new)));
                }
            });
        }
        ("hand", "inherited_account") | ("pruv", "inherited_account") => {
            measure(|| for _ in 0..1_000_000 {
                if lane == "hand" {
                    black_box(hand::inherited_account("", hand::Layer::Session, true, false, true, black_box("chat")));
                } else {
                    black_box(port::inherited_account("", port::Layer::Session, true, false, true, black_box("chat")));
                }
            });
        }
        _ => panic!("unknown cell {lane}/{cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => cases(),
        [_, mode, lane, cell] if mode == "perf" => perf(lane, cell),
        _ => panic!("expected perf <hand|pruv> <cell>"),
    }
}
