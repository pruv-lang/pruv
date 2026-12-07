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
static CALLS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let updated = System.realloc(ptr, layout, size);
        if !updated.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        updated
    }
}

#[global_allocator]
static ALLOC: Meter = Meter;

fn decode(token: &str) -> String {
    assert!(token.starts_with('x'));
    let hex = &token[1..];
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    ).unwrap()
}

fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut token = String::from("x");
    for byte in bytes {
        write!(token, "{byte:02x}").unwrap();
    }
    token
}

fn measure(work: impl FnOnce()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    CALLS.store(0, Relaxed);
    let start = Instant::now();
    work();
    let elapsed = start.elapsed().as_nanos();
    let calls = CALLS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{elapsed} {calls} {peak}");
}

// The LLVM entry takes its own record (port::pruv_elements::SlotFacts, repr(C), PruvOption fields) by reference;
// the Rust entry takes port::SlotFacts by value.
#[cfg(linkline_llvm)]
type PortFacts = port::pruv_elements::SlotFacts;
#[cfg(not(linkline_llvm))]
type PortFacts = port::SlotFacts;

#[cfg(linkline_llvm)]
fn port_option<T>(value: Option<T>) -> port::pruv_elements::PruvOption<T> {
    match value { Some(item) => port::pruv_elements::PruvOption::Some(item), None => port::pruv_elements::PruvOption::None }
}
#[cfg(not(linkline_llvm))]
fn port_option<T>(value: Option<T>) -> Option<T> { value }

#[cfg(linkline_llvm)]
#[inline(always)]
fn port_plan(facts: &PortFacts) -> Option<port::LinePlan> { port::line_plan(facts) }
#[cfg(not(linkline_llvm))]
#[inline(always)]
fn port_plan(facts: &PortFacts) -> Option<port::LinePlan> { port::line_plan(*facts) }

fn port_facts(facts: &hand::SlotFacts) -> PortFacts {
    #[cfg(linkline_llvm)]
    use port::pruv_elements::{KeyKind, SlotFacts};
    #[cfg(not(linkline_llvm))]
    use port::{KeyKind, SlotFacts};
    SlotFacts {
        pane_terminal: facts.pane_terminal,
        key: match facts.key {
            hand::KeyKind::Session => KeyKind::Session,
            hand::KeyKind::New => KeyKind::New,
            hand::KeyKind::None => KeyKind::Missing,
        },
        has_slot: facts.has_slot,
        incoming: port_option(facts.incoming.map(|item| port::Incoming { cli: item.cli, has_prompt: item.has_prompt })),
        shown: port_option(facts.shown.map(|item| port::Shown {
            cli: item.cli,
            has_text: item.has_text,
            has_ticket: item.has_ticket,
            note_count: i64::try_from(item.note_count).unwrap(),
        })),
        text_empty: facts.text_empty,
        hold_active: facts.hold_active,
    }
}

fn materialize(plan: port::LinePlan) -> hand::LinePlan {
    fn text(kind: port::LineTextKind) -> hand::LineTextKind {
        match kind {
            port::LineTextKind::PendingSetupCli => hand::LineTextKind::PendingSetupCli,
            port::LineTextKind::PendingSetupLink => hand::LineTextKind::PendingSetupLink,
            port::LineTextKind::PendingCli => hand::LineTextKind::PendingCli,
            port::LineTextKind::PendingLink => hand::LineTextKind::PendingLink,
            port::LineTextKind::FromCli => hand::LineTextKind::FromCli,
            port::LineTextKind::FromLink => hand::LineTextKind::FromLink,
            port::LineTextKind::PickFolder => hand::LineTextKind::PickFolder,
        }
    }
    fn action(kind: port::ActionKind) -> hand::ActionKind {
        match kind {
            port::ActionKind::Replace => hand::ActionKind::Replace,
            port::ActionKind::Discard => hand::ActionKind::Discard,
            port::ActionKind::DontSend => hand::ActionKind::DontSend,
            port::ActionKind::Close => hand::ActionKind::Close,
            port::ActionKind::PickFolder => hand::ActionKind::PickFolder,
        }
    }
    let mut parts = Vec::new();
    parts.extend(plan.body.map(text));
    if plan.note_count > 0 {
        parts.push(hand::LineTextKind::Notes(usize::try_from(plan.note_count).unwrap()));
    }
    parts.extend(plan.footer.map(text));
    let mut actions = Vec::new();
    for kind in [plan.first, plan.primary, plan.secondary].into_iter().flatten() {
        actions.push(action(kind));
    }
    hand::LinePlan { parts, actions, close_shown: plan.close_shown }
}

fn show_plan(plan: Option<hand::LinePlan>) -> String {
    let Some(plan) = plan else { return "-".into(); };
    let parts = plan.parts.iter().map(|kind| match kind {
        hand::LineTextKind::Notes(count) => format!("Notes({count})"),
        _ => format!("{kind:?}"),
    }).collect::<Vec<_>>().join(",");
    let actions = plan.actions.iter().map(|kind| format!("{kind:?}")).collect::<Vec<_>>().join(",");
    format!("{parts};{actions};{}", u8::from(plan.close_shown))
}

