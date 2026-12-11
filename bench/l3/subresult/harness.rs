#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<'a, T>(p: &mut Words<'a>, mut read: impl FnMut(&mut Words<'a>) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn show_index(v: Option<usize>) -> String { v.map(|i| i.to_string()).unwrap_or_else(|| "-".into()) }
fn indices(v: &[usize]) -> String { v.iter().map(usize::to_string).collect::<Vec<_>>().join(",") }
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn slots(s: Vec<usize>) -> Vec<usize> { s }
    pub fn output(s: String) -> String { s }
    pub fn index(s: &Option<usize>) -> Option<usize> { *s }
    pub fn index_out(s: Option<usize>) -> Option<usize> { s }
}

#[cfg(llvm)]
mod llvm_scalar {
    use crate::sol::pruv_owned::PruvText;

    pub fn output(s: PruvText) -> String { s.into_string() }
}

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! read_worktrees {
                () => { native::vec(rows(&mut p, |p| rec::Wt {
                    dir: native::text(s(p)), source_root: native::text(s(p)),
                    prep_root: native::option(opt(p).map(native::text)), project_id: native::option(opt(p).map(native::text)),
                })) };
            }
            let approval = |code| match code {
                0 => rec::Approval::Ask, 1 => rec::Approval::Workspace, _ => rec::Approval::Full,
            };
            let kind = |p: &mut Words| match num(p) {
                0 => rec::SenderKind::Ai, 1 => rec::SenderKind::Local, _ => rec::SenderKind::Other,
            };
            macro_rules! read_results {
                () => { native::vec(rows(&mut p, |p| rec::DeliveryRow {
                    id: native::text(s(p)), open: flag(p), index: num(p), chain_count: num(p),
                    approval: approval(num(p)), chain_id: native::text(s(p)),
                    child: flag(p).then(|| rec::ChildSender {
                        kind: kind(p), session_id: native::text(s(p)), turn_id: native::text(s(p)),
                    }),
                    owner: flag(p).then(|| rec::OwnerTurn {
                        sender: flag(p).then(|| rec::OwnerSender { kind: kind(p), scheduled: flag(p) }),
                    }),
                })) };
            }
            macro_rules! approval_label {
                ($a:expr) => { match $a { rec::Approval::Ask => "Ask", rec::Approval::Workspace => "Workspace", rec::Approval::Full => "Full" } };
            }
            match word(&mut p) {
                "earlier" => {
                    let id = opt(&mut p);
                    let at = opt(&mut p);
                    let turns = native::vec(rows(&mut p, |p| rec::TurnRow {
                        id: native::text(s(p)),
                        status: match num(p) {
                            0 => rec::TStatus::Running, 1 => rec::TStatus::Completed,
                            2 => rec::TStatus::Failed, _ => rec::TStatus::Stopped,
                        },
                        no_parent_report: flag(p), completed_at: native::option(opt(p).map(native::text)),
                    }));
                    run!(n, $api::unreported_earlier(black_box(&turns), black_box(&id), black_box(&at)),
                         |v| v.as_slice().iter().map(usize::to_string).collect::<Vec<_>>().join(","))
                }
                "rooms" => {
                    let (h, t, l) = (num(&mut p), num(&mut p), num(&mut p));
                    run!(n, $api::result_rooms(black_box(h), black_box(t), black_box(l)),
                         |v: $api::Rooms| format!("{},{}", v.head, v.tail))
                }
                "clip" => {
                    let (part, room, cut) = (s(&mut p), num(&mut p), s(&mut p));
                    run!(n, $api::clip(black_box(&part), black_box(room), black_box(&cut)),
                         |v| hex(&$conv::output(v)))
                }
                "changed" => {
                    let k = match num(&mut p) {
                        0 => $api::Kind::Done, 1 => $api::Kind::Failed,
                        2 => $api::Kind::Stopped, _ => $api::Kind::Unknown,
                    };
                    let worktree = flag(&mut p);
                    let (turn, earlier) = (rows(&mut p, s), rows(&mut p, s));
                    run!(n, $api::changed_paths(black_box(k), black_box(worktree), black_box(&turn), black_box(&earlier)),
                         |v: Vec<String>| v.iter().map(|p| hex(p)).collect::<Vec<_>>().join(","))
                }
                "append" => {
                    let add = num(&mut p);
                    let slots = rows(&mut p, num);
                    run!(n, $api::with_result(native::slots(slots.clone()), add), |v| indices(v.as_slice()))
                }
                "drop" => {
                    let ids = rows(&mut p, s);
                    let results = native::vec(rows(&mut p, |p| rec::CRow {
                        id: native::text(s(p)), delivered: flag(p), dropped: flag(p),
                    }));
                    run!(n, $api::drop_results(black_box(&results), black_box(&ids)),
                         |v| v.as_slice().iter().map(|&b| if b {'1'} else {'0'}).collect())
                }
                "hold" => {
                    let ids = rows(&mut p, s);
                    let queue = native::vec(rows(&mut p, |p| rec::QRow {
                        id: native::text(s(p)), state: rec::QState::Pending,
                        delivery: native::vec(rows(p, |p| native::text(s(p)))),
                    }));
                    run!(n, $api::hold_for_chain(black_box(&queue), black_box(&ids)),
                         |v| v.as_slice().iter().map(|&b| if b {'1'} else {'0'}).collect())
                }
                "origin" => {
                    let path = s(&mut p);
                    let wts = read_worktrees!();
                    run!(n, $api::origin_path(black_box(&path), black_box(&wts)), |v| hex(&$conv::output(v)))
                }
                "place" => {
                    let req = rec::PlaceReq {
                        has_parent: flag(&mut p), parent_found: flag(&mut p),
                        project_id: native::option(opt(&mut p).map(native::text)),
                        folder_id: native::option(opt(&mut p).map(native::text)), worktree_iso: flag(&mut p),
                    };
                    let parent = rec::ParentRow {
                        folder_id: native::option(opt(&mut p).map(native::text)), folder_known: flag(&mut p),
                        project_id: native::option(opt(&mut p).map(native::text)), project_path: native::text(s(&mut p)),
                    };
                    let path = s(&mut p);
                    let found = native::option(word(&mut p).parse().ok());
                    let wts = read_worktrees!();
                    let projects = native::vec(rows(&mut p, |p| rec::Proj { id: native::text(s(p)), path: native::text(s(p)) }));
                    run!(n, $api::inherited_place(black_box(&req), black_box(&parent), black_box(&path), black_box(&wts),
                            black_box(&projects), black_box(native::index(&found))),
                         |v: $api::Place| format!("{},{}", opt_hex(v.project_id), opt_hex(v.folder_id)))
                }
                "parent" => {
                    let [a,b,c,d,e,f] = std::array::from_fn(|_| flag(&mut p));
                    run!(n, $api::parent_link_for(a,b,c,d,e,f), |v| format!("{v:?}"))
                }
                "sections" => {
                    let asked = flag(&mut p);
                    let kind = match num(&mut p) {
                        0 => $api::Kind::Done, 1 => $api::Kind::Failed, 2 => $api::Kind::Stopped, _ => $api::Kind::Unknown,
                    };
                    let changes = num(&mut p);
                    let earlier = flag(&mut p);
                    let queue = native::vec(rows(&mut p, |p| rec::QRow {
                        id: native::text(String::new()),
                        state: if flag(p) { rec::QState::Held } else { rec::QState::Pending },
                        delivery: native::vec(Vec::new()),
                    }));
                    run!(n, $api::result_sections(asked, &queue, kind, changes, earlier), |v|
                        format!("{},{},{},{},{},{},{}", u8::from(v.user_asked), v.held,
                            show_index(native::index_out(v.first_held)), match v.body { rec::Kind::Done => 0, rec::Kind::Failed => 1, rec::Kind::Stopped => 2, rec::Kind::Unknown => 3 }, v.shown, v.more, u8::from(v.earlier)))
                }
                "delivery_origin" => {
                    let session = s(&mut p);
                    let ids = rows(&mut p, s);
                    let results = read_results!();
                    run!(n, $api::delivery_origin(&results, &ids, &session), |v|
                        format!("{},{},{}", show_index(native::index_out(v.index)), approval_label!(v.approval), v.chain_count))
                }
                "delivery_start" => {
                    let given = native::option(word(&mut p).parse().ok());
                    let first = native::option(word(&mut p).parse().ok());
                    let unknown = flag(&mut p);
                    let base = rec::ApprovalInputs {
                        sender: approval(num(&mut p)), session: approval(num(&mut p)), given_ai: flag(&mut p),
                        given_recorded: word(&mut p).parse().ok().map(approval),
                        restart_recorded: word(&mut p).parse().ok().map(approval),
                    };
                    let held = flag(&mut p);
                    let limit = num(&mut p);
                    let consent = flag(&mut p);
                    let session = s(&mut p);
                    let ids = rows(&mut p, s);
                    let results = read_results!();
                    let sources = native::vec(rows(&mut p, |p| rec::SourceRow {
                        has_source: flag(p), index: num(p), ai: flag(p), chain_count: num(p),
                        approval: approval(num(p)),
                    }));
                    let queued = rows(&mut p, s);
                    // Keep the remaining queue payload in its wire representation. The
                    // compiled membership result determines which hold fields change.
                    let saved = rows(&mut p, |p| (s(p), word(p), word(p), word(p), word(p), num(p)));
                    let queue = native::vec(saved.iter().map(|(id, _, state, _, _, _)| rec::QRow {
                        id: native::text(id.clone()), delivery: native::vec(Vec::new()),
                        state: if *state == hex("held") { rec::QState::Held }
                            else if *state == hex("waiting") { rec::QState::Waiting }
                            else { rec::QState::Pending },
                    }).collect());
                    run!(n, $api::delivery_start(native::index(&given), native::index(&first), unknown,
                            &sources, base, &results, &ids, &session, held, limit, consent),
                        |v| {
                            let decision = if v.hold {
                                let members = $api::hold_for_chain(&queue, &queued);
                                let held = hex("held");
                                let reason = hex("AI 간 지시 사슬 상한에 닿아 멈췄어. 이어서 실행하면 보내.");
                                let key = hex("wireWork.held.chainLimit");
                                let rows: Vec<_> = saved.iter().zip(members.as_slice()).map(
                                    |((_, payload, state, prior_reason, prior_key, prior_held), &marked)| {
                                        let (state, reason, key, held) = if marked {
                                            (held.as_str(), reason.as_str(), key.as_str(), 2)
                                        } else {
                                            (*state, *prior_reason, *prior_key, *prior_held)
                                        };
                                        format!("{payload},{state},{reason},{key},{held}")
                                    }).collect();
                                format!("hold:{}", rows.join(";"))
                            } else {
                                format!("{},{}", show_index(native::index_out(v.origin)), approval_label!(v.approval))
                            };
                            format!("{decision}|{}", show_index(native::index_out(v.approval_lookup)))
                        })
                }
                "owners" => {
                    let ids = rows(&mut p, s);
                    let delegations = native::vec(rows(&mut p, |p| rec::DelegationRow {
                        id: native::text(s(p)), turn_id: native::text(s(p)), direct: flag(p), has_source: flag(p),
                    }));
                    let turns = native::vec(rows(&mut p, |p| rec::OwnerRow {id: native::text(s(p)), has_source: flag(p)}));
                    run!(n, $api::delegation_owners(&ids, &delegations, &turns), |v|
                        format!("{};{};{}", indices(v.owners.as_slice()), indices(v.directs.as_slice()), u8::from(v.unknown)))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, native);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol, llvm_scalar);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
