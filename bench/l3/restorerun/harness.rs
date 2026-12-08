#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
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

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn texts(f: &mut It) -> Vec<String> { let n = count(f); (0..n).map(|_| decode(take(f))).collect() }
fn code(word: &str, words: &[&str]) -> u8 { words.iter().position(|w| *w == word).unwrap_or_else(|| panic!("bad word {word}")) as u8 }

const KINDS: [&str; 3] = ["rewind", "undo", "apply"];
const GROUPS: [&str; 3] = ["restore", "trash", "protect"];
const ACTIONS: [&str; 2] = ["write", "trash"];
const OUTCOMES: [&str; 5] = ["written", "trashed", "skipped", "pending", "unknown"];
const STAGES: [&str; 5] = ["planned", "writing", "done", "failed", "interrupted"];
const RESOLVES: [&str; 3] = ["-", "undone", "redone"];
const WRITTEN: u8 = 0;
const SKIPPED: u8 = 2;
const PENDING: u8 = 3;

// host-neutral rows: enums as codes into the word tables above
#[derive(Clone)]
pub struct HItem { pub path: String, pub group: u8, pub would_do: Option<u8> }
#[derive(Clone, PartialEq, Debug)]
pub struct HRow { pub path: String, pub action: u8, pub outcome: u8, pub reason: Option<String> }
#[derive(Clone)]
pub struct HGot { pub path: String, pub trashed: bool, pub unknown: bool, pub reason: Option<String> }
#[derive(Clone)]
pub struct HMark { pub id: String, pub kind: u8, pub stage: u8, pub target: Option<String> }

fn row(f: &mut It) -> HRow {
    let path = decode(take(f));
    let action = code(take(f), &ACTIONS);
    let outcome = code(take(f), &OUTCOMES);
    HRow { path, action, outcome, reason: option(take(f)) }
}
fn gots(f: &mut It) -> Vec<HGot> {
    let n = count(f);
    (0..n).map(|_| { let path = decode(take(f)); let trashed = flag(take(f)); let unknown = flag(take(f)); HGot { path, trashed, unknown, reason: option(take(f)) } }).collect()
}

struct RunItem { item: HItem, out: String, reason: Option<String>, rel: String }
struct ShownMark { mark: HMark, title: String, after: Option<String>, worktree: Option<String>, counts: [usize; 4] }

