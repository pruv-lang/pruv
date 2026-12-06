#![allow(dead_code, unused_imports)]
// LMAP-QS harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> <hand|pruv>` times one lane.
// Both lanes read the same parsed hand `Turn` trees (the host's job: JSON, existsSync, labels stay outside). The Pruv
// lane gets them flattened into row Vecs plus one text pool (README "Shape", LMAPQS-G1, G3) through the glue run.py
// pastes below (Vec<sol::T> on rs/rust, PruvOwned<sol::pruv_elements::T> on rs/llvm); flattening is outside the timing.
// Case text tokens are hex ('-' for empty). Strings parsed from a case line are leaked so the hand structs can borrow
// them for the whole run (a test harness; the leak is a few MB at most).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use hand::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }

fn hx(b: &[u8]) -> String { if b.is_empty() { return "-".to_string(); } b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn leak(s: String) -> &'static str { Box::leak(s.into_boxed_str()) }

// ---------------------------------------------------------------- labels (run.py writes them from labels.json)
@LABELS@

// ---------------------------------------------------------------- enum codes (harness-only, LMAPQL-G1)
fn status_of(c: i64) -> Status { match c { 0 => Status::Completed, 1 => Status::Interrupted, 2 => Status::Failed, 3 => Status::Unknown, _ => Status::Other } }
fn status_code(s: Status) -> i64 { match s { Status::Completed => 0, Status::Interrupted => 1, Status::Failed => 2, Status::Unknown => 3, Status::Other => 4 } }
fn steer_of(c: i64) -> SteerStatus { match c { 0 => SteerStatus::Sending, 1 => SteerStatus::Accepted, 2 => SteerStatus::Delivered, 3 => SteerStatus::Unknown, _ => SteerStatus::Other } }
fn steer_code(s: SteerStatus) -> i64 { match s { SteerStatus::Sending => 0, SteerStatus::Accepted => 1, SteerStatus::Delivered => 2, SteerStatus::Unknown => 3, SteerStatus::Other => 4 } }
fn tool_of(c: i64) -> ToolStatus { match c { 1 => ToolStatus::Declined, 2 => ToolStatus::Failed, _ => ToolStatus::Done } }
fn tool_code(s: ToolStatus) -> i64 { match s { ToolStatus::Done => 0, ToolStatus::Declined => 1, ToolStatus::Failed => 2 } }
fn akind_of(c: i64) -> ApprovalKind {
    match c { 0 => ApprovalKind::Question, 1 => ApprovalKind::Command, 2 => ApprovalKind::BrowserOrigin, 3 => ApprovalKind::BrowserHandoff,
        4 => ApprovalKind::McpTool, 5 => ApprovalKind::Elicitation, _ => ApprovalKind::Other }
}
fn akind_code(k: ApprovalKind) -> i64 {
    match k { ApprovalKind::Question => 0, ApprovalKind::Command => 1, ApprovalKind::BrowserOrigin => 2, ApprovalKind::BrowserHandoff => 3,
        ApprovalKind::McpTool => 4, ApprovalKind::Elicitation => 5, ApprovalKind::Other => 6 }
}
fn astatus_of(c: i64) -> ApprovalStatus { match c { 0 => ApprovalStatus::Pending, 1 => ApprovalStatus::Accepted, 2 => ApprovalStatus::Declined, 3 => ApprovalStatus::Expired, _ => ApprovalStatus::Other } }
fn astatus_code(s: ApprovalStatus) -> i64 { match s { ApprovalStatus::Pending => 0, ApprovalStatus::Accepted => 1, ApprovalStatus::Declined => 2, ApprovalStatus::Expired => 3, ApprovalStatus::Other => 4 } }
fn change_of(c: i64) -> ChangeKind { match c { 0 => ChangeKind::Added, 1 => ChangeKind::Deleted, 2 => ChangeKind::Renamed, _ => ChangeKind::Modified } }
fn change_code(k: ChangeKind) -> i64 { match k { ChangeKind::Added => 0, ChangeKind::Deleted => 1, ChangeKind::Renamed => 2, ChangeKind::Modified => 3 } }

// ---------------------------------------------------------------- the Pruv lane's glue (run.py pastes it)
/// a Pruv String result back to a Rust String (O(1) adopt on rs/llvm)
trait Back { fn back(self) -> String; }
impl Back for String { fn back(self) -> String { self } }
@SOLGLUE@

/// The hand turn tree flattened into the Pruv rows (README "Shape"): ranges `[lo, hi)`, enum codes, one text pool whose
/// index 0 is "" (prompt, reply, steer text and attachment path are pool indices; LMAPQS-G3).
struct Flat {
    turns: L<el::TurnRow>, texts: Vec<String>, atts: L<el::AttRow>, refs: L<el::RefRow>, steers: L<el::SteerRow>,
    approvals: L<el::ApprovalRow>, questions: L<el::QuestionRow>, tools: L<el::ToolRow>, changes: L<el::ChangeRow>, items: Vec<String>,
}
fn put(texts: &mut Vec<String>, t: &str) -> i64 { texts.push(t.to_string()); (texts.len() - 1) as i64 }
fn flatten(ts: &[Turn]) -> Flat {
    let mut texts = vec![String::new()];
    let (mut turns, mut atts, mut refs, mut steers, mut approvals, mut questions, mut tools, mut changes, mut items) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::<String>::new());
    for t in ts {
        let prompt = put(&mut texts, t.prompt);
        let reply = put(&mut texts, t.reply);
        let att_lo = atts.len() as i64;
        for a in &t.attachments {
            let path = put(&mut texts, a.path);
            atts.push(el::AttRow { name: s(a.name), path, copy: a.mode == FileMode::Copy, gone: a.gone });
        }
        let ref_lo = refs.len() as i64;
        for r in &t.chat_refs { refs.push(el::RefRow { title: s(r.title), missing: r.missing }); }
        let steer_lo = steers.len() as i64;
        for st in &t.steers {
            let text = put(&mut texts, st.text);
            steers.push(el::SteerRow { status: steer_code(st.status), cancelled: st.cancelled, delivery: st.delivery, text, clip_notice: s(st.clip_notice) });
        }
        let appr_lo = approvals.len() as i64;
        for a in &t.approvals {
            let q_lo = questions.len() as i64;
            for q in &a.questions {
                questions.push(el::QuestionRow { question: s(q.question), has_answer: q.answer.is_some(), answer: s(q.answer.unwrap_or("")) });
            }
            approvals.push(el::ApprovalRow { kind: akind_code(a.kind), name: s(a.name), status: astatus_code(a.status), auto: a.auto,
                target: s(a.target), q_lo, q_hi: questions.len() as i64 });
        }
        let tool_lo = tools.len() as i64;
        for x in &t.activity {
            tools.push(el::ToolRow { kind: s(x.kind), title: s(x.title), status: tool_code(x.status), has_detail: x.detail.is_some(), detail: s(x.detail.unwrap_or("")) });
        }
        let change_lo = changes.len() as i64;
        for c in &t.changes { changes.push(el::ChangeRow { path: s(c.path), kind: change_code(c.kind), added: c.added as i64, removed: c.removed as i64 }); }
        let mut range = |v: &[&str]| { let lo = items.len() as i64; items.extend(v.iter().map(|x| x.to_string())); (lo, items.len() as i64) };
        let (rv, ru, rr) = match &t.report {
            Some(r) => (range(&r.verified), range(&r.unverified), range(&r.remaining)),
            None => ((0, 0), (0, 0), (0, 0)),
        };
        turns.push(el::TurnRow { prompt, reply, clip_notice: s(t.clip_notice), has_delivery: t.delivery.is_some(), delivery: t.delivery.unwrap_or(0) as i64,
            att_lo, att_hi: atts.len() as i64, ref_lo, ref_hi: refs.len() as i64, steer_lo, steer_hi: steers.len() as i64,
            app_exit: t.app_exit, dispatch_pending: t.dispatch_pending, status: status_code(t.status), has_error: t.error.is_some(),
            error: s(t.error.unwrap_or("")), has_engine: t.engine.is_some(), engine: s(t.engine.unwrap_or("")),
            appr_lo, appr_hi: approvals.len() as i64, tool_lo, tool_hi: tools.len() as i64, change_lo, change_hi: changes.len() as i64,
            changes_dropped: t.changes_dropped as i64, has_report: t.report.is_some(), ver_lo: rv.0, ver_hi: rv.1, unv_lo: ru.0, unv_hi: ru.1,
            rem_lo: rr.0, rem_hi: rr.1 });
    }
    Flat { turns: lst(turns), texts, atts: lst(atts), refs: lst(refs), steers: lst(steers), approvals: lst(approvals), questions: lst(questions),
        tools: lst(tools), changes: lst(changes), items }
}
fn flat_docs(docs: &[Doc]) -> L<el::DocRow> {
    lst(docs.iter().map(|d| el::DocRow { name: s(d.name), path: s(d.path), result: d.source == DocSource::Result, copy: d.mode == FileMode::Copy, gone: d.gone }).collect())
}

