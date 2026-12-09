#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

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


// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// The packet is read into the hand record types (the neutral host model); the Pruv lane converts them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn sval(f: &mut It) -> Option<h::SVal> {
    match take(f) { "-" => None, "S" => Some(h::SVal::Text(text(f))), "B" => Some(h::SVal::Flag(flag(f))), x => panic!("bad sval {x}") }
}
fn def(f: &mut It) -> Option<h::Def> {
    match take(f) {
        "-" => None,
        "D" => {
            let apply = match take(f) { "request" => h::Apply::Request, "open" => h::Apply::Open, x => panic!("bad apply {x}") };
            Some(h::Def { apply, page: text(f), row: otext(f) })
        }
        x => panic!("bad def {x}"),
    }
}
fn item(f: &mut It) -> h::Item {
    let id = text(f);
    let def = def(f);
    let risk = match take(f) { "normal" => h::Risk::Normal, "caution" => h::Risk::Caution, x => panic!("bad risk {x}") };
    let reason = text(f);
    let state = match take(f) {
        "pending" => h::IState::Pending, "applied" => h::IState::Applied, "failed" => h::IState::Failed, "declined" => h::IState::Declined,
        "reverted" => h::IState::Reverted, "stale" => h::IState::Stale, x => panic!("bad state {x}"),
    };
    let (from, to, actual) = (sval(f), sval(f), sval(f));
    let needs = match take(f) { "-" => None, "recovery-order" => Some(h::Needs::RecoveryOrder), x => panic!("bad needs {x}") };
    let problem = match take(f) {
        "-" => None, "changed" => Some(h::Problem::Changed), "rejected" => Some(h::Problem::Rejected), "mismatch" => Some(h::Problem::Mismatch),
        "target" => Some(h::Problem::Target), "unavailable" => Some(h::Problem::Unavailable), x => panic!("bad problem {x}"),
    };
    let (detail, at) = (otext(f), otext(f));
    let target = match take(f) { "-" => None, "T" => Some(h::Target { session_id: otext(f), project_id: otext(f) }), x => panic!("bad target {x}") };
    h::Item { id, def, target, from, to, risk, reason, state, actual, needs, problem, detail, at }
}
fn sess(f: &mut It) -> Option<h::Sess> {
    match take(f) {
        "-" => None,
        "S" => {
            let (project_path, worktree_id, instruction_en, settings_assistant) = (text(f), otext(f), flag(f), flag(f));
            let run_as = match take(f) { "-" => None, "R" => Some(h::RunAs { person_id: text(f), name: text(f) }), x => panic!("bad runas {x}") };
            Some(h::Sess { project_path, worktree_id, instruction_en, settings_assistant, run_as })
        }
        x => panic!("bad session {x}"),
    }
}
fn kind(x: &str) -> h::BKind { match x { "added" => h::BKind::Added, "deleted" => h::BKind::Deleted, "modified" => h::BKind::Modified, _ => panic!("bad kind {x}") } }