enum Case {
    Reuse { ex_session: String, ex_kind: u8, session: String, kind: u8 },
    Run { kept: bool, ok: bool, reason: Option<String>, hash: String, plan_hash: String, overwrite: Vec<String>, items: Vec<RunItem> },
    Settle { timed_out: bool, results: Vec<HRow>, rels: Vec<String>, got: Vec<HGot>, changed: Vec<String> },
    Late { before: bool, closing: bool, claim_ok: bool, snap_ok: bool, old: Option<Vec<String>>, results: Vec<HRow>, rels: Vec<String>, gone: Vec<bool>, got: Vec<HGot> },
    View { results: Vec<HRow> },
    Finish { stage: u8, undo_of: Option<String>, kind: u8, target: Option<String>, op_id: String, marks: Vec<HMark>, resolved: Vec<u8> },
    Mark { op_id: String, kind: u8, target: Option<String>, branch: Option<String>, worktree: Option<String>, stage: u8, title: String, turns: Vec<String>,
           results: Vec<HRow>, marks: Vec<ShownMark> },
    Recover { stages: Vec<u8> },
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "reuse" => {
                let ex_session = decode(take(f)); let ex_kind = code(take(f), &KINDS); let session = decode(take(f));
                Self::Reuse { ex_session, ex_kind, session, kind: code(take(f), &KINDS) }
            }
            "run" => {
                let kept = flag(take(f)); let _dir = decode(take(f)); let ok = flag(take(f)); let reason = option(take(f));
                let hash = decode(take(f)); let plan_hash = decode(take(f)); let overwrite = texts(f); let n = count(f);
                let items = (0..n).map(|_| {
                    let path = decode(take(f)); let group = code(take(f), &GROUPS); let would = take(f);
                    let would_do = (would != "-").then(|| code(would, &ACTIONS));
                    let out = take(f).to_string(); let reason = option(take(f));
                    RunItem { item: HItem { path, group, would_do }, out, reason, rel: decode(take(f)) }
                }).collect();
                Self::Run { kept, ok, reason, hash, plan_hash, overwrite, items }
            }
            "settle" => {
                let timed_out = flag(take(f)); let n = count(f);
                let (mut results, mut rels) = (Vec::new(), Vec::new());
                for _ in 0..n { results.push(row(f)); rels.push(decode(take(f))); }
                let got = gots(f);
                Self::Settle { timed_out, results, rels, got, changed: texts(f) }
            }
            "late" => {
                let before = flag(take(f)); let closing = flag(take(f)); let claim_ok = flag(take(f)); let snap_ok = flag(take(f));
                let old = match take(f) { "-" => None, n => { let n: usize = n.parse().unwrap(); Some((0..n).map(|_| decode(take(f))).collect()) } };
                let n = count(f);
                let (mut results, mut rels, mut gone) = (Vec::new(), Vec::new(), Vec::new());
                for _ in 0..n { results.push(row(f)); rels.push(decode(take(f))); gone.push(flag(take(f))); }
                Self::Late { before, closing, claim_ok, snap_ok, old, results, rels, gone, got: gots(f) }
            }
            "view" => { let n = count(f); Self::View { results: (0..n).map(|_| row(f)).collect() } }
            "finish" => {
                let stage = code(take(f), &STAGES); let undo_of = option(take(f)); let kind = code(take(f), &KINDS); let target = option(take(f));
                let op_id = decode(take(f)); let n = count(f);
                let (mut marks, mut resolved) = (Vec::new(), Vec::new());
                for _ in 0..n {
                    let id = decode(take(f)); let kind = code(take(f), &KINDS); let stage = code(take(f), &STAGES); let target = option(take(f));
                    marks.push(HMark { id, kind, stage, target });
                    resolved.push(code(take(f), &RESOLVES));
                }
                Self::Finish { stage, undo_of, kind, target, op_id, marks, resolved }
            }
            "mark" => {
                let op_id = decode(take(f)); let kind = code(take(f), &KINDS); let target = option(take(f)); let branch = option(take(f));
                let worktree = option(take(f)); let stage = code(take(f), &STAGES); let title = decode(take(f)); let turns = texts(f);
                let n = count(f); let results = (0..n).map(|_| row(f)).collect(); let n = count(f);
                let marks = (0..n).map(|_| {
                    let id = decode(take(f)); let kind = code(take(f), &KINDS); let target = option(take(f)); let title = decode(take(f));
                    let after = option(take(f)); let worktree = option(take(f)); let stage = code(take(f), &STAGES);
                    let counts = [count(f), count(f), count(f), count(f)];
                    ShownMark { mark: HMark { id, kind, stage, target }, title, after, worktree, counts }
                }).collect();
                Self::Mark { op_id, kind, target, branch, worktree, stage, title, turns, results, marks }
            }
            "recover" => { let n = count(f); Self::Recover { stages: (0..n).map(|_| code(take(f), &STAGES)).collect() } }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn oenc(value: &Option<String>) -> String { value.as_deref().map_or("-".into(), encode) }
fn list(xs: &[String]) -> String { std::iter::once(xs.len().to_string()).chain(xs.iter().map(|x| encode(x))).collect::<Vec<_>>().join(" ") }
fn render_row(r: &HRow) -> String {
    format!("{} {} {} {}", encode(&r.path), ACTIONS[r.action as usize], OUTCOMES[r.outcome as usize], oenc(&r.reason))
}
fn render_rows(rs: &[HRow]) -> String { std::iter::once(rs.len().to_string()).chain(rs.iter().map(render_row)).collect::<Vec<_>>().join(" ") }
fn render_view(stage: &str, c: [usize; 4], rs: &[HRow]) -> String {
    let unknown = if c[3] > 0 { c[3].to_string() } else { "-".into() };
    format!("{stage} {} {} {} {unknown} {}", c[0], c[1], c[2], render_rows(rs))
}
fn nonempty(v: &Option<String>) -> Option<String> { v.clone().filter(|s| !s.is_empty()) }

// ---------------------------------------------------------------- lane adapters: lane values in and out; the host flows below are shared.
macro_rules! adapter_rs {
    ($ad:ident, $mm:ident) => {
        mod $ad {
            use super::*;
            use super::$mm as m;
            pub type Items = Vec<m::Item>;
            pub type Rows = Vec<m::FileResult>;
            pub type Gots = Vec<m::Got>;
            pub type Marks = Vec<m::Mark>;
            pub type Bools = Vec<bool>;
            pub type Res = Vec<m::Resolve>;
            pub type LateOut = m::Late;
            fn kind(k: u8) -> m::Kind { [m::Kind::Rewind, m::Kind::Undo, m::Kind::Apply][k as usize] }
            fn stage(s: u8) -> m::Stage { [m::Stage::Planned, m::Stage::Writing, m::Stage::Done, m::Stage::Failed, m::Stage::Interrupted][s as usize] }
            fn stage_code(s: m::Stage) -> u8 { match s { m::Stage::Planned => 0, m::Stage::Writing => 1, m::Stage::Done => 2, m::Stage::Failed => 3, m::Stage::Interrupted => 4 } }
            fn action(a: u8) -> m::Action { if a == 0 { m::Action::Write } else { m::Action::Trash } }
            fn action_code(a: m::Action) -> u8 { match a { m::Action::Write => 0, m::Action::Trash => 1 } }
            fn outcome(o: u8) -> m::Outcome { [m::Outcome::Written, m::Outcome::Trashed, m::Outcome::Skipped, m::Outcome::Pending, m::Outcome::Unknown][o as usize] }
            fn outcome_code(o: m::Outcome) -> u8 { match o { m::Outcome::Written => 0, m::Outcome::Trashed => 1, m::Outcome::Skipped => 2, m::Outcome::Pending => 3, m::Outcome::Unknown => 4 } }
            fn group(g: u8) -> m::Group { [m::Group::Restore, m::Group::Trash, m::Group::Protect][g as usize] }
            fn group_code(g: m::Group) -> u8 { match g { m::Group::Restore => 0, m::Group::Trash => 1, m::Group::Protect => 2 } }
            pub fn items(v: &[HItem]) -> Items { v.iter().map(|i| m::Item { path: i.path.clone(), group: group(i.group), would_do: i.would_do.map(action) }).collect() }
            pub fn items_back(v: &Items) -> Vec<HItem> { v.iter().map(|i| HItem { path: i.path.clone(), group: group_code(i.group), would_do: i.would_do.map(action_code) }).collect() }
            fn row_of(r: &HRow) -> m::FileResult { m::FileResult { path: r.path.clone(), action: action(r.action), outcome: outcome(r.outcome), reason: r.reason.clone() } }
            fn row_back(r: &m::FileResult) -> HRow { HRow { path: r.path.clone(), action: action_code(r.action), outcome: outcome_code(r.outcome), reason: r.reason.clone() } }
            pub fn rows(v: &[HRow]) -> Rows { v.iter().map(row_of).collect() }
            pub fn rows_back(v: &Rows) -> Vec<HRow> { v.iter().map(row_back).collect() }
            pub fn gots(v: &[HGot]) -> Gots { v.iter().map(|g| m::Got { path: g.path.clone(), trashed: g.trashed, unknown: g.unknown, reason: g.reason.clone() }).collect() }
            pub fn marks(v: &[HMark]) -> Marks { v.iter().map(|x| m::Mark { id: x.id.clone(), kind: kind(x.kind), stage: stage(x.stage), target_turn: x.target.clone() }).collect() }
            pub fn bools(v: &[bool]) -> Bools { v.to_vec() }
            pub fn reuse_ok(a: &str, ka: u8, b: &str, kb: u8) -> bool { m::reuse_ok(a, kind(ka), b, kind(kb)) }
            pub fn plan_gate(ok: bool, hash: &str, plan: &str) -> u8 { match m::plan_gate(ok, hash, plan) { m::PlanGate::Refused => 0, m::PlanGate::Changed => 1, m::PlanGate::Go => 2 } }
            pub fn run_work(i: &Items, kept: bool, ov: &Vec<String>) -> Items { m::run_work(i, kept, ov) }
            pub fn action_of(i: &Items, k: usize) -> u8 { action_code(m::action_of(&i[k])) }
            pub fn pending_rows(i: &Items) -> Rows { m::pending_rows(i) }
            pub fn rel_outside(rel: &str) -> bool { m::rel_outside(rel) }
            pub fn outside_skip(path: &str, a: u8) -> HRow { row_back(&m::outside_skip(path, action(a))) }
            pub fn settle(r: &Rows, rels: &Vec<String>, g: &Gots, ch: &Vec<String>, t: bool) -> Rows { m::settle(r, rels, g, ch, t) }
            pub fn late(r: &Rows, rels: &Vec<String>, g: &Gots) -> LateOut { m::late(r, rels, g) }
            pub fn late_back(l: LateOut) -> (Vec<HRow>, bool, bool, Vec<String>) { (rows_back(&l.results), l.moved, l.touched, l.confirmed) }
            pub fn late_paths(old: &Vec<String>, conf: &Vec<String>, del: &Bools) -> Vec<String> { m::late_paths(old, conf, del) }
            pub fn view_counts(r: &Rows) -> [usize; 4] { let c = m::view_counts(r); [c.wrote, c.trashed, c.skipped, c.unknown] }
            pub fn resolve_marks(mk: &Marks, s: u8, undo: &Option<String>, k: u8, target: &Option<String>, op: &str) -> Res {
                m::resolve_marks(mk, stage(s), undo, kind(k), target, op)
            }
            pub fn res_back(r: &Res) -> Vec<u8> { r.iter().map(|x| match x { m::Resolve::Keep => 0, m::Resolve::Undone => 1, m::Resolve::Redone => 2 }).collect() }
            pub fn find_mark(mk: &Marks, op: &str) -> Option<usize> { m::find_mark(mk, op) }
            pub fn after_turn(t: &Vec<String>, b: &Option<String>) -> Option<usize> { m::after_turn(t, b) }
            pub fn mark_title(t: &str) -> &str { m::mark_title(t) }
            pub fn keep_marks(mk: Marks) -> Marks { m::keep_marks(mk) }
            pub fn marks_len(mk: &Marks) -> usize { mk.len() }
            pub fn recover_stage(s: u8) -> u8 { stage_code(m::recover_stage(stage(s))) }
            flows!();
        }
    };
}

// the Lair host flow of each cut, written once over the lane adapter above
macro_rules! flows {
    () => {
        pub fn exec(case: &Case) -> String {
            match case {
                Case::Reuse { ex_session, ex_kind, session, kind } => (if reuse_ok(ex_session, *ex_kind, session, *kind) { "view" } else { "refused" }).into(),
                Case::Run { kept, ok, reason, hash, plan_hash, overwrite, items: plan } => {
                    match plan_gate(*ok, hash, plan_hash) {
                        0 => return format!("error {}", encode(reason.as_deref().unwrap_or("계획을 다시 세우지 못했어."))),
                        1 => return format!("error {}", encode("그사이 바뀌었어. 다시 열어 줘.")),
                        _ => {}
                    }
                    let facts: HashMap<&str, &RunItem> = plan.iter().map(|it| (it.item.path.as_str(), it)).collect();
                    let plan_items: Vec<HItem> = plan.iter().map(|it| it.item.clone()).collect();
                    let work = run_work(&items(&plan_items), *kept, overwrite);
                    let work_rows = items_back(&work);
                    let mut saves = vec![render_rows(&[])];
                    let mut results: Vec<HRow> = Vec::new();
                    let mut pending: Vec<String> = Vec::new();
                    for from in (0..work_rows.len()).step_by(25) {
                        let to = (from + 25).min(work_rows.len());
                        let batch = items(&work_rows[from..to]);
                        let mut saved = results.clone();
                        saved.extend(rows_back(&pending_rows(&batch)));
                        saves.push(render_rows(&saved));
                        for k in 0..batch.len() {
                            let a = action_of(&batch, k);
                            let fact = facts[work_rows[from + k].path.as_str()];
                            let path = fact.item.path.clone();
                            let r = match fact.out.as_str() {
                                "written" => HRow { path, action: a, outcome: WRITTEN, reason: None },
                                "pending" => HRow { path, action: a, outcome: PENDING, reason: None },
                                "skipped" => HRow { path, action: a, outcome: SKIPPED, reason: fact.reason.clone() },
                                "throw" => HRow { path, action: a, outcome: SKIPPED, reason: Some(format!("쓰지 못했어. {}", fact.reason.as_deref().unwrap_or(""))) },
                                other => panic!("bad write outcome {other}"),
                            };
                            if r.outcome == PENDING {
                                if rel_outside(&fact.rel) { results.push(outside_skip(&r.path, a)); continue; }
                                pending.push(fact.rel.clone());
                            }
                            results.push(r);
                        }
                    }
                    saves.push(render_rows(&results));
                    let view = render_view("writing", view_counts(&rows(&results)), &results);
                    let head = format!("{} {} {view}", saves.len(), saves.join(" "));
                    if pending.is_empty() { format!("done {head}") } else { format!("trash {head} {}", list(&pending)) }
                }
                Case::Settle { timed_out, results, rels, got, changed } => {
                    let out = settle(&rows(results), rels, &gots(got), changed, *timed_out);
                    render_view("writing", view_counts(&out), &rows_back(&out))
                }
                Case::Late { before, closing, claim_ok, snap_ok, old, results, rels, gone, got } => {
                    let lane_rows = rows(results);
                    let (out, moved, touched, confirmed) = late_back(late(&lane_rows, rels, &gots(got)));
                    let mut late_list = old.clone();
                    if touched && moved && *before && !*closing && *claim_ok && *snap_ok {
                        let gone_of: HashMap<&str, bool> = results.iter().zip(gone).map(|(r, g)| (r.path.as_str(), *g)).collect();
                        let deleted: Vec<bool> = confirmed.iter().map(|p| gone_of[p.as_str()]).collect();
                        late_list = Some(late_paths(&old.clone().unwrap_or_default(), &confirmed, &bools(&deleted)));
                    }
                    let shown = late_list.as_deref().map_or("-".into(), list);
                    format!("{} {shown}", render_view("done", view_counts(&rows(&out)), &out))
                }
                Case::View { results } => {
                    let c = view_counts(&rows(results));
                    format!("{} {} {} {}", c[0], c[1], c[2], if c[3] > 0 { c[3].to_string() } else { "-".into() })
                }
                Case::Finish { stage, undo_of, kind, target, op_id, marks: list_marks, resolved } => {
                    let verdict = res_back(&resolve_marks(&marks(list_marks), *stage, undo_of, *kind, target, op_id));
                    let shown: Vec<&str> = verdict.iter().zip(resolved).map(|(v, old)| RESOLVES[(if *v == 0 { *old } else { *v }) as usize]).collect();
                    if shown.is_empty() { ".".into() } else { shown.join(" ") }
                }
                Case::Mark { op_id, kind, target, branch, worktree, stage, title, turns, results, marks: rows_in } => {
                    let mut shown: Vec<ShownMark> = rows_in.iter().map(|s| ShownMark { mark: s.mark.clone(), title: s.title.clone(), after: s.after.clone(),
                                                                                       worktree: s.worktree.clone(), counts: s.counts }).collect();
                    let counts = view_counts(&rows(results));
                    let lane_marks = marks(&shown.iter().map(|s| s.mark.clone()).collect::<Vec<_>>());
                    match find_mark(&lane_marks, op_id) {
                        Some(i) => { shown[i].mark.stage = *stage; shown[i].counts = counts; }
                        None => {
                            let after = after_turn(turns, branch).map(|i| turns[i].clone());
                            shown.push(ShownMark { mark: HMark { id: op_id.clone(), kind: *kind, stage: *stage, target: nonempty(target) },
                                                   title: mark_title(title).to_string(), after, worktree: nonempty(worktree), counts });
                        }
                    }
                    let kept = marks_len(&keep_marks(marks(&shown.iter().map(|s| s.mark.clone()).collect::<Vec<_>>())));
                    shown.drain(..shown.len() - kept);
                    let mut out = vec![shown.len().to_string()];
                    for s in &shown {
                        out.push(format!("{} {} {} {} {} {} {} {} {} {} {}", encode(&s.mark.id), KINDS[s.mark.kind as usize], oenc(&s.mark.target), encode(&s.title),
                                         oenc(&s.after), oenc(&s.worktree), STAGES[s.mark.stage as usize], s.counts[0], s.counts[1], s.counts[2], s.counts[3]));
                    }
                    out.join(" ")
                }
                Case::Recover { stages } => {
                    let shown: Vec<String> = stages.iter().map(|&s| {
                        let next = recover_stage(s);
                        let error = match (s == next, next) { (false, 3) => encode("앱이 끝나 시작하지 못했어."), (false, 4) => encode("앱이 끝나 되돌리기가 끝나지 않았어."),
                                                              (false, _) => panic!("unexpected recover stage"), (true, _) => "-".into() };
                        format!("{} {error}", STAGES[next as usize])
                    }).collect();
                    if shown.is_empty() { ".".into() } else { shown.join(" ") }
                }
            }
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol as m;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    pub type Items = PruvOwned<e::Item>;
    pub type Rows = PruvOwned<e::FileResult>;
    pub type Gots = PruvOwned<e::Got>;
    pub type Marks = PruvOwned<e::Mark>;
    pub type Bools = PruvOwned<bool>;
    pub type Res = PruvOwned<e::Resolve>;
    pub type LateOut = e::Late;
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn os(x: &Option<String>) -> O<PruvText> { match x { Some(v) => O::Some(s(v)), None => O::None } }
    fn back(x: &O<PruvText>) -> Option<String> { match x { O::Some(v) => Some(v.as_str().to_string()), O::None => None } }
    fn opt<T>(v: O<T>) -> Option<T> { match v { O::Some(x) => Some(x), O::None => None } }
    fn owned<T: super::sol::pruv_owned::PruvElement, U>(v: &[U], f: impl Fn(&U) -> T) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(v.len().max(1));
        for x in v { out.push(f(x)); }
        out
    }
    fn kind(k: u8) -> m::Kind { [m::Kind::Rewind, m::Kind::Undo, m::Kind::Apply][k as usize] }
    fn ekind(k: u8) -> e::Kind { match k { 0 => e::Kind::Rewind, 1 => e::Kind::Undo, _ => e::Kind::Apply } }
    fn stage(x: u8) -> m::Stage { [m::Stage::Planned, m::Stage::Writing, m::Stage::Done, m::Stage::Failed, m::Stage::Interrupted][x as usize] }
    fn estage(x: u8) -> e::Stage { match x { 0 => e::Stage::Planned, 1 => e::Stage::Writing, 2 => e::Stage::Done, 3 => e::Stage::Failed, _ => e::Stage::Interrupted } }
    fn stage_code(x: m::Stage) -> u8 { match x { m::Stage::Planned => 0, m::Stage::Writing => 1, m::Stage::Done => 2, m::Stage::Failed => 3, m::Stage::Interrupted => 4 } }
    fn action(a: u8) -> m::Action { if a == 0 { m::Action::Write } else { m::Action::Trash } }
    fn eaction(a: u8) -> e::Action { if a == 0 { e::Action::Write } else { e::Action::Trash } }
    fn eaction_code(a: &e::Action) -> u8 { match a { e::Action::Write => 0, e::Action::Trash => 1 } }
    fn eoutcome(o: u8) -> e::Outcome { match o { 0 => e::Outcome::Written, 1 => e::Outcome::Trashed, 2 => e::Outcome::Skipped, 3 => e::Outcome::Pending, _ => e::Outcome::Unknown } }
    fn eoutcome_code(o: &e::Outcome) -> u8 { match o { e::Outcome::Written => 0, e::Outcome::Trashed => 1, e::Outcome::Skipped => 2, e::Outcome::Pending => 3, e::Outcome::Unknown => 4 } }
    fn egroup(g: u8) -> e::Group { match g { 0 => e::Group::Restore, 1 => e::Group::Trash, _ => e::Group::Protect } }
    fn egroup_code(g: &e::Group) -> u8 { match g { e::Group::Restore => 0, e::Group::Trash => 1, e::Group::Protect => 2 } }
    pub fn items(v: &[HItem]) -> Items {
        owned(v, |i| e::Item { path: s(&i.path), group: egroup(i.group), would_do: match i.would_do { Some(a) => O::Some(eaction(a)), None => O::None } })
    }
    pub fn items_back(v: &Items) -> Vec<HItem> {
        v.as_slice().iter().map(|i| HItem { path: i.path.as_str().to_string(), group: egroup_code(&i.group),
                                            would_do: match &i.would_do { O::Some(a) => Some(eaction_code(a)), O::None => None } }).collect()
    }
    fn row_of(r: &HRow) -> e::FileResult { e::FileResult { path: s(&r.path), action: eaction(r.action), outcome: eoutcome(r.outcome), reason: os(&r.reason) } }
    fn row_back(r: &e::FileResult) -> HRow { HRow { path: r.path.as_str().to_string(), action: eaction_code(&r.action), outcome: eoutcome_code(&r.outcome), reason: back(&r.reason) } }
    pub fn rows(v: &[HRow]) -> Rows { owned(v, row_of) }
    pub fn rows_back(v: &Rows) -> Vec<HRow> { v.as_slice().iter().map(row_back).collect() }
    pub fn gots(v: &[HGot]) -> Gots { owned(v, |g| e::Got { path: s(&g.path), trashed: g.trashed, unknown: g.unknown, reason: os(&g.reason) }) }
    pub fn marks(v: &[HMark]) -> Marks { owned(v, |x| e::Mark { id: s(&x.id), kind: ekind(x.kind), stage: estage(x.stage), target_turn: os(&x.target) }) }
    pub fn bools(v: &[bool]) -> Bools { owned(v, |b| *b) }
    pub fn reuse_ok(a: &str, ka: u8, b: &str, kb: u8) -> bool { m::reuse_ok(a, kind(ka), b, kind(kb)) }
    pub fn plan_gate(ok: bool, hash: &str, plan: &str) -> u8 { match m::plan_gate(ok, hash, plan) { m::PlanGate::Refused => 0, m::PlanGate::Changed => 1, m::PlanGate::Go => 2 } }
    pub fn run_work(i: &Items, kept: bool, ov: &Vec<String>) -> Items { m::run_work(i, kept, ov) }
    pub fn action_of(i: &Items, k: usize) -> u8 { match m::action_of(&i.as_slice()[k]) { m::Action::Write => 0, m::Action::Trash => 1 } }
    pub fn pending_rows(i: &Items) -> Rows { m::pending_rows(i) }
    pub fn rel_outside(rel: &str) -> bool { m::rel_outside(rel) }
    pub fn outside_skip(path: &str, a: u8) -> HRow { row_back(&m::outside_skip(path, action(a))) }
    pub fn settle(r: &Rows, rels: &Vec<String>, g: &Gots, ch: &Vec<String>, t: bool) -> Rows { m::settle(r, rels, g, ch, t) }
    pub fn late(r: &Rows, rels: &Vec<String>, g: &Gots) -> LateOut { m::late(r, rels, g) }
    pub fn late_back(l: LateOut) -> (Vec<HRow>, bool, bool, Vec<String>) {
        (rows_back(&l.results), l.moved, l.touched, l.confirmed.as_slice().iter().map(|p| p.as_str().to_string()).collect())
    }
    pub fn late_paths(old: &Vec<String>, conf: &Vec<String>, del: &Bools) -> Vec<String> { m::late_paths(old, conf, del) }
    pub fn view_counts(r: &Rows) -> [usize; 4] { let c = m::view_counts(r); [c.wrote, c.trashed, c.skipped, c.unknown] }
    pub fn resolve_marks(mk: &Marks, st: u8, undo: &Option<String>, k: u8, target: &Option<String>, op: &str) -> Res { m::resolve_marks(mk, stage(st), undo, kind(k), target, op) }
    pub fn res_back(r: &Res) -> Vec<u8> { r.as_slice().iter().map(|x| match x { e::Resolve::Keep => 0, e::Resolve::Undone => 1, e::Resolve::Redone => 2 }).collect() }
    pub fn find_mark(mk: &Marks, op: &str) -> Option<usize> { opt(m::find_mark(mk, op)) }
    pub fn after_turn(t: &Vec<String>, b: &Option<String>) -> Option<usize> { opt(m::after_turn(t, b)) }
    pub fn mark_title(t: &str) -> &str { m::mark_title(t) }
    pub fn keep_marks(mk: Marks) -> Marks { m::keep_marks(mk) }
    pub fn marks_len(mk: &Marks) -> usize { mk.len() }
    pub fn recover_stage(x: u8) -> u8 { stage_code(m::recover_stage(stage(x))) }
    flows!();
}

// ---------------------------------------------------------------- perf cells (smoke): each cell times one port entry on lane values built outside the loop
fn cell_items(n: usize) -> (Vec<HItem>, Vec<String>) {
    let items: Vec<HItem> = (0..n).map(|i| HItem { path: format!("src/module{}/file{i}.ts", i % 97), group: if i % 10 < 3 { 2 } else if i % 10 == 3 { 1 } else { 0 },
                                                   would_do: if i % 4 == 0 { Some(0) } else if i % 7 == 0 { Some(1) } else { None } }).collect();
    let overwrite = items.iter().filter(|it| it.group == 2).step_by(2).map(|it| it.path.clone()).collect();
    (items, overwrite)
}
fn cell_rows(n: usize, outcome: u8) -> (Vec<HRow>, Vec<String>, Vec<HGot>, Vec<String>) {
    let rows: Vec<HRow> = (0..n).map(|i| HRow { path: format!("src/module{}/file{i}.ts", i % 97), action: 1, outcome: if i % 9 == 0 { 0 } else { outcome }, reason: None }).collect();
    let rels: Vec<String> = rows.iter().map(|r| r.path.clone()).collect();
    let got = rels.iter().enumerate().filter(|(i, _)| i % 5 != 4).map(|(i, p)| HGot { path: p.clone(), trashed: i % 5 < 2, unknown: i % 5 == 2,
                                                                                         reason: (i % 5 == 3).then(|| "EACCES".to_string()) }).collect();
    let changed = rels.iter().step_by(11).cloned().collect();
    (rows, rels, got, changed)
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| match name {
            "run_work_M" => { let (it, ov) = cell_items(100000); let i = $a::items(&it); bench(lane, name, rounds, calls, || { black_box($a::run_work(black_box(&i), false, &ov)); }); }
            "settle_M" | "settle_L" => {
                let (r, rels, g, ch) = cell_rows(if name == "settle_M" { 100000 } else { 1000000 }, PENDING);
                let (r, g) = ($a::rows(&r), $a::gots(&g));
                bench(lane, name, rounds, calls, || { black_box($a::settle(black_box(&r), &rels, &g, &ch, false)); });
            }
            "late_M" => {
                let (r, rels, g, _) = cell_rows(100000, 4);
                let (r, g) = ($a::rows(&r), $a::gots(&g));
                bench(lane, name, rounds, calls, || { black_box($a::late(black_box(&r), &rels, &g)); });
            }
            "view_counts_M" => {
                let (r, ..) = cell_rows(1000000, 1);
                let r = $a::rows(&r);
                bench(lane, name, rounds, calls, || { black_box($a::view_counts(black_box(&r))); });
            }
            "resolve_marks_M" => {
                let hm: Vec<HMark> = (0..20).map(|i| HMark { id: format!("op-{i:04}-0000-4000-8000-000000000000"), kind: (i % 3) as u8, stage: (i % 5) as u8,
                                                            target: (i % 4 != 0).then(|| format!("turn-{}", i % 6)) }).collect();
                let mk = $a::marks(&hm);
                let (undo, target) = (Some("op-0007-0000-4000-8000-000000000000".to_string()), Some("turn-2".to_string()));
                bench(lane, name, rounds, calls, || { black_box($a::resolve_marks(black_box(&mk), 2, &undo, 0, &target, "op-new")); });
            }
            "reuse_ok_tiny" => bench(lane, name, rounds, calls, || { black_box($a::reuse_ok(black_box("session-a1"), 0, black_box("session-a1"), black_box(0))); }),
            "recover_stage_tiny" => bench(lane, name, rounds, calls, || { black_box($a::recover_stage(black_box(1))); }),
            other => panic!("unknown cell {other}"),
        }
    }};
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", encode(&ad_hand::exec(&case)), encode(&ad_sol::exec(&case)));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") { (perf_cells!(ad_hand))(cell_name, "hand", rounds, calls); }
            if selected.is_none() || selected == Some("pruv") { (perf_cells!(ad_sol))(cell_name, "pruv", rounds, calls); }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