struct SolSource { has: bool, engine: &'static str, after: i64, text: &'static str, summary: bool, skipped: i64 }
fn sol_build(f: &Flat, lb: &L<el::Labels>, delta: bool, src: &SolSource, unknown: &str) -> Option<String> {
    sol::build_handoff(&f.turns, &f.texts, &f.atts, &f.refs, &f.steers, &f.approvals, &f.questions, &f.tools, &f.changes, &f.items, lb,
        delta, src.has, src.engine, src.after, src.text, src.summary, src.skipped, unknown)
}
fn sol_turn_block(f: &Flat, lb: &L<el::Labels>, unknown: &str) -> String {
    sol::turn_block(&f.turns, &f.texts, &f.atts, &f.refs, &f.steers, &f.approvals, &f.questions, &f.tools, &f.changes, &f.items, lb, unknown).back()
}
fn sol_retained(f: &Flat, lb: &L<el::Labels>) -> String { sol::retained_lines(&f.turns, &f.texts, &f.atts, &f.steers, lb).back() }
fn sol_user_text(f: &Flat) -> String { sol::turn_user_text(&f.turns, &f.texts, &f.steers).back() }

/// the hand `Retained` as buildHandoff's retained zone text (what the Pruv entry returns)
fn zone(r: &Retained, l: &Labels) -> String {
    if r.decisions.is_empty() && r.files.is_empty() { return String::new(); }
    let lines: Vec<&str> = r.decisions.iter().chain(r.files.iter()).map(String::as_str).collect();
    format!("{}\n{}\n\n", l.retained_head, lines.join("\n"))
}