/// What the host reads from a Lair `Turn` for `rewindOf` (the slot's `before_missing` text is the host's, for the reason line).
struct RewindCase { copied: bool, imported: bool, mode: Option<h::EMode>, has_execution: bool, checkpoint: Option<h::Slot>, sess: Option<h::Sess> }
enum Case {
    Proposal(h::Proposal),
    Draft(Option<h::DraftIn>),
    Ctx(Option<h::Sess>),
    Rewind(RewindCase),
    File(h::BaseFile),
    RewindS(Vec<RewindCase>),
}
impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "p" => {
                let f = &mut f;
                let (id, turn_id, created_at, note, topic, reverted_at) = (text(f), text(f), text(f), otext(f), otext(f), otext(f));
                let n = num(f);
                let items = (0..n).map(|_| item(f)).collect();
                Case::Proposal(h::Proposal { id, turn_id, created_at, items, note, topic, reverted_at })
            }
            "d" => Case::Draft(match take(&mut f) { "-" => None, "D" => Some(h::DraftIn { text: text(&mut f), revision: num(&mut f) }), x => panic!("bad draft {x}") }),
            "c" => Case::Ctx(sess(&mut f)),
            "r" => {
                let f = &mut f;
                let (copied, imported) = (flag(f), flag(f));
                let mode = match take(f) { "-" | "E" => Some(h::EMode::Execute), "O" => Some(h::EMode::Other), x => panic!("bad mode {x}") };
                let has_execution = flag(f);
                let checkpoint = match take(f) {
                    "-" => None,
                    "K" => Some(h::Slot { before: otext(f), kept_entries: num(f), before_missing: otext(f), dir: text(f), worktree_id: otext(f) }),
                    x => panic!("bad checkpoint {x}"),
                };
                Case::Rewind(RewindCase { copied, imported, mode, has_execution, checkpoint, sess: sess(f) })
            }
            "f" => {
                let f = &mut f;
                Case::File(h::BaseFile { path: text(f), kind: kind(take(f)), before: text(f), after: text(f), viewable: flag(f), reason: otext(f) })
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// The host writes JSON.stringify of a string.
fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\u{8}' => o.push_str("\\b"), '\t' => o.push_str("\\t"), '\n' => o.push_str("\\n"),
            '\u{c}' => o.push_str("\\f"), '\r' => o.push_str("\\r"), c if (c as u32) < 0x20 => write!(o, "\\u{:04x}", c as u32).unwrap(), c => o.push(c),
        }
    }
    o.push('"');
    o
}

