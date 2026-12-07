#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
pub mod sol;

use std::io::{self, BufRead};
use std::str::SplitWhitespace;

fn text(s: &str) -> String {
    String::from_utf8(s.as_bytes().chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()).unwrap()
}
fn hex(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn num(w: &mut SplitWhitespace<'_>) -> i64 { w.next().unwrap().parse().unwrap() }
fn flag(w: &mut SplitWhitespace<'_>) -> bool { num(w) != 0 }
fn opt(w: &mut SplitWhitespace<'_>) -> Option<i64> {
    let s = w.next().unwrap();
    if s == "-" { None } else { Some(s.parse().unwrap()) }
}
fn bits(s: &[bool]) -> String {
    s.iter().map(|&b| if b { '1' } else { '0' }).collect()
}
fn strings(w: &mut SplitWhitespace<'_>) -> Vec<String> { w.map(|s| text(&s[1..])).collect() }

macro_rules! borrowed {
    (llvm, $v:expr) => { &$v };
    ($mode:ident, $v:expr) => { $v };
}
macro_rules! owned {
    (llvm, $v:expr) => {{
        let v = $v;
        let mut out = sol::pruv_owned::PruvOwned::with_capacity(v.len());
        for row in v { out.push(row); }
        out
    }};
    ($mode:ident, $v:expr) => { $v };
}
macro_rules! account {
    (hand, $e:expr, $id:expr, $a:expr, $engine:ident) => {
        hand::AcctPick { engine: $e, account: $id, account_engine: $a }
    };
    (rust, $e:expr, $id:expr, $a:expr, $engine:ident) => {{
        let id: Option<String> = $id;
        let a = $a;
        sol::AcctPick { engine: $e, is_null: id.is_none(), account: id.unwrap_or_default(),
                       known: a.is_some(), account_engine: a.unwrap_or_else(|| $engine(0)) }
    }};
    (llvm, $e:expr, $id:expr, $a:expr, $engine:ident) => {{
        let id: Option<String> = $id;
        let a = $a;
        sol::pruv_elements::AcctPick { engine: $e, is_null: id.is_none(),
            account: sol::pruv_owned::PruvOwned::from_str(id.as_deref().unwrap_or_default()),
            known: a.is_some(), account_engine: a.unwrap_or_else(|| $engine(0)) }
    }};
}
macro_rules! option_value {
    (llvm, $v:expr) => {
        match $v { sol::pruv_elements::PruvOption::Some(x) => Some(x),
                   sol::pruv_elements::PruvOption::None => None }
    };
    ($mode:ident, $v:expr) => { $v };
}
macro_rules! bytes {
    (llvm, $v:expr) => { $v.as_slice() };
    ($mode:ident, $v:expr) => { $v.as_bytes() };
}
macro_rules! lane {
    ($name:ident, $m:ident, $mode:ident, $rows:ident) => {
        mod $name {
            use super::*;
            use $m::{Approval, ApprovalIn, EmptyPaneOpen, ViewIn};
            use $m::$rows::{AccountEdit, AutoIn, ChatIn, Engine, EngineFlag, MentionKind};
            fn engine(n: i64) -> Engine {
                use Engine::*;
                [Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor].into_iter().nth(n as usize).unwrap()
            }
            fn scalar_engine(n: i64) -> $m::Engine {
                use $m::Engine::*;
                [Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor].into_iter().nth(n as usize).unwrap()
            }
            fn approval(n: i64) -> Approval { [Approval::Full, Approval::Ask, Approval::Plan][n as usize] }
            fn pane(n: i64) -> EmptyPaneOpen {
                [EmptyPaneOpen::Grow, EmptyPaneOpen::Sidebar, EmptyPaneOpen::NewSet][n as usize]
            }
            fn view(w: &mut SplitWhitespace<'_>) -> ViewIn {
                ViewIn { change_marks: opt(w).map(|n| n != 0), empty_pane_open: opt(w).map(pane),
                         has_hidden: flag(w) }
            }
            fn kind_code(kind: &MentionKind) -> char {
                match kind {
                    MentionKind::File => '0', MentionKind::Chat => '1', MentionKind::Tab => '2',
                    MentionKind::Mcp => '3', MentionKind::Changes => '4', MentionKind::Terminal => '5',
                    MentionKind::Note => '6', MentionKind::Board => '7', MentionKind::Clipboard => '8',
                }
            }
            pub fn answer(line: &str) -> String {
                let mut w = line.split_whitespace();
                match w.next().unwrap() {
                    "by" => {
                        let value = $m::consent_by(&text(w.next().unwrap_or_default()));
                        hex(bytes!($mode, value))
                    }
                    "map" => {
                        let mut saved = Vec::new();
                        while let Some(e) = opt(&mut w) {
                            saved.push(EngineFlag { engine: engine(e), on: flag(&mut w) });
                        }
                        let saved = owned!($mode, saved);
                        bits($m::engine_enabled_map(&saved).as_slice())
                    }
                    "pick" => {
                        let saved = opt(&mut w).map(scalar_engine);
                        let on = w.next().unwrap().bytes().map(|b| b == b'1').collect::<Vec<_>>();
                        let on = owned!($mode, on);
                        let p = $m::new_chat_engine(saved, &on);
                        format!("{} {}", p.engine as u8, p.saved as u8)
                    }
                    "enable" => {
                        let e = scalar_engine(num(&mut w));
                        let enabled = flag(&mut w);
                        let on = w.next().unwrap().bytes().map(|b| b == b'1').collect::<Vec<_>>();
                        let on = owned!($mode, on);
                        ($m::set_engine_enabled(&on, e, enabled) as u8).to_string()
                    }
                    "accounts" => {
                        let n = num(&mut w) as usize;
                        let mut rows = Vec::with_capacity(n);
                        for _ in 0..n {
                            let e = engine(num(&mut w));
                            let id = w.next().unwrap();
                            let id = if id == "-" { None } else { Some(text(&id[1..])) };
                            let a = opt(&mut w).map(engine);
                            rows.push(account!($mode, e, id, a, engine));
                        }
                        let rows = owned!($mode, rows);
                        bits($m::kept_accounts(&rows).as_slice())
                    }
                    "auto" => {
                        let cur_on = flag(&mut w);
                        let on = opt(&mut w);
                        let e = opt(&mut w);
                        let enabled = opt(&mut w);
                        let row = w.next().unwrap().bytes().map(|b| b == b'1').collect::<Vec<_>>();
                        let row = owned!($mode, row);
                        let input = AutoIn { cur_on, has_on: on.is_some(), on: on == Some(1),
                            has_engine: e.is_some(), engine: engine(e.unwrap_or(0)),
                            has_enabled: enabled.is_some(), enabled: enabled == Some(1) };
                        let p = $m::auto_update(borrowed!($mode, input), &row);
                        let off = $m::auto_update_off(borrowed!($mode, input), &row);
                        format!("{} {} {} {}", p.noop as u8, p.delete as u8, p.on as u8, bits(off.as_slice()))
                    }
                    "approval" => {
                        let input = ApprovalIn { approval: approval(num(&mut w)), consent: flag(&mut w),
                            has_consent: flag(&mut w), saved: opt(&mut w).map(approval), answered: flag(&mut w) };
                        let p = $m::approval_plan(input);
                        format!("{} {} {}", p.keep_user_consent as u8, p.noop as u8, p.consent_now as u8)
                    }
                    "consent" => ($m::consent_plan(flag(&mut w), flag(&mut w),
                        opt(&mut w).map(approval), flag(&mut w)) as u8).to_string(),
                    "viewset" => {
                        let input = view(&mut w);
                        let hidden = $m::hidden_kinds(&strings(&mut w));
                        let p = $m::set_view_options(input, &hidden);
                        let kinds: String = hidden.as_slice().iter().map(|r| kind_code(&r.kind)).collect();
                        format!("{} {} {} {}", p.change_marks as u8, p.empty_pane_open as u8, p.hidden as u8, kinds)
                    }
                    "viewread" => {
                        let input = view(&mut w);
                        let rows: Vec<_> = w.map(|n| {
                            use MentionKind::*;
                            let kind = [File, Chat, Tab, Mcp, Changes, Terminal, Note, Board, Clipboard]
                                .into_iter().nth(n.parse().unwrap()).unwrap();
                            $m::$rows::HiddenRow { kind }
                        }).collect();
                        let rows = owned!($mode, rows);
                        let p = $m::view_options_of(input, &rows);
                        let kinds: String = p.hidden.as_slice().iter().map(|r| kind_code(&r.kind)).collect();
                        format!("{} {} {}", p.change_marks as u8, p.empty_pane_open as u8, kinds)
                    }
                    "app" => {
                        let input = view(&mut w);
                        let tokens = opt(&mut w);
                        let off = flag(&mut w);
                        let paths: Vec<_> = w.by_ref().take(3).map(|s| text(&s[1..])).collect();
                        let mut saved = Vec::new();
                        while let Some(e) = opt(&mut w) {
                            saved.push(EngineFlag { engine: engine(e), on: flag(&mut w) });
                        }
                        let saved = owned!($mode, saved);
                        let p = $m::app_setting_views(input, tokens, off, &saved, &paths[0], &paths[1], &paths[2]);
                        let show = |o: Option<i64>| o.map_or("-".into(), |x| x.to_string());
                        format!("{} {} {} {} {} {} {} {} {}", p.view.change_marks as u8, p.view.empty_pane_open as u8,
                            show(p.view.auto_compact), show(p.view.phone),
                            p.view.output_folder_off as u8, bits(p.engine_enabled.as_slice()),
                            p.output_root as u8, p.worktree_root as u8, p.answer_detail as u8)
                    }
                    "view" => {
                        let input = view(&mut w);
                        let p = $m::view_options(input, opt(&mut w), flag(&mut w));
                        let show = |o: Option<i64>| o.map_or("-".into(), |x| x.to_string());
                        format!("{} {} {} {} {}", p.change_marks as u8, p.empty_pane_open as u8,
                            show(option_value!($mode, p.auto_compact)), show(option_value!($mode, p.phone)),
                            p.output_folder_off as u8)
                    }
                    "chat" => {
                        let input = ChatIn { engine_on: flag(&mut w),
                            account_edit: [AccountEdit::Keep, AccountEdit::Set, AccountEdit::Delete].into_iter().nth(num(&mut w) as usize).unwrap(),
                            account_pickable: flag(&mut w), account_matches: flag(&mut w), account_nonempty: flag(&mut w),
                            had_account: flag(&mut w), removed_login: flag(&mut w),
                            keep_effort: flag(&mut w), keep_speed: flag(&mut w) };
                        let p = $m::set_new_chat_default(borrowed!($mode, input));
                        format!("{} {} {} {}", p.verdict as u8, p.account as u8, p.effort as u8, p.speed as u8)
                    }
                    "seen" => {
                        let saved = w.next().unwrap();
                        let saved = if saved == "-" { None } else { Some(text(&saved[1..])) };
                        ($m::set_release_notes_seen(&saved, &text(w.next().unwrap())) as u8).to_string()
                    }
                    "release" => {
                        let p = $m::set_release_notes_after_update(flag(&mut w), flag(&mut w));
                        format!("{} {}", p.record as u8, p.show_after_update as u8)
                    }
                    other => panic!("unknown case {other}"),
                }
            }

            pub fn perf(rounds: usize) {
                use std::hint::black_box as bb;
                let saved = owned!($mode, vec![EngineFlag { engine: engine(0), on: false },
                                               EngineFlag { engine: engine(9), on: true }]);
                super::measure(stringify!($name), "engine_map", rounds, 100_000,
                    || $m::engine_enabled_map(bb(&saved)).as_slice().len());
                for count in [0, 32, 2000] {
                    let rows = (0..count).map(|i| account!($mode, engine(i % 10),
                        Some(format!("acct{i}")), Some(engine(i % 10)), engine)).collect::<Vec<_>>();
                    let rows = owned!($mode, rows);
                    super::measure(stringify!($name), &format!("accounts_{count}"), rounds, 5_000,
                        || $m::kept_accounts(bb(&rows)).as_slice().len());
                }
                for count in [0, 16, 64] {
                    let given = (0..count).map(|i| if i % 3 == 0 { "note" } else { "unknown" }.to_owned())
                        .collect::<Vec<_>>();
                    super::measure(stringify!($name), &format!("hidden_{count}"), rounds, 20_000,
                        || $m::hidden_kinds(bb(&given)).as_slice().len());
                }
                let input = ApprovalIn { approval: Approval::Full, consent: true,
                    has_consent: true, saved: Some(Approval::Full), answered: true };
                super::measure(stringify!($name), "approval", rounds, 1_000_000,
                    || $m::approval_plan(bb(input)).noop as usize);
                super::measure(stringify!($name), "consent", rounds, 1_000_000,
                    || $m::consent_plan(bb(true), bb(true), bb(Some(Approval::Ask)), bb(true)) as usize);
                super::measure(stringify!($name), "release", rounds, 1_000_000,
                    || $m::set_release_notes_after_update(bb(true), bb(false)).record as usize);
                let row = owned!($mode, vec![true; 10]);
                super::measure(stringify!($name), "enable", rounds, 1_000_000,
                    || $m::set_engine_enabled(bb(&row), bb(scalar_engine(9)), bb(false)) as usize);
                let auto = AutoIn { cur_on: false, has_on: true, on: true, has_engine: true,
                    engine: engine(2), has_enabled: true, enabled: false };
                super::measure(stringify!($name), "auto_update", rounds, 1_000_000,
                    || $m::auto_update(bb(borrowed!($mode, auto)), bb(&row)).noop as usize);
                let chat = ChatIn { engine_on: true, account_edit: AccountEdit::Keep,
                    account_pickable: true, account_matches: true, account_nonempty: false,
                    had_account: true, removed_login: false, keep_effort: true, keep_speed: false };
                super::measure(stringify!($name), "new_chat_default", rounds, 1_000_000,
                    || $m::set_new_chat_default(bb(borrowed!($mode, chat))).speed as usize);
            }
        }
    };
}

pub mod hand_rows { pub use crate::hand::*; }
mod hand_api { pub use crate::hand::*; pub use crate::hand_rows as rows; }
lane!(reference, hand_api, hand, rows);
#[cfg(all(not(hand_only), not(llvm)))]
mod rust_api { pub use crate::sol::*; pub use crate::sol as rows; }
#[cfg(all(not(hand_only), not(llvm)))]
lane!(port, rust_api, rust, rows);
#[cfg(all(not(hand_only), llvm))]
lane!(port, sol, llvm, pruv_elements);

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Count;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout); }
}
#[global_allocator]
static ALLOCATOR: Count = Count;

fn measure(lane: &str, name: &str, rounds: usize, calls: usize, mut f: impl FnMut() -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let baseline = ALLOCS.load(Relaxed);
        let start = std::time::Instant::now();
        let mut check = 0;
        for _ in 0..calls { check += std::hint::black_box(f()); }
        samples.push((start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - baseline, check));
    }
    samples.sort_unstable();
    let (ns, allocs, check) = samples[rounds / 2];
    println!("{lane} {name} calls={calls} ns={ns} rust_allocs={allocs} check={check}");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|s| s == "perf") {
        let rounds = args[2].parse().unwrap();
        reference::perf(rounds);
        #[cfg(not(hand_only))]
        port::perf(rounds);
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let answer = match args[1].as_str() {
            "hand" => reference::answer(&line),
            #[cfg(not(hand_only))]
            "pruv" => port::answer(&line),
            _ => panic!("unknown lane"),
        };
        println!("{answer}");
    }
}