// ---------------------------------------------------------------- parsing one case line
struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn text(&mut self) -> &'static str { leak(unhex(self.next())) }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn n(&mut self) -> usize { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.next() == "1" }
    fn opt_text(&mut self) -> Option<&'static str> { let h = self.flag(); let v = self.text(); if h { Some(v) } else { None } }
    fn texts(&mut self) -> Vec<&'static str> { let n = self.n(); (0..n).map(|_| self.text()).collect() }
    fn turn(&mut self) -> Turn<'static> {
        let prompt = self.text();
        let n = self.n();
        let attachments = (0..n).map(|_| {
            let (name, path) = (self.text(), self.text());
            let mode = if self.flag() { FileMode::Copy } else { FileMode::Reference };
            Attachment { name, path, mode, gone: self.flag() }
        }).collect();
        let clip_notice = self.text();
        let hd = self.flag();
        let dv = self.n();
        let delivery = if hd { Some(dv) } else { None };
        let n = self.n();
        let chat_refs = (0..n).map(|_| { let title = self.text(); ChatRef { title, missing: self.flag() } }).collect();
        let n = self.n();
        let steers = (0..n).map(|_| {
            let (status, cancelled, delivery) = (steer_of(self.int()), self.flag(), self.flag());
            Steer { status, cancelled, delivery, text: self.text(), clip_notice: self.text() }
        }).collect();
        let (app_exit, dispatch_pending, status) = (self.flag(), self.flag(), status_of(self.int()));
        let error = self.opt_text();
        let reply = self.text();
        let engine = self.opt_text();
        let n = self.n();
        let approvals = (0..n).map(|_| {
            let (kind, name, status, auto, target) = (akind_of(self.int()), self.text(), astatus_of(self.int()), self.flag(), self.text());
            let nq = self.n();
            let questions = (0..nq).map(|_| { let question = self.text(); Question { question, answer: self.opt_text() } }).collect();
            Approval { kind, name, status, auto, target, questions }
        }).collect();
        let n = self.n();
        let activity = (0..n).map(|_| {
            let (kind, title, status) = (self.text(), self.text(), tool_of(self.int()));
            Tool { kind, title, status, detail: self.opt_text() }
        }).collect();
        let n = self.n();
        let changes = (0..n).map(|_| {
            let (path, kind) = (self.text(), change_of(self.int()));
            Change { path, kind, added: self.int() as u64, removed: self.int() as u64 }
        }).collect();
        let changes_dropped = self.n();
        let report = if self.flag() { Some(Report { verified: self.texts(), unverified: self.texts(), remaining: self.texts() }) } else { None };
        Turn { prompt, attachments, clip_notice, delivery, chat_refs, steers, app_exit, dispatch_pending, status, error, reply, engine,
            approvals, activity, changes, changes_dropped, report }
    }
    fn turns(&mut self) -> Vec<Turn<'static>> { let n = self.n(); (0..n).map(|_| self.turn()).collect() }
}