// Record conversion from the host model plus the host's JSON writers for the typed results; `t`, `opt` and `list` are the lane's builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn sval(v: &h::SVal) -> e::SVal { match v { h::SVal::Text(s) => e::SVal::Text(t(s)), h::SVal::Flag(b) => e::SVal::Flag(*b) } }
        fn run_as(r: &h::RunAs) -> e::RunAs { e::RunAs { person_id: t(&r.person_id), name: t(&r.name) } }
        fn item(i: &h::Item) -> e::Item {
            e::Item {
                id: t(&i.id),
                def: opt(&i.def, |d| e::Def { apply: match d.apply { h::Apply::Request => e::Apply::Request, h::Apply::Open => e::Apply::Open }, page: t(&d.page),
                    row: opt(&d.row, |s| t(s)) }),
                target: opt(&i.target, |g| e::Target { session_id: opt(&g.session_id, |s| t(s)), project_id: opt(&g.project_id, |s| t(s)) }),
                from: opt(&i.from, sval), to: opt(&i.to, sval),
                risk: match i.risk { h::Risk::Normal => e::Risk::Normal, h::Risk::Caution => e::Risk::Caution },
                reason: t(&i.reason),
                state: match i.state {
                    h::IState::Pending => e::IState::Pending, h::IState::Applied => e::IState::Applied, h::IState::Failed => e::IState::Failed,
                    h::IState::Declined => e::IState::Declined, h::IState::Reverted => e::IState::Reverted, h::IState::Stale => e::IState::Stale },
                actual: opt(&i.actual, sval),
                needs: i.needs.as_ref().map(|_| e::Needs::RecoveryOrder),
                problem: i.problem.as_ref().map(|p| match p {
                    h::Problem::Changed => e::Problem::Changed, h::Problem::Rejected => e::Problem::Rejected, h::Problem::Mismatch => e::Problem::Mismatch,
                    h::Problem::Target => e::Problem::Target, h::Problem::Unavailable => e::Problem::Unavailable }),
                detail: opt(&i.detail, |s| t(s)), at: opt(&i.at, |s| t(s)),
            }
        }
        fn proposal(p: &h::Proposal) -> e::Proposal {
            e::Proposal { id: t(&p.id), turn_id: t(&p.turn_id), created_at: t(&p.created_at), items: list(&p.items, item), note: opt(&p.note, |s| t(s)),
                topic: opt(&p.topic, |s| t(s)), reverted_at: opt(&p.reverted_at, |s| t(s)) }
        }
        fn draft(d: &Option<h::DraftIn>) -> Option<e::DraftIn> { opt(d, |x| e::DraftIn { text: t(&x.text), revision: x.revision }) }
        fn sess(s: &Option<h::Sess>) -> Option<e::Sess> {
            opt(s, |x| e::Sess { project_path: t(&x.project_path), worktree_id: opt(&x.worktree_id, |w| t(w)), instruction_en: x.instruction_en,
                settings_assistant: x.settings_assistant, run_as: opt(&x.run_as, run_as) })
        }
        fn file(f: &h::BaseFile) -> e::BaseFile {
            e::BaseFile { path: t(&f.path), kind: match f.kind { h::BKind::Added => e::BKind::Added, h::BKind::Deleted => e::BKind::Deleted, h::BKind::Modified => e::BKind::Modified },
                before: t(&f.before), after: t(&f.after), viewable: f.viewable, reason: opt(&f.reason, |s| t(s)) }
        }
        // The host writes the typed turn context as the JSON object the phone gets.
        fn render_ctx(c: &Option<e::TurnContext>) -> String {
            let Some(c) = c else { return "-".to_string() };
            let mut o = format!("{{\"projectPath\":{}", jstr(c.project_path.as_str()));
            if let Some(w) = &c.worktree_id { write!(o, ",\"worktreeId\":{}", jstr(w.as_str())).unwrap(); }
            o.push_str(match c.language { e::Lang::En => ",\"language\":\"en\"", e::Lang::Ko => ",\"language\":\"ko\"" });
            o.push_str(",\"approvalSession\":{");
            let mut first = true;
            if c.approval.settings_assistant { o.push_str("\"settingsAssistant\":true"); first = false; }
            if let Some(r) = &c.approval.run_as {
                if !first { o.push(','); }
                write!(o, "\"runAs\":{{\"personId\":{},\"name\":{}}}", jstr(r.person_id.as_str()), jstr(r.name.as_str())).unwrap();
            }
            o.push_str("}}");
            o
        }
        // The host writes the verdict (the `beforeMissing` reason text is the slot's).
        fn render_rewind(v: &e::Rewind, before_missing: &Option<String>) -> String {
            match v {
                e::Rewind::Skip => "-".to_string(),
                e::Rewind::Available => "{\"available\":true}".to_string(),
                e::Rewind::Unavailable => "{\"available\":false}".to_string(),
                e::Rewind::UnavailableWhy(e::Why::NoBefore) => format!("{{\"available\":false,\"reason\":{}}}",
                    jstr(&format!("이 요청 앞의 파일 상태를 남기지 못해 되돌릴 수 없어. {}", before_missing.as_deref().unwrap_or("")))),
                e::Rewind::UnavailableWhy(e::Why::Moved) => format!("{{\"available\":false,\"reason\":{}}}", jstr("대화가 다른 폴더로 옮겨져 이 요청 앞으로는 되돌릴 수 없어.")),
            }
        }
        // `RewindIn` carries the lane's own `turn_context_of` result, as the host chains them.
        fn rewind_in(c: &RewindCase) -> e::RewindIn {
            e::RewindIn { copied: c.copied, imported: c.imported, mode: c.mode.as_ref().map(|m| match m { h::EMode::Execute => e::EMode::Execute, h::EMode::Other => e::EMode::Other }),
                has_execution: c.has_execution,
                checkpoint: opt(&c.checkpoint, |s| e::Slot { before: opt(&s.before, |x| t(x)), kept_entries: s.kept_entries, before_missing: opt(&s.before_missing, |x| t(x)),
                    dir: t(&s.dir), worktree_id: opt(&s.worktree_id, |x| t(x)) }),
                ctx: e::turn_context_of(&sess(&c.sess)) }
        }
        pub enum Rec { Proposal(e::Proposal), Draft(Option<e::DraftIn>), Ctx(Option<e::Sess>), Rewind(e::RewindIn, Option<String>), File(e::BaseFile),
            RewindS(Vec<(e::RewindIn, Option<String>)>) }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Proposal(p) => Rec::Proposal(proposal(p)),
                Case::Draft(d) => Rec::Draft(draft(d)),
                Case::Ctx(s) => Rec::Ctx(sess(s)),
                Case::Rewind(r) => Rec::Rewind(rewind_in(r), r.checkpoint.as_ref().and_then(|s| s.before_missing.clone())),
                Case::File(f) => Rec::File(file(f)),
                Case::RewindS(v) => Rec::RewindS(v.iter().map(|r| (rewind_in(r), r.checkpoint.as_ref().and_then(|s| s.before_missing.clone()))).collect()),
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Proposal(p) => e::settings_proposal_of(p).as_str().to_string(),
                Rec::Draft(d) => e::draft_of(d).as_str().to_string(),
                Rec::Ctx(s) => render_ctx(&e::turn_context_of(s)),
                Rec::Rewind(t, bm) => render_rewind(&e::rewind_of(t), bm),
                Rec::File(f) => e::delegation_file_of(f).as_str().to_string(),
                Rec::RewindS(_) => panic!("perf cell only"),
            }
        }
        pub fn shape(r: &Rec) {
            match r {
                Rec::Proposal(p) => { black_box(e::settings_proposal_of(black_box(p))); }
                Rec::Draft(d) => { black_box(e::draft_of(black_box(d))); }
                Rec::Ctx(s) => { black_box(e::turn_context_of(black_box(s))); }
                Rec::Rewind(t, _) => { black_box(e::rewind_of(black_box(t))); }
                Rec::File(f) => { black_box(e::delegation_file_of(black_box(f))); }
                Rec::RewindS(v) => {
                    let n = TICK.fetch_add(1, Relaxed) % v.len();
                    black_box(e::rewind_of(black_box(&v[n].0)));
                }
            }
        }
    };
}
static TICK: AtomicUsize = AtomicUsize::new(0);

