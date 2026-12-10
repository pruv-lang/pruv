#[path = "hand/schedulein.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }

fn max_rss_bytes() -> i64 {
    let mut usage = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
    if cfg!(target_os = "macos") { usage.maxrss } else { usage.maxrss * 1024 }
}

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn count(&mut self) -> usize { self.word().parse().unwrap() }
    fn string(&mut self) -> String {
        let word = self.word();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

macro_rules! lane {
    ($module:ident, $solver:ident) => {
        mod $module {
            use super::{Wire, $solver as port};

            use port::TextField;

            fn field(w: &mut Wire) -> port::Field {
                match w.int() {
                    0 => port::Field::Absent,
                    1 => port::Field::Null,
                    2 => port::Field::Value,
                    3 => port::Field::Wrong,
                    n => panic!("unknown field state {n}"),
                }
            }

            fn is_value(state: port::Field) -> bool { matches!(state, port::Field::Value) }
            fn kept(state: port::Field) -> i64 { port::keep(state) as i64 }
            fn settings_kept(state: port::Field) -> i64 {
                match port::settings_keep(state) {
                    port::Kept::Omitted => 0,
                    port::Kept::Null => 1,
                    port::Kept::Value => 2,
                }
            }

            fn id(w: &mut Wire, reference: bool) -> (port::Field, bool) {
                let state = field(w);
                let s = w.string();
                let valid = if reference { port::schedule_ref_ok(&s) } else { port::id_ok(&s) };
                (state, is_value(state) && valid)
            }

            fn short(w: &mut Wire, kind: TextField, nonempty: bool) -> (port::Field, bool) {
                let state = field(w);
                let s = w.string();
                (state, is_value(state) && port::text_ok(kind, &s, nonempty))
            }

            fn optional(pair: (port::Field, bool)) -> bool { port::optional_ok(pair.0, pair.1) }

            fn present(state: port::Field) -> bool { port::optional_ok(state, true) }

            fn chain(w: &mut Wire, nullable: bool) -> (port::Field, bool) {
                let state = field(w);
                let object = port::chain_verdict(is_value(state), w.flag(), w.flag(), w.flag());
                (state, port::optional_ok(state, object) || (nullable && port::nullable_ok(state, object)))
            }

            fn settings(w: &mut Wire, out: &mut Vec<i64>) -> bool {
                let state = field(w);
                let command = short(w, TextField::Command, false);
                let numbers = [field(w), field(w), field(w), field(w)];
                let deliver = field(w);
                let session = short(w, TextField::Session, false);
                let prefix = short(w, TextField::Prefix, false);
                let (chain, chain_ok) = chain(w, true);
                let deliver_ok = port::deliver_verdict(is_value(deliver), session.1, optional(prefix));
                let object = port::settings_verdict(is_value(state), optional(command),
                    present(numbers[0]), present(numbers[1]), present(numbers[2]), present(numbers[3]),
                    port::optional_ok(deliver, deliver_ok) || port::nullable_ok(deliver, deliver_ok),
                    chain_ok);
                out.push(settings_kept(state));
                if is_value(state) {
                    out.push(kept(command.0));
                    out.extend(numbers.map(kept));
                    out.push(settings_kept(deliver));
                    if is_value(deliver) { out.push(kept(prefix.0)); }
                    out.push(settings_kept(chain));
                }
                port::nullable_ok(state, object)
            }

            fn wait_answer(w: &mut Wire, reference: bool) -> bool {
                let event = id(w, false).1;
                let record = w.flag();
                let count = w.count();
                let mut entries = true;
                for _ in 0..count {
                    let key = short(w, TextField::NeedName, false).1;
                    let value = short(w, TextField::WaitValue, false).1;
                    entries &= port::wait_field_verdict(key, value);
                }
                port::wait_answer_verdict(reference, event, record, count, entries)
            }

            fn export(w: &mut Wire) -> bool {
                let array = w.flag();
                let n = w.count();
                let mut strings = true;
                let ids: Vec<_> = (0..n).map(|_| {
                    strings &= w.int() == 2;
                    w.string()
                }).collect();
                port::export_verdict(array, strings, &port::id_rows_new(ids))
            }

            fn import_item(w: &mut Wire, out: &mut Vec<i64>) -> bool {
                let object = w.flag();
                let reference = short(w, TextField::Label, true).1;
                let name = short(w, TextField::Label, false).1;
                let definition = w.flag();
                let action = field(w);
                let command = short(w, TextField::Command, false).1;
                let (idle, retry, delay, daily) = (w.flag(), w.flag(), w.flag(), w.flag());
                let deliver = field(w);
                let prefix = short(w, TextField::Prefix, false);
                let (chain, chain_ok) = chain(w, false);
                let deliver_ok = port::export_deliver_verdict(is_value(deliver), optional(prefix));
                let action_ok = port::export_action_verdict(is_value(action), command, idle, retry,
                    delay, daily, port::optional_ok(deliver, deliver_ok), chain_ok);
                let needs_array = w.flag();
                let count = w.count();
                let mut entries = true;
                for _ in 0..count {
                    entries &= port::need_verdict(w.flag(), short(w, TextField::NeedName, false).1,
                        short(w, TextField::Label, false).1);
                }
                out.push(kept(action));
                if is_value(action) {
                    out.push(kept(deliver));
                    if is_value(deliver) { out.push(kept(prefix.0)); }
                    out.push(kept(chain));
                }
                port::export_item_verdict(object, reference, name, definition,
                    port::optional_ok(action, action_ok), port::needs_verdict(needs_array, count, entries))
            }

            fn import(w: &mut Wire, out: &mut Vec<i64>, issue: &mut i64) -> bool {
                let object = w.flag();
                let format = w.string();
                let integer = w.flag();
                let value = w.int();
                let header = port::bundle_header_verdict(object, &format, integer.then_some(value),
                    short(w, TextField::ExportedAt, false).1);
                let array = w.flag();
                let count = w.count();
                let mut first = None;
                for index in 0..count {
                    if !import_item(w, out) && first.is_none() { first = Some(index); }
                }
                if let Some(index) = first {
                    *issue = item_number(header && array, Some(index));
                }
                port::import_verdict(header, array, count, first.is_none())
            }

            fn item_number(tasks: bool, index: Option<usize>) -> i64 {
                port::import_item_index(tasks, index).map_or(0, |n| n as i64)
            }

            fn action_number(action: Option<port::Action>) -> i64 {
                match action {
                    None => 0,
                    Some(port::Action::Pause) => 1,
                    Some(port::Action::Resume) => 2,
                    Some(port::Action::Run) => 3,
                    Some(port::Action::Delete) => 4,
                    Some(port::Action::Seen) => 5,
                }
            }

            fn chats(code: i64) -> port::Chats {
                match code {
                    0 => port::Chats::Absent,
                    1 => port::Chats::Delete,
                    2 => port::Chats::Other,
                    n => panic!("unknown chats {n}"),
                }
            }

            fn task_kind(code: i64) -> Option<port::TaskKind> {
                use port::TaskKind as K;
                Some(match code {
                    1 => K::ActionGet,
                    2 => K::ActionSet,
                    3 => K::StateGet,
                    4 => K::StateDetailGet,
                    5 => K::DryRun,
                    6 => K::DryRunGet,
                    7 => K::RunRetry,
                    8 => K::Resume,
                    9 => K::HandoffShow,
                    10 => K::ShotGet,
                    11 => K::WaitAnswer,
                    12 => K::Export,
                    13 => K::Import,
                    14 => K::WebhookInfo,
                    _ => return None,
                })
            }

            pub fn decide(op: &str, w: &mut Wire) -> Vec<i64> {
                let mut out = vec![1];
                let mut issue = 0;
                let ok = match op {
                    "schedule-save" => {
                        let request = id(w, false).1;
                        let id = id(w, false);
                        let form = field(w);
                        let command = field(w);
                        out.extend([kept(id.0), kept(form), kept(command)]);
                        let schedule = match w.int() {
                            0 => port::ScheduleArg::NotObject,
                            1 => port::ScheduleArg::Invalid,
                            2 => port::ScheduleArg::Valid,
                            n => panic!("unknown schedule {n}"),
                        };
                        port::schedule_save_verdict(request, optional(id), port::keep(id.0),
                            present(form), present(command), schedule)
                    }
                    "schedule-link" => port::schedule_link_verdict(id(w, false).1, w.flag()),
                    "schedule-precheck-get" => port::schedule_precheck_verdict(id(w, false).1),
                    "schedule-local-log" => {
                        let id = id(w, false).1;
                        let offset = match w.int() {
                            0 => port::Offset::Absent,
                            1 => port::Offset::NotInteger,
                            2 => port::Offset::Negative,
                            3 => port::Offset::NonNegative,
                            n => panic!("unknown offset {n}"),
                        };
                        out.push((!matches!(offset, port::Offset::Absent)) as i64);
                        port::schedule_log_verdict(id, port::offset_ok(offset))
                    }
                    "schedule-action" => {
                        let reference = id(w, true).1;
                        let action = port::action_of(&w.string());
                        let number = action_number(action);
                        let request = id(w, false);
                        let event = short(w, TextField::EventKey, true);
                        let code = w.int();
                        out.extend([number, kept(request.0), kept(event.0), (code == 1) as i64]);
                        port::schedule_action_verdict(reference, action, optional(request),
                            optional(event), chats(code))
                    }
                    "schedule-list" => port::schedule_list_verdict(),
                    "schedule-finish" => {
                        let id = id(w, false).1;
                        let note = field(w);
                        out.push(kept(note));
                        port::schedule_finish_verdict(id, present(note))
                    }
                    "task" => {
                        let kind = w.int();
                        let reference = id(w, true).1;
                        let details = match kind {
                            2 => settings(w, &mut out),
                            6 => port::dry_run_get_verdict(reference, id(w, false).1),
                            7 => {
                                let event = id(w, false);
                                out.push(kept(event.0));
                                port::retry_verdict(reference, optional(event))
                            }
                            10 => port::shot_get_verdict(reference, short(w, TextField::ShotName, false).1),
                            11 => wait_answer(w, reference),
                            12 => export(w),
                            13 => import(w, &mut out, &mut issue),
                            _ => true,
                        };
                        port::task_verdict(task_kind(kind), reference, details)
                    }
                    "issue" => {
                        let tasks = w.flag();
                        let numeric = w.flag();
                        let value = w.int();
                        let index = if numeric { usize::try_from(value).ok() } else { None };
                        return vec![item_number(tasks, index)];
                    }
                    _ => panic!("unknown operation {op}"),
                };
                if ok { out } else { vec![0, issue] }
            }

            #[cfg(not(hand_only))]
            pub fn perf_cell(cell: &str, input: &super::PerfInput) {
                use std::hint::black_box;
                let rows = port::id_rows_new(input.ids(cell));
                super::measure(|| match cell {
                    "export_M" | "export_L" => for _ in 0..20_000 {
                        assert!(black_box(port::export_verdict(true, true, black_box(&rows))));
                    },
                    "settings_M" => for _ in 0..20_000 {
                        assert!(black_box(port::settings_verdict(true,
                            port::text_ok(TextField::Command, black_box(&input.command), false),
                            true, true, true, true, true, true)));
                    },
                    "tiny_offset" => for _ in 0..1_000_000 {
                        assert!(black_box(port::offset_ok(black_box(port::Offset::NonNegative))));
                    },
                    "action" => {
                        let mut accepted = 0usize;
                        for i in 0..1_000_000usize {
                            let action = port::action_of(black_box(super::ACTION_INPUTS[i & 7]));
                            let given = chats(black_box((i % 3) as i64));
                            accepted += port::schedule_action_verdict(black_box(true), action,
                                black_box(true), black_box(true), given) as usize;
                        }
                        // pause, resume, run, seen: only without chats; delete also with chats "delete".
                        assert_eq!(black_box(accepted), 250_000);
                    }
                    // One-time cost of building the record from owned ids (clone + build + check).
                    "build_L" => for _ in 0..20_000 {
                        let rows = port::id_rows_new(black_box(&input.long).clone());
                        assert!(black_box(port::export_verdict(true, true, &rows)));
                    },
                    _ => panic!("unknown cell {cell}"),
                });
            }

        }
    }
}

lane!(hand_lane, hand);
#[cfg(not(hand_only))]
lane!(pruv_lane, pruv);

#[cfg(not(hand_only))]
const ACTION_INPUTS: [&str; 8] = ["pause", "resume", "run", "delete", "seen", "Delete", "", "stop"];

#[cfg(not(hand_only))]
pub struct PerfInput { short: Vec<String>, long: Vec<String>, command: String }

#[cfg(not(hand_only))]
impl PerfInput {
    fn new() -> Self {
        let id = "abcdef00-1234-abcd-5678-0123456789ab".to_owned();
        PerfInput { short: vec![id.clone(); 32], long: vec![id; 100], command: "한".repeat(900) }
    }
    // The validated record is built once at the boundary, outside the measured calls.
    fn ids(&self, cell: &str) -> Vec<String> {
        if cell == "export_M" { self.short.clone() } else { self.long.clone() }
    }
}

// Nanoseconds, allocations and peak heap growth of the measured calls only.
#[cfg(not(hand_only))]
static MEASURED: [AtomicUsize; 3] = [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)];