fn run_case(line: &str, l: &Labels, lb: &L<el::Labels>) -> (String, String) {
    let mut t = Toks { t: line.split(' ').collect(), k: 0 };
    match t.next() {
        "B" => {
            let (delta, has_source, engine, after, text, summary, skipped) = (t.flag(), t.flag(), t.text(), t.int(), t.text(), t.flag(), t.int());
            let unknown = t.text();
            let turns = t.turns();
            let mode = if delta { Mode::Delta } else { Mode::Full };
            let src = Source { engine, after_index: after.max(0) as usize, text, summary, skipped: skipped as usize };
            // TS `source.afterIndex >= 0`: a negative index is the same as no source (README "Shape")
            let hs = if has_source && after >= 0 { Some(&src) } else { None };
            let h = match hand::build_handoff(&turns, mode, l, hs, unknown) { Ok(x) => hx(x.as_bytes()), Err(TooLarge) => "TOO_LARGE".to_string() };
            let f = flatten(&turns);
            let ss = SolSource { has: has_source, engine, after, text, summary, skipped };
            let p = match sol_build(&f, lb, delta, &ss, unknown) { Some(x) => hx(x.as_bytes()), None => "TOO_LARGE".to_string() };
            (h, p)
        }
        "T" => {
            let unknown = t.text();
            let turn = t.turn();
            let f = flatten(std::slice::from_ref(&turn));
            (hx(hand::turn_block(&turn, unknown, l).as_bytes()), hx(sol_turn_block(&f, lb, unknown).as_bytes()))
        }
        "C" => {
            let (block, limit) = (t.text(), t.n());
            (hx(hand::clip(block, limit, l).as_bytes()), hx(sol::clip(block, limit as i64, lb).back().as_bytes()))
        }
        "R" => {
            let turns = t.turns();
            let f = flatten(&turns);
            (hx(zone(&hand::retained_lines(&turns, l), l).as_bytes()), hx(sol_retained(&f, lb).as_bytes()))
        }
        "U" => {
            let turn = t.turn();
            let f = flatten(std::slice::from_ref(&turn));
            (hx(hand::turn_user_text(turn.prompt, &turn.steers).as_bytes()), hx(sol_user_text(&f).as_bytes()))
        }
        "D" => {
            let new_work = t.flag();
            let n = t.n();
            let docs: Vec<Doc> = (0..n).map(|_| {
                let (name, path) = (t.text(), t.text());
                let source = if t.flag() { DocSource::Result } else { DocSource::Attachment };
                let mode = if t.flag() { FileMode::Copy } else { FileMode::Reference };
                Doc { name, path, source, mode, gone: t.flag() }
            }).collect();
            let yes = |x: bool| (if x { "1" } else { "0" }).to_string();
            (yes(hand::restart_documents_fit(&docs, new_work, l)), yes(sol::restart_documents_fit(&flat_docs(&docs), new_work, lb)))
        }
        p => panic!("bad case {p}"),
    }
}