mod ad_hand {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::hand);
}
mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// settings_proposal_of_S: 1 `request` item, no target, 1e6 calls. _M: 12 items mixing open / request / unknown ids, targets, text and bool values, problems and
// 200-400 unit details with paths, 1e5 calls. rewind_of_S: every branch in turn, 1e6 calls. turn_context_of_S: 1e6 calls. delegation_file_of_M: before / after
// texts of 2-20 KB with escapes, 1e4 calls. draft_of_S: 1e6 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn proposal_case(kind: char) -> h::Proposal {
    let one = |id: &str, def: Option<h::Def>| h::Item { id: id.into(), def, target: None, from: None, to: None, risk: h::Risk::Normal, reason: "이유 한 줄".into(),
        state: h::IState::Pending, actual: None, needs: None, problem: None, detail: None, at: None };
    if kind == 'S' {
        return h::Proposal { id: "prop-1".into(), turn_id: "turn-1".into(), created_at: "2026-12-10T03:04:05.000Z".into(),
            items: vec![one("a.req", Some(h::Def { apply: h::Apply::Request, page: "general".into(), row: None }))], note: None, topic: None, reverted_at: None };
    }
    let detail_text = "거절됨 /Users/me/Library/Application Support/Lair/settings.json 를 못 씀 (\"~/x\") https://example.com/p ";
    let items = (0..12).map(|i| {
        let mut it = one(["a.req", "b.open", "zzz.unknown", "c.open"][i % 4], match i % 4 {
            0 => Some(h::Def { apply: h::Apply::Request, page: "general".into(), row: None }),
            1 => Some(h::Def { apply: h::Apply::Open, page: "engines".into(), row: some("r1") }),
            2 => None,
            _ => Some(h::Def { apply: h::Apply::Open, page: "mcp".into(), row: None }) });
        if i % 3 == 0 { it.target = Some(h::Target { session_id: some("session-0001"), project_id: if i % 2 == 0 { some("project-9") } else { None } }); }
        it.from = if i % 2 == 0 { Some(h::SVal::Text("옛 값 \"a\"".into())) } else { Some(h::SVal::Flag(false)) };
        it.to = if i % 2 == 0 { Some(h::SVal::Text("새 값".into())) } else { Some(h::SVal::Flag(true)) };
        if i % 4 == 1 { it.actual = Some(h::SVal::Flag(true)); }
        if i % 5 == 0 { it.problem = Some(h::Problem::Rejected); it.needs = Some(h::Needs::RecoveryOrder); }
        it.state = if i % 5 == 0 { h::IState::Failed } else { h::IState::Applied };
        it.detail = some(&clip(&detail_text.repeat(400 / detail_text.len() + 1), 200 + 17 * i));
        it.at = some("2026-12-10T03:04:05.000Z");
        it
    }).collect();
    h::Proposal { id: "prop-2".into(), turn_id: "turn-2".into(), created_at: "2026-12-10T03:04:05.000Z".into(), items, note: some("요약 한 줄"), topic: some("topic"),
        reverted_at: None }
}
fn rewind_cases() -> Vec<RewindCase> {
    let s = h::Sess { project_path: "/Users/me/proj".into(), worktree_id: some("w1"), instruction_en: true, settings_assistant: false, run_as: None };
    let slot = |before: Option<&str>, kept: usize, bm: Option<&str>, dir: &str, wt: Option<&str>| h::Slot { before: before.map(String::from), kept_entries: kept,
        before_missing: bm.map(String::from), dir: dir.into(), worktree_id: wt.map(String::from) };
    let mk = |copied: bool, mode: Option<h::EMode>, exec: bool, ck: Option<h::Slot>, ctx: bool| RewindCase { copied, imported: false, mode, has_execution: exec, checkpoint: ck,
        sess: if ctx { Some(h::Sess { project_path: s.project_path.clone(), worktree_id: s.worktree_id.clone(), instruction_en: s.instruction_en, settings_assistant: false, run_as: None }) } else { None } };
    vec![
        mk(true, Some(h::EMode::Execute), true, None, true),
        mk(false, Some(h::EMode::Execute), true, None, false),
        mk(false, Some(h::EMode::Other), true, Some(slot(Some("b"), 0, None, "/Users/me/proj", Some("w1"))), true),
        mk(false, Some(h::EMode::Execute), true, None, true),
        mk(false, Some(h::EMode::Execute), true, Some(slot(None, 0, Some("디스크 부족"), "/Users/me/proj", Some("w1"))), true),
        mk(false, Some(h::EMode::Execute), true, Some(slot(Some("b"), 0, None, "/other", Some("w1"))), true),
        mk(false, Some(h::EMode::Execute), true, Some(slot(Some("b"), 0, None, "/Users/me/proj", Some("w1"))), true),
        mk(false, Some(h::EMode::Execute), true, Some(slot(None, 3, None, "/Users/me/proj", Some("w1"))), true),
    ]
}
fn cell_case(name: &str) -> Case {
    match name {
        "settings_proposal_of_S" => Case::Proposal(proposal_case('S')),
        "settings_proposal_of_M" => Case::Proposal(proposal_case('M')),
        "rewind_of_S" => Case::RewindS(rewind_cases()),
        "turn_context_of_S" => Case::Ctx(Some(h::Sess { project_path: "/Users/me/proj".into(), worktree_id: some("w1"), instruction_en: true, settings_assistant: true,
            run_as: Some(h::RunAs { person_id: "person-1".into(), name: "사람".into() }) })),
        "delegation_file_of_M" => {
            let unit = "line \"quoted\"\tTab\\ 경로 /x/y 😀\n";
            Case::File(h::BaseFile { path: "src/remote/phone-shapes.ts".into(), kind: h::BKind::Modified, before: clip(&unit.repeat(2048 / unit.len() + 1), 2048),
                after: clip(&unit.repeat(20480 / unit.len() + 1), 20480), viewable: true, reason: None })
        }
        "draft_of_S" => Case::Draft(Some(h::DraftIn { text: "초안 한 줄".into(), revision: 7 })),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || $a::shape(&r));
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
                println!("{}|{}", hex(&ad_hand::exec(&ad_hand::rec(&case))), hex(&ad_sol::exec(&ad_sol::rec(&case))));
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
