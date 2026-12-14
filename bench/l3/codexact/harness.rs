// `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` prints the two median times;
// `mem <cell> <hand|pruv>` prints the allocations and peak heap of one pass. run.py fills @HAND@ and @SOL@.
// The encoded line (numbers and hex text) lives only here: both ports take enums and records.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs, hint::black_box, time::Instant};

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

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

fn hex(text: &str) -> String {
    if text.is_empty() { return "~".into(); }
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

struct Words<'a>(std::str::SplitWhitespace<'a>);
impl Words<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn count(&mut self) -> usize { self.int() as usize }
    fn text(&mut self) -> String {
        let token = self.0.next().unwrap();
        if token == "~" { return String::new(); }
        let bytes = (0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i+2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn option(&mut self) -> Option<String> {
        let present = self.flag();
        let text = self.text();
        present.then_some(text)
    }
    fn strings(&mut self) -> Vec<String> {
        let count = self.int();
        (0..count).map(|_| self.text()).collect()
    }
}

macro_rules! lane {
    ($name:ident, $mapping:ident, $port:ident) => {
        mod $mapping {
            use super::$port::*;
            // The case file's numbers: 0 absent, then the states in declaration order.
            pub fn state(code: i64) -> Option<ActivityState> {
                use ActivityState::*;
                [None, Some(Starting), Some(Running), Some(Completed), Some(Failed), Some(Interrupted),
                    Some(Closed), Some(Unconfirmed), Some(Declined)][code as usize]
            }
            pub fn state_code(value: Option<ActivityState>) -> i64 {
                match value {
                    None => 0,
                    Some(ActivityState::Starting) => 1, Some(ActivityState::Running) => 2,
                    Some(ActivityState::Completed) => 3, Some(ActivityState::Failed) => 4,
                    Some(ActivityState::Interrupted) => 5, Some(ActivityState::Closed) => 6,
                    Some(ActivityState::Unconfirmed) => 7, Some(ActivityState::Declined) => 8,
                }
            }
            // What the host does with `text(action.type) ?? ''`.
            pub fn part(kind: Option<String>, command: Option<String>, path: Option<String>) -> CommandPart {
                let text = kind.unwrap_or_default();
                let kind = match text.as_str() {
                    "" => PartKind::Absent, "read" => PartKind::Read, "search" => PartKind::Search,
                    "listFiles" => PartKind::ListFiles, _ => PartKind::Other,
                };
                let other = if kind == PartKind::Other { text } else { String::new() };
                CommandPart { kind, other, command, path }
            }
        }
        fn $name(line: &str) -> String {
            use $port::*;
            use $mapping::*;
            let mut w = Words(line.split_whitespace());
            let mut parts: Vec<String> = Vec::new();
            macro_rules! num { ($x:expr) => { parts.push(($x as i64).to_string()) }; }
            macro_rules! txt { ($x:expr) => { parts.push(hex($x)) }; }
            let body_status = |value| match value { BodyStatus::Running => 2, BodyStatus::Completed => 3 };
            match w.0.next().unwrap() {
                "limits" => for n in [title_limit(), native_limit(), native_task_limit(), native_result_limit(),
                    native_error_limit(), detail_limit(), live_interval(), read_paths_max()] { num!(n); },
                "terminal" => num!(native_terminal(state(w.int()))),
                "scan" => {
                    let s = w.text();
                    let range = title_cut_range(&s);
                    let built = title(&s).as_str().to_string();
                    let mut sliced = s[range.start..range.end].to_string();
                    if range.cut { sliced.push('…'); }
                    assert_eq!(built, sliced);
                    let head = head_len(&s);
                    let tail = tail_start(&s);
                    txt!(&built);
                    txt!(&s[..head]);
                    txt!(&s[tail..]);
                    num!(head < s.len());
                    num!(tail > 0);
                    num!(text_entry_needs_detail(&s));
                }
                "tables" => {
                    let key = w.text();
                    num!(state_code(status(&key, w.flag())));
                    num!(match plan_mark(&key) { PlanMark::Blank => 0, PlanMark::Completed => 1, PlanMark::InProgress => 2 });
                }
                "accept" => num!(agent_accept(w.flag(), &w.text(), w.flag(), w.count())),
                "agent" => {
                    let has = w.flag();
                    let count = w.count();
                    let base = w.int();
                    let patch = w.int();
                    let force = w.flag();
                    num!(match agent_next(if has { state(base) } else { None }, count, state(patch), force) {
                        None => -1,
                        Some(step) => state_code(Some(step.state)) + 8 * step.reset as i64 + 16 * step.completed_at as i64
                            + 32 * step.drop_error as i64 + 64 * step.ended as i64,
                    });
                }
                "truncated" => num!(match result_truncated_patch(w.flag(), w.flag()) {
                    TruncatedPatch::Keep => 0, TruncatedPatch::Set => 1, TruncatedPatch::Delete => 2,
                }),
                "content" => {
                    let count = w.int();
                    let entries: Vec<ContentPart> = (0..count)
                        .map(|_| ContentPart { text: w.option(), kind: w.option() }).collect();
                    txt!(content_text(&entries).as_str());
                }
                "web" => {
                    let kind = w.text();
                    let action = w.text();
                    let value = w.text();
                    let first = w.text();
                    let url = w.text();
                    let pattern = w.text();
                    let failed = w.flag();
                    let n = w.int();
                    let mut urls = Vec::new();
                    let mut masks = Vec::new();
                    for _ in 0..n {
                        let result_url = w.text();
                        masks.push(match web_result_shape(&result_url, &w.text(), &w.text()) {
                            None => 0,
                            Some(shape) => 1 + 2 * shape.title as i64 + 4 * shape.snippet as i64,
                        });
                        urls.push(result_url);
                    }
                    let kind = web_kind(&kind, !value.is_empty());
                    num!(match kind { None => 0, Some(WebKind::Search) => 1, Some(WebKind::Open) => 2, Some(WebKind::Find) => 3 });
                    if web_has_event(kind, &url) {
                        let source = if matches!(kind, Some(WebKind::Search)) { web_query_source(&action, &value, &first) } else { None };
                        let (code, query): (i64, &str) = match source {
                            Some(QuerySource::Action) => (1, &action),
                            Some(QuerySource::Value) => (2, &value),
                            Some(QuerySource::FirstQuery) => (3, &first),
                            None => (0, if web_has_pattern(kind, &pattern) { &pattern } else { "" }),
                        };
                        let count = web_result_count(&urls);
                        num!(code);
                        num!(match web_status(failed, count, kind) {
                            WebStatus::Failed => 1, WebStatus::Ok => 2, WebStatus::Empty => 3, WebStatus::Unknown => 4,
                        });
                        txt!(&query[..web_cut(query)]);
                        num!(count);
                        for mask in masks { num!(mask); }
                    } else {
                        num!(0); num!(0); txt!(""); num!(0);
                        for _ in masks { num!(0); }
                    }
                }
                "message" => {
                    let id = w.text();
                    let phase = w.text();
                    let text = w.text();
                    let draft = w.text();
                    let done = w.flag();
                    let count = w.count();
                    let accepted = item_accept(&id);
                    let eligible = commentary_phase(&phase);
                    let body = if accepted && eligible { message_body(&text, &draft, done).as_str().to_string() } else { String::new() };
                    num!(accepted);
                    num!(eligible);
                    num!(match message_source(done, &text, &draft) { MessageSource::Text => 1, MessageSource::Draft => 2 });
                    txt!(&body[..head_len(&body)]);
                    num!(if body.is_empty() { 0 } else { body_status(item_body_status(done)) });
                    num!(accepted && eligible && draft_replace(done, &body, false, &draft, count));
                }
                "reasoning" => {
                    let done = w.flag();
                    let final_parts = w.strings();
                    let collected = w.strings();
                    let source = reasoning_source(done, final_parts.len());
                    let (code, chosen) = match source {
                        ReasoningSource::Final => (1, &final_parts),
                        ReasoningSource::Collected => (2, &collected),
                    };
                    let body = reasoning_body(chosen).as_str().to_string();
                    num!(code);
                    txt!(title(&body).as_str());
                    txt!(if text_entry_needs_detail(&body) { &body[..head_len(&body)] } else { "" });
                    num!(if body.is_empty() { 0 } else { body_status(item_body_status(done)) });
                }
                "command" => {
                    let done = w.flag();
                    let command = w.text();
                    let aggregate = w.flag();
                    let aggregated_output = w.text();
                    let collected = w.flag();
                    let collected_output = w.text();
                    let count = w.int();
                    let actions: Vec<CommandPart> = (0..count)
                        .map(|_| part(w.option(), w.option(), w.option())).collect();
                    let shown_source = command_shown_source(&actions);
                    let (code, shown) = match shown_source {
                        ShownSource::Fallback => (0, command),
                        ShownSource::Joined => (1, command_join(&actions).as_str().to_string()),
                    };
                    let output_source = command_output_source(done, aggregate, collected);
                    let (output_code, output): (i64, &str) = match output_source {
                        Some(OutputSource::Aggregated) => (1, &aggregated_output),
                        Some(OutputSource::Collected) => (2, &collected_output),
                        None => (0, ""),
                    };
                    num!(code);
                    txt!(&shown);
                    txt!(title(&shown).as_str());
                    num!(command_cut(&shown));
                    num!(match command_action(&actions) {
                        None => 0, Some(CommandAction::Read) => 1, Some(CommandAction::Search) => 2, Some(CommandAction::List) => 3,
                    });
                    num!(command_search_precondition(&actions));
                    num!(output_code);
                    txt!(&output[tail_start(output)..]);
                    let paths = read_paths(&actions);
                    num!(paths.len());
                    for index in paths { num!(index); }
                }
                operation => panic!("Unknown operation {operation}"),
            }
            assert!(w.0.next().is_none(), "{line}");
            parts.join(" ")
        }
    };
}
lane!(hand_case, hand_map, hand);
lane!(pruv_case, pruv_map, pruv);

// One pass of a cell: the inputs are built before the clock (and the allocation count) starts.
macro_rules! measure {
    ($name:ident, $mapping:ident, $port:ident) => {
        fn $name(cell: &str) -> (u128, u64, u64) {
            let states: Vec<_> = (0..8).map($mapping::state).collect();
            let texts: Vec<String> = (0..1000)
                .map(|i| if i == 999 { "src/last.rs".to_string() } else { format!("src/file{}.rs", i % 19) }).collect();
            let actions: Vec<$port::CommandPart> = texts.into_iter()
                .map(|path| $mapping::part(Some("read".into()), Some("cat".into()), Some(path))).collect();
            assert_eq!($port::read_paths(&actions).len(), 20);
            let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
            PEAK.store(live, Ordering::Relaxed);
            let start = Instant::now();
            match cell {
                "agent_next" => for i in 0..1_000_000usize {
                    let current = if i % 6 != 0 { states[i % 7 + 1] } else { None };
                    black_box($port::agent_next(black_box(current), i % 11, states[i % 8], i % 2 == 0));
                },
                "title_cut_range" => for i in 0..100_000 {
                    let text = [" # **progress**", "    \r\n # bilingual 中文\nnext", "😀 …"][i % 3];
                    black_box($port::title_cut_range(black_box(text)));
                },
                "web_kind" => for i in 0..1_000_000 {
                    let kind = ["search", "openPage", "open_page", "findInPage", "find_in_page", "", "unknown"][i % 7];
                    black_box($port::web_kind(black_box(kind), i % 2 == 0));
                },
                "read_paths" => for _ in 0..200 {
                    black_box($port::read_paths(black_box(&actions)));
                },
                "command_action" => for _ in 0..2000 {
                    black_box($port::command_action(black_box(&actions)));
                },
                _ => panic!("Unknown cell"),
            }
            let ns = start.elapsed().as_nanos();
            (ns, ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live)
        }
    };
}
measure!(hand_measure, hand_map, hand);
measure!(pruv_measure, pruv_map, pruv);

fn main() {
    let args: Vec<_> = env::args().collect();
    if args[1] == "cases" {
        for line in fs::read_to_string(&args[2]).unwrap().lines() {
            let input = line.split('\t').next().unwrap();
            println!("{}\t{}", hand_case(input), pruv_case(input));
        }
    } else if args[1] == "mem" {
        let (_, allocs, peak) = if args[3] == "hand" { hand_measure(&args[2]) } else { pruv_measure(&args[2]) };
        println!("{allocs} {peak}");
    } else {
        let rounds: usize = args[2].parse().unwrap();
        let mut hand = Vec::new();
        let mut pruv = Vec::new();
        for round in 0..rounds {
            if round % 2 == 0 {
                hand.push(hand_measure(&args[3]).0);
                pruv.push(pruv_measure(&args[3]).0);
            } else {
                pruv.push(pruv_measure(&args[3]).0);
                hand.push(hand_measure(&args[3]).0);
            }
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        println!("{} {}", hand[rounds / 2], pruv[rounds / 2]);
    }
}