// ---------------------------------------------------------------- perf
/// a turn of an ordinary long chat: a prompt with a decision line every 9th turn, a reply of ~1.5 KB, some steers,
/// attachments, tools, changes and a report; Korean text in a third of the turns
fn perf_turn(k: usize) -> Turn<'static> {
    let ko = k % 3 == 0;
    let mut prompt = if ko { format!("요청 {k}: 설정 화면의 저장 버튼 동작을 고쳐 줘. 경로는 src/ui/settings-{}.tsx 야.", k % 17) }
        else { format!("Request {k}: fix the save button on the settings page; the file is src/ui/settings-{}.tsx.", k % 17) };
    if k % 9 == 0 { prompt.push_str(&format!("\nDECISION: keep the old API for module {} until the migration ends.", k % 40)); }
    if k % 13 == 0 { prompt.push_str("\n이 폴더 밖은 건드리지 마."); }
    let mut reply = String::new();
    for p in 0..6 {
        reply.push_str(&format!("Step {p} of turn {k}: read the component, traced the handler, changed the state update and ran the unit tests; \
            all {} tests passed and the save button now writes the form once.\n", 40 + p));
    }
    if k % 11 == 0 { reply.push_str(&format!("배포 순서는 A 다음 B로 확정 ({}).\n", k % 30)); }
    let attachments = if k % 4 == 0 {
        vec![Attachment { name: leak(format!("shot-{k}.png")), path: leak(format!("/Users/me/Desktop/shot-{}.png", k % 150)), mode: if k % 8 == 0 { FileMode::Copy } else { FileMode::Reference }, gone: k % 16 == 0 }]
    } else { vec![] };
    let steers = if k % 5 == 0 {
        vec![Steer { status: SteerStatus::Accepted, cancelled: false, delivery: false, text: leak(format!("also check the cancel button ({k})")), clip_notice: "" },
             Steer { status: SteerStatus::Sending, cancelled: false, delivery: false, text: "pending", clip_notice: "" }]
    } else { vec![] };
    let activity = (0..(k % 6)).map(|j| Tool { kind: ["command", "file-change", "tool", "reasoning"][j % 4], title: leak(format!("npm test -- settings {j}")),
        status: if j == 2 { ToolStatus::Failed } else { ToolStatus::Done }, detail: if j % 2 == 0 { Some("ok   42 passed\n0 failed") } else { None } }).collect();
    let changes = (0..(k % 4)).map(|j| Change { path: leak(format!("src/ui/settings-{j}.tsx")), kind: ChangeKind::Modified, added: (j * 7) as u64, removed: j as u64 }).collect();
    let approvals = if k % 7 == 0 {
        vec![Approval { kind: ApprovalKind::Command, name: "command", status: ApprovalStatus::Accepted, auto: true, target: "npm test", questions: vec![] }]
    } else { vec![] };
    Turn { prompt: leak(prompt), attachments, clip_notice: "", delivery: None, chat_refs: vec![], steers, app_exit: false, dispatch_pending: false,
        status: Status::Completed, error: None, reply: leak(reply), engine: Some(if k % 2 == 0 { "Claude" } else { "Codex" }), approvals, activity, changes,
        changes_dropped: 0, report: if k % 3 == 1 { Some(Report { verified: vec!["unit tests"], unverified: vec![], remaining: vec!["deploy"] }) } else { None } }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Cell { name: String, run: Box<dyn Fn() -> u64> }

