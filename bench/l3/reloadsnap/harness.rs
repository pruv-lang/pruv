#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;


type Fields<'a> = std::str::SplitAsciiWhitespace<'a>;

fn next<'a>(fields: &mut Fields<'a>) -> &'a str {
    fields.next().expect("missing packet field")
}

fn number<T: std::str::FromStr>(fields: &mut Fields<'_>) -> T {
    next(fields).parse().ok().expect("invalid number")
}

fn flag(fields: &mut Fields<'_>) -> bool {
    match next(fields) {
        "0" => false,
        "1" => true,
        other => panic!("invalid flag {other}"),
    }
}

fn decode(field: &str) -> String {
    let digits = field.strip_prefix('x').expect("missing hex prefix");
    assert_eq!(digits.len() % 2, 0);
    String::from_utf8((0..digits.len()).step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn hex(text: &str) -> String {
    let mut out = String::from("x");
    for byte in text.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn text(fields: &mut Fields<'_>) -> String { decode(next(fields)) }
fn option(fields: &mut Fields<'_>) -> Option<String> {
    let token = next(fields);
    (token != "-").then(|| decode(token))
}

fn rows<T>(fields: &mut Fields<'_>, read: impl Fn(&mut Fields<'_>) -> T) -> Vec<T> {
    let n: usize = number(fields);
    (0..n).map(|_| read(fields)).collect()
}

fn read_pane_facts(fields: &mut Fields<'_>) -> hand::PaneFacts {
    hand::PaneFacts {
        id: text(fields),
        terminal: flag(fields),
        session_id: option(fields),
        showing_new: flag(fields),
        temporary: flag(fields),
    }
}

fn read_pane_key(fields: &mut Fields<'_>) -> hand::PaneKey {
    hand::PaneKey {
        id: text(fields),
        kind: match text(fields).as_str() { "chat" => hand::PaneKind::Chat, "new" => hand::PaneKind::New, "terminal" => hand::PaneKind::Terminal, other => panic!("invalid pane kind {other}") },
        key: text(fields),
    }
}

fn read_raw_pane(fields: &mut Fields<'_>) -> hand::RawPane {
    hand::RawPane {
        present: flag(fields),
        session_id_str: flag(fields),
        pane_id_str: flag(fields),
        top_num: flag(fields),
        follow_bool: flag(fields),
        turn_limit_num: flag(fields),
    }
}

fn read_live_pane(fields: &mut Fields<'_>) -> hand::LivePane {
    hand::LivePane {
        id: text(fields),
        terminal_id: option(fields),
        session_id: option(fields),
        showing_new: flag(fields),
        has_text: flag(fields),
        turn_limit: number(fields),
    }
}

fn read_saved_new(fields: &mut Fields<'_>) -> hand::SavedNew {
    hand::SavedNew {
        pane_id: text(fields),
        temporary: flag(fields),
        has_text: flag(fields),
        has_choice: flag(fields),
    }
}

fn read_saved_term(fields: &mut Fields<'_>) -> hand::SavedTerm {
    hand::SavedTerm {
        pane_id: text(fields),
        id: text(fields),
    }
}

fn read_saved_pane(fields: &mut Fields<'_>) -> hand::SavedPane {
    hand::SavedPane {
        pane_id: text(fields),
        session_id: text(fields),
        focused: flag(fields),
        turn_limit: number(fields),
        live_temporary: flag(fields),
    }
}

#[cfg(not(hand_only))]
mod compiled {
    use super::{hand, sol};
    #[cfg(llvm)]
    pub(super) use super::sol::pruv_elements as abi;
    #[cfg(not(llvm))]
    pub(super) use super::sol as abi;
    #[cfg(llvm)]
    pub use sol::pruv_owned::PruvOwned as Native;
    #[cfg(not(llvm))]
    pub type Native<T> = Vec<T>;
    #[cfg(llvm)]
    type NativeText = sol::pruv_owned::PruvText;
    #[cfg(not(llvm))]
    type NativeText = String;

    #[cfg(llvm)]
    fn native_text(s: &str) -> NativeText { Native::from_str(s) }
    #[cfg(not(llvm))]
    fn native_text(s: &str) -> NativeText { s.to_owned() }

    #[cfg(llvm)]
    fn native_option(s: Option<&str>) -> abi::PruvOption<NativeText> {
        match s {
            Some(s) => abi::PruvOption::Some(native_text(s)),
            None => abi::PruvOption::None,
        }
    }
    #[cfg(not(llvm))]
    fn native_option(s: Option<&str>) -> Option<NativeText> { s.map(native_text) }

    #[cfg(llvm)]
    pub fn view(s: &NativeText) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
    #[cfg(not(llvm))]
    pub fn view(s: &NativeText) -> &str { s }

    pub fn pane_facts(rows: &[hand::PaneFacts]) -> Native<abi::PaneFacts> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::PaneFacts {
                id: native_text(&row.id),
                terminal: row.terminal,
                session_id: native_option(row.session_id.as_deref()),
                showing_new: row.showing_new,
                temporary: row.temporary,
            });
        }
        out
    }

    pub fn pane_key(rows: &[hand::PaneKey]) -> Native<abi::PaneKey> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::PaneKey {
                id: native_text(&row.id),
                kind: match row.kind { hand::PaneKind::Chat => abi::PaneKind::Chat, hand::PaneKind::New => abi::PaneKind::New, hand::PaneKind::Terminal => abi::PaneKind::Terminal },
                key: native_text(&row.key),
            });
        }
        out
    }

    pub fn raw_pane(rows: &[hand::RawPane]) -> Native<abi::RawPane> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::RawPane {
                present: row.present,
                session_id_str: row.session_id_str,
                pane_id_str: row.pane_id_str,
                top_num: row.top_num,
                follow_bool: row.follow_bool,
                turn_limit_num: row.turn_limit_num,
            });
        }
        out
    }

    pub fn live_pane(rows: &[hand::LivePane]) -> Native<abi::LivePane> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::LivePane {
                id: native_text(&row.id),
                terminal_id: native_option(row.terminal_id.as_deref()),
                session_id: native_option(row.session_id.as_deref()),
                showing_new: row.showing_new,
                has_text: row.has_text,
                turn_limit: row.turn_limit,
            });
        }
        out
    }

    pub fn saved_new(rows: &[hand::SavedNew]) -> Native<abi::SavedNew> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::SavedNew {
                pane_id: native_text(&row.pane_id),
                temporary: row.temporary,
                has_text: row.has_text,
                has_choice: row.has_choice,
            });
        }
        out
    }

    pub fn saved_term(rows: &[hand::SavedTerm]) -> Native<abi::SavedTerm> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::SavedTerm {
                pane_id: native_text(&row.pane_id),
                id: native_text(&row.id),
            });
        }
        out
    }

    pub fn saved_pane(rows: &[hand::SavedPane]) -> Native<abi::SavedPane> {
        let mut out = Native::with_capacity(rows.len());
        for row in rows {
            out.push(abi::SavedPane {
                pane_id: native_text(&row.pane_id),
                session_id: native_text(&row.session_id),
                focused: row.focused,
                turn_limit: row.turn_limit,
                live_temporary: row.live_temporary,
            });
        }
        out
    }
}