fn flag(field: &str) -> bool {
    match field {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {field}"),
    }
}

fn read_facts<'a>(mut fields: impl Iterator<Item = &'a str>) -> hand::SlotFacts {
    let key = match fields.next().unwrap() {
        "None" => hand::KeyKind::None,
        "Session" => hand::KeyKind::Session,
        "New" => hand::KeyKind::New,
        other => panic!("invalid key kind {other}"),
    };
    let pane_terminal = flag(fields.next().unwrap());
    let has_slot = flag(fields.next().unwrap());
    let text_empty = flag(fields.next().unwrap());
    let hold_active = flag(fields.next().unwrap());
    let incoming = match fields.next().unwrap() {
        "-" => None,
        item => Some(hand::Incoming { cli: flag(&item[..1]), has_prompt: flag(&item[1..]) }),
    };
    let shown = match fields.next().unwrap() {
        "-" => None,
        item => Some(hand::Shown {
            cli: flag(&item[..1]),
            has_text: flag(&item[1..2]),
            has_ticket: flag(&item[2..3]),
            note_count: item[3..].parse().unwrap(),
        }),
    };
    hand::SlotFacts { key, pane_terminal, has_slot, text_empty, hold_active, incoming, shown }
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let (hand, port) = match fields.next().unwrap() {
            "plan" => {
                let facts = read_facts(&mut fields);
                (show_plan(hand::line_plan(&facts)), show_plan(port_plan(&port_facts(&facts)).map(materialize)))
            }
            "prefix" => {
                let key = decode(fields.next().unwrap());
                (u8::from(hand::is_new_key(&key)).to_string(), u8::from(port::is_new_key(&key)).to_string())
            }
            "new_key" => {
                let pane = decode(fields.next().unwrap());
                let hand_key = hand::new_key_of(&pane);
                let port_key = port::new_key_of(&pane);
                #[cfg(linkline_llvm)]
                let port_bytes = port_key.as_slice();
                #[cfg(not(linkline_llvm))]
                let port_bytes = port_key.as_bytes();
                (encode(hand_key.as_bytes()), encode(port_bytes))
            }
            "hold" => {
                let matches = flag(fields.next().unwrap());
                let showing_new = flag(fields.next().unwrap());
                let terminal = flag(fields.next().unwrap());
                (u8::from(hand::hold_active(matches, showing_new, terminal)).to_string(),
                 u8::from(port::hold_active(matches, showing_new, terminal)).to_string())
            }
            other => panic!("unknown case {other}"),
        };
        assert!(fields.next().is_none());
        writeln!(out, "{hand}|{port}").unwrap();
    }
}

fn smoke_facts() -> Vec<hand::SlotFacts> {
    let bits = [false, true];
    let mut incoming = vec![None];
    let mut shown = vec![None];
    for cli in bits {
        for has_prompt in bits {
            incoming.push(Some(hand::Incoming { cli, has_prompt }));
        }
        for has_text in bits {
            for has_ticket in bits {
                for note_count in 0..=2 {
                    shown.push(Some(hand::Shown { cli, has_text, has_ticket, note_count }));
                }
            }
        }
    }
    let mut cases = Vec::new();
    for key in [hand::KeyKind::None, hand::KeyKind::Session, hand::KeyKind::New] {
        for pane_terminal in bits {
            for has_slot in bits {
                for text_empty in bits {
                    for hold_active in bits {
                        for &incoming in &incoming {
                            for &shown in &shown {
                                cases.push(hand::SlotFacts {
                                    key, pane_terminal, has_slot, text_empty, hold_active, incoming, shown,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    cases
}

fn cycle<T>(inputs: &[T], calls: usize, mut call: impl FnMut(&T)) {
    measure(|| {
        for item in inputs.iter().cycle().take(calls) {
            call(black_box(item));
        }
    });
}

fn perf(lane: &str, cell: &str) {
    let hand = lane == "hand";
    assert!(hand || lane == "pruv");
    match cell {
        "line_plan" => {
            let facts = smoke_facts();
            if hand {
                cycle(&facts, 1_000_000, |facts| { black_box(hand::line_plan(facts)); });
            } else {
                let inputs: Vec<_> = facts.iter().map(port_facts).collect();
                cycle(&inputs, 1_000_000, |facts| { black_box(port_plan(facts).map(materialize)); });
            }
        }
        "is_new_key" => {
            let check = if hand { hand::is_new_key } else { port::is_new_key };
            cycle(&["", "new", "new:", "new:한", "abc", "old:pane"], 2_000_000, |key| {
                black_box(check(key));
            });
        }
        "hold_active" => {
            let check = if hand { hand::hold_active } else { port::hold_active };
            let inputs = std::array::from_fn::<_, 8, _>(|i| (i & 4 != 0, i & 2 != 0, i & 1 != 0));
            cycle(&inputs, 2_000_000, |&(matches, showing, terminal)| {
                black_box(check(matches, showing, terminal));
            });
        }
        _ => panic!("unknown cell {cell}"),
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