fn cells(lane_sol: bool, n: usize) -> Vec<Cell> {
    let l: &'static Labels = Box::leak(Box::new(hand_labels()));
    let lb: &'static L<el::Labels> = Box::leak(Box::new(lst(vec![sol_labels()])));
    let turns: &'static Vec<Turn> = Box::leak(Box::new((0..n).map(perf_turn).collect()));
    let flat: &'static Flat = Box::leak(Box::new(flatten(turns)));
    let tiny: &'static Turn = Box::leak(Box::new(perf_turn(10)));
    let tiny_flat: &'static Flat = Box::leak(Box::new(flatten(std::slice::from_ref(tiny))));
    // clip: n * 512 bytes (L = 2000 -> 1 MiB), mixed ASCII and Korean lines
    let mut b = String::with_capacity(n * 512 + 128);
    let mut i = 0;
    while b.len() < n * 512 { b.push_str(if i % 3 == 0 { "한글 줄의 내용이 이어진다 — 끝.\n" } else { "an ASCII line of the reply with some words.\n" }); i += 1; }
    let block: &'static str = leak(b);
    let src: &'static Source = Box::leak(Box::new(Source { engine: "Claude", after_index: n / 2, text: leak("## Goal\nfix the settings page\n".repeat(200)), summary: true, skipped: 3 }));
    let ss: &'static SolSource = Box::leak(Box::new(SolSource { has: true, engine: src.engine, after: src.after_index as i64, text: src.text, summary: true, skipped: 3 }));
    let none: &'static SolSource = Box::leak(Box::new(SolSource { has: false, engine: "", after: 0, text: "", summary: false, skipped: 0 }));
    let mut v: Vec<Cell> = Vec::new();
    if lane_sol {
        v.push(Cell { name: "build_handoff".into(), run: Box::new(move || sol_build(black_box(flat), lb, false, none, "codex").map(|x| x.len() as u64).unwrap_or(0)) });
        v.push(Cell { name: "build_handoff_summary".into(), run: Box::new(move || sol_build(black_box(flat), lb, false, ss, "codex").map(|x| x.len() as u64).unwrap_or(0)) });
        v.push(Cell { name: "retained_lines".into(), run: Box::new(move || { let f = black_box(flat); sol::retained_lines(&f.turns, &f.texts, &f.atts, &f.steers, lb).len() as u64 }) });
        v.push(Cell { name: "clip".into(), run: Box::new(move || sol::clip(black_box(block), 70_000, lb).len() as u64) });
        v.push(Cell { name: "turn_block_tiny".into(), run: Box::new(move || (0..1000).map(|_| { let f = black_box(tiny_flat); sol::turn_block(&f.turns, &f.texts, &f.atts, &f.refs, &f.steers, &f.approvals, &f.questions, &f.tools, &f.changes, &f.items, lb, "codex").len() as u64 }).sum()) });
    } else {
        v.push(Cell { name: "build_handoff".into(), run: Box::new(move || hand::build_handoff(black_box(turns), Mode::Full, l, None, "codex").map(|x| x.len() as u64).unwrap_or(0)) });
        v.push(Cell { name: "build_handoff_summary".into(), run: Box::new(move || hand::build_handoff(black_box(turns), Mode::Full, l, Some(src), "codex").map(|x| x.len() as u64).unwrap_or(0)) });
        v.push(Cell { name: "retained_lines".into(), run: Box::new(move || zone(&hand::retained_lines(black_box(turns), l), l).len() as u64) });
        v.push(Cell { name: "clip".into(), run: Box::new(move || hand::clip(black_box(block), 70_000, l).len() as u64) });
        v.push(Cell { name: "turn_block_tiny".into(), run: Box::new(move || (0..1000).map(|_| hand::turn_block(black_box(tiny), "codex", l).len() as u64).sum()) });
    }
    v
}

fn perf(rounds: usize, n: usize, lane: &str) {
    let all = cells(lane == "pruv", n);
    for c in all.iter() {
        black_box((c.run)());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut peak = 0u64;
        let mut sum = 0;
        for _ in 0..rounds {
            let base = CUR.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            let t = Instant::now();
            sum = black_box((c.run)());
            times.push(t.elapsed().as_nanos());
            peak = peak.max(PEAK.load(Ordering::Relaxed) - base);
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        println!("{{\"lane\":\"{lane}\",\"cell\":\"{}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"check\":{sum}}}",
            c.name, median(times));
    }
    println!("{{\"lane\":\"{lane}\",\"cell\":\"_rss\",\"n\":{n},\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let l = hand_labels();
            let lb = lst(vec![sol_labels()]);
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let (h, s) = run_case(line, &l, &lb);
                println!("{h}\t{s}");
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <hand|pruv>"),
    }
}