fn hand_keys(rows: &[hand::PaneKey]) -> String {
    rows.iter().map(|r| {
        let kind = match r.kind { hand::PaneKind::Chat => "chat", hand::PaneKind::New => "new", hand::PaneKind::Terminal => "terminal" };
        format!("{} {kind} {}", hex(&r.id), hex(&r.key))
    }).collect::<Vec<_>>().join(" ")
}

fn hand_actions(rows: &[hand::ActRow]) -> String {
    rows.iter().map(|r| {
        let act = match r.act { hand::Act::SetTemporary => "SetTemporary", hand::Act::SetText => "SetText", hand::Act::Choice => "Choice", hand::Act::Draft => "Draft", hand::Act::Lost => "Lost", hand::Act::Open => "Open", hand::Act::Scroll => "Scroll", hand::Act::Widen => "Widen", hand::Act::Focus => "Focus" };
        format!("{act} {}", r.pane)
    }).collect::<Vec<_>>().join(" ")
}

#[cfg(not(hand_only))]
fn port_keys(rows: &[compiled::abi::PaneKey]) -> String {
    rows.iter().map(|r| {
        let kind = match r.kind { compiled::abi::PaneKind::Chat => "chat", compiled::abi::PaneKind::New => "new", compiled::abi::PaneKind::Terminal => "terminal" };
        format!("{} {kind} {}", hex(compiled::view(&r.id)), hex(compiled::view(&r.key)))
    }).collect::<Vec<_>>().join(" ")
}

#[cfg(not(hand_only))]
fn port_actions(rows: &[compiled::abi::ActRow]) -> String {
    rows.iter().map(|r| {
        let act = match r.act { compiled::abi::Act::SetTemporary => "SetTemporary", compiled::abi::Act::SetText => "SetText", compiled::abi::Act::Choice => "Choice", compiled::abi::Act::Draft => "Draft", compiled::abi::Act::Lost => "Lost", compiled::abi::Act::Open => "Open", compiled::abi::Act::Scroll => "Scroll", compiled::abi::Act::Widen => "Widen", compiled::abi::Act::Focus => "Focus" };
        format!("{act} {}", r.pane)
    }).collect::<Vec<_>>().join(" ")
}

