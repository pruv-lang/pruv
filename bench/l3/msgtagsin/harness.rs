// Test harness of bench/l3/msgtagsin (Lair dc75b4738): turns the judge's wire into the typed arguments of
// hand/msgtagsin.rs and the generated Pruv module (same types on rs/rust and rs/llvm) and runs the perf smoke.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs, hint::black_box, time::Instant};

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
static COUNTER: Counting = Counting;

#[path = "hand/msgtagsin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

fn number(words: &mut std::str::SplitWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn string(words: &mut std::str::SplitWhitespace<'_>) -> String {
    let field = words.next().unwrap();
    if field == "-" { return String::new(); }
    let bytes = (0..field.len()).step_by(2)
        .map(|i| u8::from_str_radix(&field[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

// The wire is today's: kind object a..f facts[6], then the list of multi-stage-add / multi-send / settings-set.
// Fact codes: 0 absent, 1 string, 2 null, 3 true, 4 false, 5 colour normalized by the host (Lair's
// normalizeConversationColor), 6 absolute path, 7 safe integer, 8 other. Codes exist only here.
fn is_text(fact: i64) -> bool { fact == 1 || fact == 5 || fact == 6 }

macro_rules! cases {
    ($module:ident, $input:expr) => {{
        use $module::{BudgetSize, ColorField, FlagField, ModelEntry, PathItem, SizeField, Target, TextField};
        use $module::{BrowserFail, ModelsFail, MultiFail, PathsFail, SummaryFail, TagFail, TargetsFail};
        let text = |s: &str, fact: i64| match fact {
            0 => TextField::Absent,
            2 => TextField::Null,
            f if is_text(f) => TextField::Text(s.to_owned()),
            _ => TextField::Other,
        };
        let some = |s: &str, fact: i64| if is_text(fact) { Some(s.to_owned()) } else { None };
        let flag = |fact: i64| match fact { 0 => FlagField::Absent, 3 => FlagField::True, 4 => FlagField::False, _ => FlagField::Other };
        let color = |fact: i64| match fact { 0 => ColorField::Absent, 5 => ColorField::Normalized, _ => ColorField::Other };
        let paths_code = |f: PathsFail| match f { PathsFail::Array => 5, PathsFail::Count => 6, PathsFail::Item => 7 };
        let targets_code = |f: TargetsFail| match f {
            TargetsFail::Array => 8, TargetsFail::Count => 9, TargetsFail::Object => 10, TargetsFail::SessionId => 11,
            TargetsFail::RequestId => 12, TargetsFail::BudgetSize => 13, TargetsFail::Terminal => 14,
            TargetsFail::DuplicateSession => 15, TargetsFail::DuplicateRequest => 16,
        };
        let multi = |r: Result<(), MultiFail>| match r {
            Ok(()) => 0,
            Err(MultiFail::Object) => 1, Err(MultiFail::StageId) => 2, Err(MultiFail::AttachmentId) => 3,
            Err(MultiFail::Text) => 4, Err(MultiFail::Paths(f)) => paths_code(f), Err(MultiFail::Targets(f)) => targets_code(f),
        };
        let tag = |r: Result<(), TagFail>| match r {
            Ok(()) => 0,
            Err(TagFail::Object) => 1, Err(TagFail::NameType) => 17, Err(TagFail::Color) => 18, Err(TagFail::SessionId) => 19,
            Err(TagFail::NameContent) => 20, Err(TagFail::TagId) => 21, Err(TagFail::NothingToChange) => 22,
        };
        let summary = |r: Result<(), SummaryFail>| match r {
            Ok(()) => 0,
            Err(SummaryFail::Object) => 1, Err(SummaryFail::SessionId) => 19, Err(SummaryFail::TurnId) => 23,
            Err(SummaryFail::Scope) => 24, Err(SummaryFail::TextType) => 25, Err(SummaryFail::Refresh) => 26,
            Err(SummaryFail::SelectionText) => 27, Err(SummaryFail::ReplyText) => 28, Err(SummaryFail::Id) => 29,
            Err(SummaryFail::Models(ModelsFail::Object)) => 30, Err(SummaryFail::Models(ModelsFail::Engine)) => 31,
            Err(SummaryFail::Models(ModelsFail::Model)) => 32,
        };
        let browser = |r: Result<(), BrowserFail>| match r {
            Ok(()) => 0,
            Err(BrowserFail::Object) => 1, Err(BrowserFail::Folder) => 33, Err(BrowserFail::Origin) => 34,
            Err(BrowserFail::Scope) => 35, Err(BrowserFail::SessionId) => 36, Err(BrowserFail::TurnId) => 37,
            Err(BrowserFail::AttemptId) => 38, Err(BrowserFail::Risk) => 39, Err(BrowserFail::Unsupported) => 44,
        };
        for line in $input.lines() {
            let mut words = line.split_whitespace();
            let kind = number(&mut words);
            let object = number(&mut words) == 1;
            let [a, b, c, d, e, f]: [String; 6] = std::array::from_fn(|_| string(&mut words));
            let t: [i64; 6] = std::array::from_fn(|_| number(&mut words));
            let (mut paths, mut targets, mut models) = (Vec::new(), Vec::new(), Vec::new());
            let mut list = false;
            if kind == 1 || kind == 4 || kind == 14 {
                list = number(&mut words) == 1;
                for _ in 0..number(&mut words) {
                    if kind == 1 {
                        let value = string(&mut words);
                        let fact = number(&mut words);
                        paths.push(PathItem { value: some(&value, fact), absolute: fact == 6 });
                    } else if kind == 4 {
                        let (session, request, budget) = (string(&mut words), string(&mut words), string(&mut words));
                        let [item, session_fact, request_fact, budget_fact, value, terminal]: [i64; 6] =
                            std::array::from_fn(|_| number(&mut words));
                        let budget = match (budget_fact, value) {
                            (0, _) => SizeField::Absent,
                            (7, 1) => SizeField::Size(BudgetSize::One),
                            (7, 2) => SizeField::Size(BudgetSize::Two),
                            (7, 4) => SizeField::Size(BudgetSize::Four),
                            (7, 8) => SizeField::Size(BudgetSize::Eight),
                            (1, _) if budget == "unlimited" => SizeField::Size(BudgetSize::Unlimited),
                            _ => SizeField::Other,
                        };
                        targets.push(Target { object: item == 1, session: some(&session, session_fact),
                            request: some(&request, request_fact), budget, terminal: flag(terminal) });
                    } else {
                        let engine = string(&mut words);
                        let model = string(&mut words);
                        let fact = number(&mut words);
                        models.push(ModelEntry { engine, model: some(&model, fact) });
                    }
                }
            }
            assert!(words.next().is_none());
            let code = match kind {
                0 => if !object { 1 } else { browser($module::browser_origins(true, None, &None, false, &None, None, &None, &None, &None, None)) },
                1 => multi($module::multi_stage_add(object, &some(&a, t[0]), list, &paths)),
                2 => multi($module::multi_stage_remove(object, &some(&a, t[0]), &some(&b, t[1]))),
                3 => multi($module::multi_stage_clear(object, &some(&a, t[0]))),
                4 => multi($module::multi_send(object, &text(&a, t[0]), &text(&b, t[1]), list, &targets)),
                5 => tag($module::create_tag(object, &text(&a, t[0]), color(t[1]), &text(&c, t[2]))),
                6 => tag($module::update_tag(object, &some(&a, t[0]), &text(&b, t[1]), color(t[2]))),
                7 => tag($module::delete_tag(object, &some(&a, t[0]))),
                8 => tag($module::set_session_tag(object, &some(&a, t[0]), &text(&b, t[1]))),
                9 => summary($module::reply_summary_list(object, &some(&a, t[0]))),
                10 => summary($module::reply_summary_get(object, &some(&a, t[0]), &some(&b, t[1]))),
                11 => summary($module::reply_summary_run(object, &some(&a, t[0]), &text(&b, t[1]), &text(&c, t[2]),
                    &text(&d, t[3]), flag(t[4]))),
                12 => summary($module::reply_summary_delete(object, &some(&a, t[0]), &some(&b, t[1]), &some(&c, t[2]))),
                // reply-summary-settings reads nothing: Lair answers it for any request.
                13 => 0,
                14 => summary($module::reply_summary_settings_set(object, list, &models)),
                15..=21 => {
                    let name = ["allow-blocked", "risk-modes", "set-risk-mode", "list", "remove", "remove-grant", "set-all"]
                        [kind as usize - 15];
                    // Slot 1 is the origin (allow-blocked, remove, remove-grant); slot 2 the scope or the risk.
                    let scope = if kind == 15 && is_text(t[2]) { $module::allow_scope_of(&c) } else { None };
                    let risk = if kind == 20 && is_text(t[2]) { $module::risk_of(&c) } else { None };
                    browser($module::browser_origins(object, $module::action_of(name), &some(&a, t[0]), t[0] == 6,
                        &some(&b, t[1]), scope, &some(&d, t[3]), &some(&e, t[4]), &some(&f, t[5]), risk))
                }
                _ => panic!("unknown kind"),
            };
            print!("{code} ");
            if code == 0 && (kind == 5 || (kind == 6 && t[1] == 1)) {
                let source = if kind == 5 { &a } else { &b };
                match $module::tag_name_clean(source) {
                    $module::TagName::Clean(start, end) => for byte in source[start..end].bytes() { print!("{byte:02x}"); },
                    $module::TagName::Rejected => panic!("accepted name was rejected"),
                }
                println!();
            } else {
                println!("-");
            }
        }
    }};
}

fn time<T>(iterations: usize, mut call: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..iterations { black_box(call()); }
    start.elapsed().as_secs_f64() * 1e9 / iterations as f64
}

macro_rules! smoke_cell {
    ($rounds:expr, $name:expr, $iterations:expr, $hand:expr, $pruv:expr) => {{
        let mut max_ratio: f64 = 0.0;
        for round in 0..$rounds {
            let (hand_ns, pruv_ns) = if round % 2 == 0 {
                (time($iterations, $hand), time($iterations, $pruv))
            } else {
                let pruv_ns = time($iterations, $pruv);
                (time($iterations, $hand), pruv_ns)
            };
            let ratio = pruv_ns / hand_ns;
            max_ratio = max_ratio.max(ratio);
            println!("{} round {}: {:.2} ns hand, {:.2} ns Pruv, {:.3}x", $name, round + 1, hand_ns, pruv_ns, ratio);
        }
        println!("{} max {:.3}x", $name, max_ratio);
    }};
}

macro_rules! cell_calls {
    ($module:ident) => {{
        use $module::{BudgetSize, FlagField, ModelEntry, SizeField, Target};
        let targets = |n: usize| (0..n).map(|i| Target {
            object: true,
            session: Some(format!("abcdef00-1234-abcd-5678-{i:012x}")),
            request: Some(format!("abcdef00-1234-abcd-5678-{:012x}", i + 100)),
            budget: SizeField::Size(BudgetSize::Unlimited),
            terminal: FlagField::Absent,
        }).collect::<Vec<_>>();
        let engines = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini"];
        let models: Vec<_> = engines.iter().map(|e| ModelEntry { engine: e.to_string(), model: Some("vendor/model-name:5[1m]".to_owned()) }).collect();
        (targets(8), targets(16), models)
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let origin = format!("HtTpS://{}", "😀".repeat(146));
    let name = format!("　{}  ", "한a".repeat(12));
    let tiny = Some("abcdef00-1234-abcd-5678-0123456789ab".to_owned());
    let (hm, hl, hmodels) = cell_calls!(hand);
    let (pm, pl, pmodels) = cell_calls!(pruv);
    assert!(hand::targets_check(true, &hm).is_ok() && pruv::targets_check(true, &pm).is_ok());
    assert!(hand::targets_check(true, &hl).is_ok() && pruv::targets_check(true, &pl).is_ok());
    assert!(hand::models_check(true, &hmodels).is_ok() && pruv::models_check(true, &pmodels).is_ok());
    assert!(hand::origin_ok(&origin) == pruv::origin_ok(&origin));
    assert!(hand::multi_stage_clear(true, &tiny).is_ok() && pruv::multi_stage_clear(true, &tiny).is_ok());
    smoke_cell!(rounds, "origin_ok L", 50_000,
        || hand::origin_ok(black_box(&origin)), || pruv::origin_ok(black_box(&origin)));
    smoke_cell!(rounds, "targets M", 50_000,
        || hand::targets_check(black_box(true), black_box(&hm)).is_ok(),
        || pruv::targets_check(black_box(true), black_box(&pm)).is_ok());
    smoke_cell!(rounds, "targets L", 20_000,
        || hand::targets_check(black_box(true), black_box(&hl)).is_ok(),
        || pruv::targets_check(black_box(true), black_box(&pl)).is_ok());
    smoke_cell!(rounds, "models M", 50_000,
        || hand::models_check(black_box(true), black_box(&hmodels)).is_ok(),
        || pruv::models_check(black_box(true), black_box(&pmodels)).is_ok());
    smoke_cell!(rounds, "tag_name_clean M", 100_000,
        || hand::tag_name_clean(black_box(&name)), || pruv::tag_name_clean(black_box(&name)));
    smoke_cell!(rounds, "tiny multi_stage_clear", 300_000,
        || hand::multi_stage_clear(black_box(true), black_box(&tiny)).is_ok(),
        || pruv::multi_stage_clear(black_box(true), black_box(&tiny)).is_ok());
}

// allocations and peak heap of 1000 calls of one cell on one lane, inputs built before the counters are reset
#[cfg(not(hand_only))]
fn memory(cell: &str, lane: &str) {
    let origin = format!("HtTpS://{}", "😀".repeat(146));
    let name = format!("　{}  ", "한a".repeat(12));
    let tiny = Some("abcdef00-1234-abcd-5678-0123456789ab".to_owned());
    macro_rules! go {
        ($module:ident) => {{
            let (m, l, models) = cell_calls!($module);
            ALLOCS.store(0, Ordering::Relaxed);
            let base = LIVE.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            for _ in 0..1000 {
                match cell {
                    "origin" => { black_box($module::origin_ok(black_box(&origin))); }
                    "targets_m" => { black_box($module::targets_check(true, black_box(&m)).is_ok()); }
                    "targets_l" => { black_box($module::targets_check(true, black_box(&l)).is_ok()); }
                    "models" => { black_box($module::models_check(true, black_box(&models)).is_ok()); }
                    "tag" => { black_box($module::tag_name_clean(black_box(&name))); }
                    "tiny" => { black_box($module::multi_stage_clear(true, black_box(&tiny)).is_ok()); }
                    _ => panic!("unknown cell"),
                }
            }
            println!("{cell} {lane}: {} allocs / 1000 calls, peak heap +{} bytes",
                ALLOCS.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed) - base);
        }};
    }
    if lane == "hand" { go!(hand) } else { go!(pruv) }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "hand" => cases!(hand, fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        #[cfg(not(hand_only))]
        "mem" => memory(&args[2], &args[3]),
        _ => panic!("unknown lane"),
    }
}