#[cfg(not(hand_only))]
fn measure(run: impl FnOnce()) {
    let (allocs, live) = (ALLOCS.load(Relaxed), LIVE.load(Relaxed));
    PEAK.store(live, Relaxed);
    let start = std::time::Instant::now();
    run();
    MEASURED[0].store(start.elapsed().as_nanos() as usize, Relaxed);
    MEASURED[1].store(ALLOCS.load(Relaxed) - allocs, Relaxed);
    MEASURED[2].store(PEAK.load(Relaxed) - live, Relaxed);
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let input = PerfInput::new();
    for cell in ["export_M", "export_L", "settings_M", "tiny_offset", "action", "build_L"] {
        for round in 0..rounds {
            let order = if round % 2 == 0 { ["hand", "pruv"] } else { ["pruv", "hand"] };
            for lane in order {
                if lane == "hand" { hand_lane::perf_cell(cell, &input) } else { pruv_lane::perf_cell(cell, &input) }
                println!("{lane} {cell} {}", MEASURED[0].load(Relaxed));
            }
        }
    }
}

#[cfg(not(hand_only))]
fn memory(lane: &str, cell: &str) {
    let input = PerfInput::new();
    if lane == "hand" { hand_lane::perf_cell(cell, &input) } else { pruv_lane::perf_cell(cell, &input) }
    println!("{} {} {}", MEASURED[1].load(Relaxed), MEASURED[2].load(Relaxed), max_rss_bytes());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    #[cfg(not(hand_only))]
    if args[1] == "mem" {
        memory(&args[2], &args[3]);
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let mut w = Wire(line.split_whitespace());
        let op = w.0.next().unwrap();
        let out = match args[1].as_str() {
            "hand" => hand_lane::decide(op, &mut w),
            #[cfg(not(hand_only))]
            "pruv" => pruv_lane::decide(op, &mut w),
            _ => panic!("unknown lane"),
        };
        assert!(w.0.next().is_none(), "trailing wire data for {op}");
        println!("{out:?}");
    }
}