#[cfg(not(hand_only))]
fn port_verdict(v: sol::SaveVerdict) -> String {
    match v { sol::SaveVerdict::Write => "Write", sol::SaveVerdict::WriteTrimmed => "WriteTrimmed", sol::SaveVerdict::Fail => "Fail", sol::SaveVerdict::Drop => "Drop" }.to_owned()
}

#[cfg(not(hand_only))]
fn port_choice(v: sol::LooseChoice) -> String {
    match v { sol::LooseChoice::Skip => "Skip", sol::LooseChoice::Restore => "Restore", sol::LooseChoice::Carry => "Carry" }.to_owned()
}

fn words<T: std::fmt::Display>(rows: &[T]) -> String {
    rows.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

macro_rules! lanes {
    ($hand:expr, $port:expr) => {{
        let left = $hand;
        #[cfg(not(hand_only))]
        let right = $port;
        #[cfg(hand_only)]
        let right = String::new();
        (left, right)
    }};
}

fn case(line: &str) -> (String, String) {
    let mut fields = line.split_ascii_whitespace();
    let kind = next(&mut fields);
    let packet = &mut fields;
    let out = match kind {
        "fresh" => {
            let at = number(packet);
            let now = number(packet);
            lanes!(hand::fresh(at, now).to_string(), sol::fresh(at, now).to_string())
        }
        "save_verdict" => {
            let len = number(packet);
            let trimmed_len = number(packet);
            let must_keep = flag(packet);
            lanes!(format!("{:?}", hand::save_verdict(len, trimmed_len, must_keep)), port_verdict(sol::save_verdict(len, trimmed_len, must_keep)))
        }
        "read_ok" => {
            let version_is_number = flag(packet);
            let version = number(packet);
            let saved_at_is_number = flag(packet);
            let saved_at = number(packet);
            let now = number(packet);
            let panes_is_array = flag(packet);
            let layout_is_string = flag(packet);
            lanes!(hand::read_ok(version_is_number, version, saved_at_is_number, saved_at, now, panes_is_array, layout_is_string).to_string(), sol::read_ok(version_is_number, version, saved_at_is_number, saved_at, now, panes_is_array, layout_is_string).to_string())
        }
        "loose_text" => {
            let has_saved_text = flag(packet);
            let showing_new = flag(packet);
            let terminal = flag(packet);
            let has_text = flag(packet);
            lanes!(hand::loose_text(has_saved_text, showing_new, terminal, has_text).to_string(), sol::loose_text(has_saved_text, showing_new, terminal, has_text).to_string())
        }
        "loose_choice" => {
            let has_saved = flag(packet);
            let showing_new = flag(packet);
            let terminal = flag(packet);
            let focused_has_own_choice = flag(packet);
            let saved_chosen = flag(packet);
            let saved_mode_execute = flag(packet);
            let app_chosen = flag(packet);
            lanes!(format!("{:?}", hand::loose_choice(has_saved, showing_new, terminal, focused_has_own_choice, saved_chosen, saved_mode_execute, app_chosen)), port_choice(sol::loose_choice(has_saved, showing_new, terminal, focused_has_own_choice, saved_chosen, saved_mode_execute, app_chosen)))
        }
        "without_preserved" => {
            let p = rows(packet, text);
            let t = rows(packet, text);
            let encode = |v: Vec<String>| v.iter().map(|s| hex(s)).collect::<Vec<_>>().join(" ");
            lanes!(encode(hand::without_preserved(&p, &t)), encode(sol::without_preserved(&p, &t)))
        }
        "pane_keys" => {
            let p = rows(packet, read_pane_facts);
            lanes!(hand_keys(&hand::pane_keys(&p)), port_keys(sol::pane_keys(&compiled::pane_facts(&p)).as_slice()))
        }
        "layout_signature" => {
            let p = rows(packet, read_pane_key);
            lanes!(hand::layout_signature(&p), compiled::view(&sol::layout_signature(&compiled::pane_key(&p))).to_owned())
        }
        "kept_panes" => {
            let p = rows(packet, read_raw_pane);
            lanes!(words(&hand::kept_panes(&p)), words(sol::kept_panes(&compiled::raw_pane(&p)).as_slice()))
        }
        "new_plan" => {
            let same = flag(packet);
            let live = rows(packet, read_live_pane);
            let saved = rows(packet, read_saved_new);
            lanes!(hand_actions(&hand::new_plan(same, &live, &saved)),
                port_actions(sol::new_plan(same, &compiled::live_pane(&live), &compiled::saved_new(&saved)).as_slice()))
        }
        "term_plan" => {
            let same = flag(packet);
            let live = rows(packet, read_live_pane);
            let saved = rows(packet, read_saved_term);
            lanes!(hand_actions(&hand::term_plan(same, &live, &saved)),
                port_actions(sol::term_plan(same, &compiled::live_pane(&live), &compiled::saved_term(&saved)).as_slice()))
        }
        "restore_plan" => {
            let same = flag(packet);
            let live = rows(packet, read_live_pane);
            let saved = rows(packet, read_saved_pane);
            lanes!(hand_actions(&hand::restore_plan(same, &live, &saved)),
                port_actions(sol::restore_plan(same, &compiled::live_pane(&live), &compiled::saved_pane(&saved)).as_slice()))
        }
        _ => panic!("unknown entry {kind}"),
    };
    assert!(fields.next().is_none(), "extra packet fields for {kind}");
    out
}

fn measure<T>(name: &str, rounds: usize, calls: usize, mut call: impl FnMut() -> T) -> String {
    let mut elapsed = Vec::with_capacity(rounds);
    let mut allocs = 0;
    let mut peak = 0;
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        ALLOCS.store(0, Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        for _ in 0..calls {
            drop(black_box(call()));
        }
        let ns = start.elapsed().as_nanos();
        allocs += ALLOCS.load(Relaxed);
        peak = peak.max(PEAK.load(Relaxed).saturating_sub(base));
        elapsed.push(ns);
    }
    elapsed.sort_unstable();
    format!("\"{name}\":{{\"median_ns\":{},\"allocs_per_call\":{},\"peak_live_bytes\":{peak}}}",
        elapsed[rounds / 2], allocs as f64 / (rounds * calls) as f64)
}

fn perf(rounds: usize, calls: usize, lane: &str) {
    assert!(rounds > 0 && calls > 0);
    let mut cells = Vec::new();
    macro_rules! cell {
        ($name:expr, $hand:expr, $port:expr) => {
            cells.push(match lane {
                "hand" => measure($name, rounds, calls, || $hand),
                #[cfg(not(hand_only))]
                "pruv" => measure($name, rounds, calls, || $port),
                _ => panic!("unavailable lane {lane}"),
            });
        };
    }
    for (name, n, p) in [("without_preserved_S", 24, 5), ("without_preserved_M", 200, 16)] {
        let texts: Vec<_> = (0..n).map(|i| format!("text {} 한", i % 19)).collect();
        let preserved = texts[..p].to_vec();
        cell!(name, hand::without_preserved(black_box(&preserved), black_box(&texts)),
            sol::without_preserved(black_box(&preserved), black_box(&texts)));
    }
    let facts: Vec<_> = (0..8).map(|i| hand::PaneFacts {
        id: format!("pane-{i}"), terminal: i == 0, session_id: Some(format!("s{i}")),
        showing_new: i == 1, temporary: i == 2,
    }).collect();
    #[cfg(not(hand_only))]
    let native_facts = compiled::pane_facts(&facts);
    cell!("pane_keys_layout_S", hand::layout_signature(&hand::pane_keys(black_box(&facts))),
        sol::layout_signature(&sol::pane_keys(black_box(&native_facts))));
    let live: Vec<_> = (0..8).map(|i| hand::LivePane {
        id: format!("pane-{i}"), terminal_id: None, session_id: Some(format!("s{i}")),
        showing_new: false, has_text: false, turn_limit: 100,
    }).collect();
    let saved: Vec<_> = (0..8).map(|i| hand::SavedPane {
        pane_id: format!("pane-{i}"), session_id: format!("s{i}"), focused: i == 2,
        turn_limit: 101, live_temporary: i == 1,
    }).collect();
    #[cfg(not(hand_only))]
    let (native_live, native_saved) = (compiled::live_pane(&live), compiled::saved_pane(&saved));
    for (name, same) in [("restore_plan_S_same",true), ("restore_plan_S_changed",false)] {
        cell!(name, hand::restore_plan(black_box(same), black_box(&live), black_box(&saved)),
            sol::restore_plan(black_box(same), black_box(&native_live), black_box(&native_saved)));
    }
    cell!("save_verdict_tiny", hand::save_verdict(black_box(4_000_001), 100, false),
        sol::save_verdict(black_box(4_000_001), 100, false));
    cell!("read_ok_tiny", hand::read_ok(true, 3, true, 1000, black_box(1001), true, true),
        sol::read_ok(true, 3, true, 1000, black_box(1001), true, true));
    println!("{{{}}}", cells.join(","));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let (hand, pruv) = case(line);
                println!("{}|{}", hex(&hand), hex(&pruv));
            }
        }
        Some("perf") => {
            let rounds = args[2].parse().unwrap();
            let calls = args[3].parse().unwrap();
            if let Some(lane) = args.get(4) {
                perf(rounds, calls, lane);
            } else {
                perf(rounds, calls, "hand");
                #[cfg(not(hand_only))]
                perf(rounds, calls, "pruv");
            }
        }
        _ => panic!("usage: runner cases FILE | perf ROUNDS CALLS [hand|pruv]"),
    }
}
