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

// The packet is read into the hand record types (the neutral host model); the Pruv lanes convert them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..num(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn sstatus(x: &str) -> h::SStatus {
    match x {
        "pending" => h::SStatus::Pending, "running" => h::SStatus::Running, "done" => h::SStatus::Done, "failed" => h::SStatus::Failed,
        "skipped" => h::SStatus::Skipped, "not-run" => h::SStatus::NotRun, _ => panic!("bad status {x}"),
    }
}
fn pstate(x: &str) -> h::PState {
    match x {
        "waiting" => h::PState::Waiting, "running" => h::PState::Running, "stopped" => h::PState::Stopped, "finished" => h::PState::Finished,
        "rejected" => h::PState::Rejected, _ => panic!("bad plan state {x}"),
    }
}
fn oflag(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn step(f: &mut It) -> h::Step {
    let (action, title, target, irreversible, problem, problem_i18n) = (text(f), text(f), otext(f), oflag(f), otext(f), wire(f));
    let status = sstatus(take(f));
    let (result, result_i18n) = (otext(f), wire(f));
    let preview = list(f, text);
    h::Step { action, title, target, preview, irreversible, problem, problem_i18n, status, result, result_i18n }
}
fn plan(f: &mut It) -> Option<h::Plan> {
    match take(f) {
        "-" => None,
        "P" => {
            let (id, title, state, stop_requested, summary) = (text(f), text(f), pstate(take(f)), oflag(f), otext(f));
            Some(h::Plan { id, title, steps: list(f, step), state, stop_requested, summary })
        }
        x => panic!("bad plan {x}"),
    }
}
fn chain(f: &mut It) -> Option<h::Chain> {
    match take(f) {
        "-" => None,
        "H" => { let (count, limit, extend) = (num(f), num(f), num(f)); Some(h::Chain { count, limit, extend, path: list(f, text), next: otext(f) }) }
        x => panic!("bad chain {x}"),
    }
}
fn change(f: &mut It) -> Option<h::Change> {
    match take(f) {
        "-" => None,
        "C" => Some(h::Change { from: text(f), to: text(f), from_i18n_json: otext(f), to_i18n_json: otext(f) }),
        x => panic!("bad change {x}"),
    }
}
fn app_action(f: &mut It) -> h::AppAction {
    let (action, title) = (text(f), text(f));
    let targets = match take(f) { "-" => None, "G" => Some(list(f, text)), x => panic!("bad targets {x}") };
    let (change, undo, undo_i18n_json, irreversible, external) = (change(f), otext(f), otext(f), oflag(f), oflag(f));
    let (details, details_i18n_json, plan, chain) = (otext(f), otext(f), plan(f), chain(f));
    h::AppAction { action, title, targets, change, undo, undo_i18n_json, irreversible, external, details, details_i18n_json, plan, chain }
}

fn lang(x: &str) -> h::Lang { match x { "ko" => h::Lang::Ko, "en" => h::Lang::En, _ => panic!("bad lang {x}") } }
fn akind(x: &str) -> h::AKind {
    match x { "origin" => h::AKind::BrowserOrigin, "handoff" => h::AKind::BrowserHandoff, "action" => h::AKind::BrowserAction, "other" => h::AKind::OtherKind, _ => panic!("bad kind {x}") }
}
fn astatus(x: &str) -> h::AStatus {
    match x { "pending" => h::AStatus::Pending, "accepted" => h::AStatus::Accepted, "declined" => h::AStatus::Declined, "expired" => h::AStatus::Expired, _ => panic!("bad status {x}") }
}
fn scope(x: &str) -> h::Scope { match x { "once" => h::Scope::Once, "project" => h::Scope::Project, "project-all" => h::Scope::ProjectAll, _ => panic!("bad scope {x}") } }
fn risk(x: &str) -> h::Risk {
    match x {
        "payment" => h::Risk::Payment, "delete" => h::Risk::Delete, "send" => h::Risk::Send, "account" => h::Risk::Account, "submit" => h::Risk::Submit,
        "unknown" => h::Risk::UnknownRisk, "credential" => h::Risk::Credential, "upload" => h::Risk::Upload, _ => panic!("bad risk {x}"),
    }
}
fn op(x: &str) -> h::Op {
    match x {
        "click" => h::Op::Click, "press" => h::Op::Press, "type" => h::Op::Type, "dialog" => h::Op::Dialog, "fill-login" => h::Op::FillLogin,
        "fill-code" => h::Op::FillCode, "fill-profile" => h::Op::FillProfile, "upload" => h::Op::UploadOp, _ => panic!("bad op {x}"),
    }
}
fn part(x: &str) -> h::Part { match x { "login" => h::Part::Login, "code" => h::Part::Code, "profile" => h::Part::Profile, _ => panic!("bad part {x}") } }
fn prof(x: &str) -> h::ProfKind {
    match x {
        "name" => h::ProfKind::Name, "given-name" => h::ProfKind::GivenName, "family-name" => h::ProfKind::FamilyName, "organization" => h::ProfKind::Organization,
        "email" => h::ProfKind::Email, "tel" => h::ProfKind::Tel, "country" => h::ProfKind::Country, "postal-code" => h::ProfKind::PostalCode,
        "address-level1" => h::ProfKind::AddressLevel1, "address-level2" => h::ProfKind::AddressLevel2, "address-line1" => h::ProfKind::AddressLine1,
        "address-line2" => h::ProfKind::AddressLine2, _ => panic!("bad profile kind {x}"),
    }
}
fn section(x: &str) -> h::Section {
    match x { "shipping" => h::Section::Shipping, "billing" => h::Section::Billing, "named" => h::Section::Named, "none" => h::Section::NoSection, _ => panic!("bad section {x}") }
}
fn ostr_enum<T>(x: &str, one: impl Fn(&str) -> T) -> Option<T> { if x == "-" { None } else { Some(one(x)) } }
fn action(f: &mut It) -> Option<h::BAction> {
    match take(f) {
        "-" => None,
        "B" => {
            let risks = list(f, |f| risk(take(f)));
            let op = op(take(f));
            let (origin, url) = (text(f), text(f));
            let target = match take(f) { "-" => None, "G" => Some(h::Target { role: text(f), name: text(f) }), x => panic!("bad target {x}") };
            let (destination, text_, dialog) = (otext(f), otext(f), otext(f));
            let fill = match take(f) {
                "-" => None,
                "F" => {
                    let part = part(take(f));
                    let kinds = list(f, |f| prof(take(f)));
                    let count = num(f);
                    let section = ostr_enum(take(f), section);
                    let index = match take(f) { "-" => None, x => Some(x.parse().unwrap()) };
                    Some(h::Fill { part, kinds, count, section, index })
                }
                x => panic!("bad fill {x}"),
            };
            let (insecure, remember) = (flag(f), flag(f));
            let files = match take(f) {
                "-" => None,
                "Z" => Some(h::Files { items: list(f, |f| h::FileInfo { name: text(f), size: num(f) }) }),
                x => panic!("bad files {x}"),
            };
            let image = match take(f) { "-" => None, "M" => Some(h::Image { id: text(f), width: num(f), height: num(f) }), x => panic!("bad image {x}") };
            let rect_json = otext(f);
            Some(h::BAction { risks, op, origin, url, target, destination, text: text_, dialog, fill, insecure, remember, files, image, rect_json })
        }
        x => panic!("bad action {x}"),
    }
}
fn approval(f: &mut It) -> h::BApproval {
    let (kind, status) = (akind(take(f)), astatus(take(f)));
    let (origin, url, tab_id, handoff_agent) = (otext(f), otext(f), otext(f), flag(f));
    let scope = ostr_enum(take(f), scope);
    let reason = otext(f);
    h::BApproval { kind, status, origin, url, tab_id, handoff_agent, scope, reason, action: action(f) }
}
fn kind(x: &str) -> h::Kind {
    match x {
        "command" => h::Kind::Command, "file-change" => h::Kind::FileChange, "question" => h::Kind::Question, "elicitation" => h::Kind::Elicitation,
        "browser-origin" => h::Kind::BrowserOrigin, "browser-handoff" => h::Kind::BrowserHandoff, "browser-action" => h::Kind::BrowserAction,
        "mcp-tool" => h::Kind::McpTool, "app-action" => h::Kind::AppCall, _ => panic!("bad approval kind {x}"),
    }
}
fn tool(x: &str) -> h::Tool { match x { "bash" => h::Tool::Bash, "powershell" => h::Tool::Powershell, "exec" => h::Tool::Exec, _ => panic!("bad tool {x}") } }
fn act(x: &str) -> h::Act { match x { "accept" => h::Act::Accept, "decline" => h::Act::Decline, "cancel" => h::Act::Cancel, _ => panic!("bad action {x}") } }
fn answered(f: &mut It) -> h::Answered {
    let from = ostr_enum(take(f), |x| match x { "local" => h::AFrom::Local, "device" => h::AFrom::Device, _ => panic!("bad from {x}") });
    h::Answered { from, by: otext(f), device: otext(f) }
}
fn question(f: &mut It) -> h::Question {
    let (question, header, multi_select) = (text(f), text(f), flag(f));
    h::Question { question, header, multi_select, options: list(f, |f| h::Opt { label: text(f), description: text(f) }) }
}
fn item(f: &mut It) -> h::Item {
    let (id, attempt_id, item_id) = (text(f), text(f), otext(f));
    let kind = kind(take(f));
    let command = otext(f);
    let repeat = ostr_enum(take(f), tool);
    let (allowed_for, allowed_by) = (flag(f), flag(f));
    let app_action = match take(f) { "-" => None, "P" => Some(app_action(f)), x => panic!("bad app action {x}") };
    let mcp = match take(f) { "-" => None, "M" => Some(h::Mcp { label: text(f), tool: text(f) }), x => panic!("bad mcp {x}") };
    let (cwd, origin, url, reason, reason_i18n, details) = (text(f), otext(f), otext(f), otext(f), wire(f), otext(f));
    let (has_questions, questions) = match take(f) { "-" => (false, Vec::new()), "Q" => (true, list(f, question)), x => panic!("bad questions {x}") };
    let (has_answers, answers) = match take(f) { "-" => (false, Vec::new()), "A" => (true, list(f, |f| h::Pair { key: text(f), value: text(f) })), x => panic!("bad answers {x}") };
    let (elicitation_json, elicitation_message, content_json) = (otext(f), otext(f), otext(f));
    let action = ostr_enum(take(f), act);
    let status = astatus(take(f));
    let answered = answered(f);
    let (created_at, resolved_at) = (text(f), otext(f));
    h::Item { id, attempt_id, item_id, kind, command, repeat, allowed_for, allowed_by, app_action, mcp, cwd, origin, url, reason, reason_i18n, details,
        questions, has_questions, answers, has_answers, elicitation_json, elicitation_message, content_json, action, status, answered, created_at, resolved_at,
        browser: approval(f) }
}

fn wkind(x: &str) -> h::WKind { match x { "handoff" => h::WKind::Handoff, "takeover" => h::WKind::Takeover, _ => panic!("bad wait kind {x}") } }
fn wstate(x: &str) -> h::WState { match x { "waiting" => h::WState::Waiting, "returned" => h::WState::Returned, "closed" => h::WState::Closed, _ => panic!("bad wait state {x}") } }
fn wauto(x: &str) -> h::Auto { match x { "idle" => h::Auto::Idle, "untouched" => h::Auto::Untouched, _ => panic!("bad auto {x}") } }
fn wait(f: &mut It) -> h::Wait {
    let (id, kind, at, state) = (text(f), wkind(take(f)), text(f), wstate(take(f)));
    let (reason, url, ended_at) = (otext(f), otext(f), otext(f));
    h::Wait { id, kind, at, state, reason, url, ended_at, auto: ostr_enum(take(f), wauto) }
}
fn mode(x: &str) -> h::Mode { match x { "ask" => h::Mode::Ask, "workspace" => h::Mode::Workspace, "full" => h::Mode::Full, _ => panic!("bad mode {x}") } }

struct Case { items: Vec<h::AItem>, exec: Option<h::Mode>, ctx: h::Ctx, structured: bool, browser: bool, waits: Vec<h::Wait> }

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        take(&mut f); // group letter, read by run.py for its case counts
        let (structured, browser) = (flag(&mut f), flag(&mut f));
        let exec = ostr_enum(take(&mut f), mode);
        let lang = ostr_enum(take(&mut f), lang);
        let session = match take(&mut f) { "-" => None, "S" => Some(h::Sess { settings_assistant: flag(&mut f), run_as: flag(&mut f) }), x => panic!("bad session {x}") };
        let items = list(&mut f, |f| { let (auto, rowless) = (flag(f), flag(f)); h::AItem { item: item(f), auto, rowless } });
        let waits = list(&mut f, wait);
        assert!(f.next().is_none(), "packet has extra fields");
        Case { items, exec, ctx: h::Ctx { lang, session }, structured, browser, waits }
    }
}

macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn line(s: &String) -> e::Line { e::Line { text: t(s) } }
        fn step(s: &h::Step) -> e::Step {
            e::Step { action: t(&s.action), title: t(&s.title), target: opt(&s.target, |v| t(v)), preview: list(&s.preview, |v| t(v)), irreversible: s.irreversible,
                problem: opt(&s.problem, |v| t(v)), problem_i18n: opt(&s.problem_i18n, wire),
                status: match s.status { h::SStatus::Pending => e::SStatus::Pending, h::SStatus::Running => e::SStatus::Running, h::SStatus::Done => e::SStatus::Done,
                    h::SStatus::Failed => e::SStatus::Failed, h::SStatus::Skipped => e::SStatus::Skipped, h::SStatus::NotRun => e::SStatus::NotRun },
                result: opt(&s.result, |v| t(v)), result_i18n: opt(&s.result_i18n, wire) }
        }
        fn plan(p: &h::Plan) -> e::Plan {
            e::Plan { id: t(&p.id), title: t(&p.title), steps: list(&p.steps, step),
                state: match p.state { h::PState::Waiting => e::PState::Waiting, h::PState::Running => e::PState::Running, h::PState::Stopped => e::PState::Stopped,
                    h::PState::Finished => e::PState::Finished, h::PState::Rejected => e::PState::Rejected },
                stop_requested: p.stop_requested, summary: opt(&p.summary, |v| t(v)) }
        }
        fn app_action(a: &h::AppAction) -> e::AppAction {
            e::AppAction { action: t(&a.action), title: t(&a.title), targets: opt(&a.targets, |v| e::Targets { items: list(v, line) }),
                change: opt(&a.change, |c| e::Change { from: t(&c.from), to: t(&c.to), from_i18n_json: opt(&c.from_i18n_json, |v| t(v)), to_i18n_json: opt(&c.to_i18n_json, |v| t(v)) }),
                undo: opt(&a.undo, |v| t(v)), undo_i18n_json: opt(&a.undo_i18n_json, |v| t(v)), irreversible: a.irreversible, external: a.external,
                details: opt(&a.details, |v| t(v)), details_i18n_json: opt(&a.details_i18n_json, |v| t(v)), plan: opt(&a.plan, plan),
                chain: opt(&a.chain, |c| e::Chain { count: c.count, limit: c.limit, extend: c.extend, path: list(&c.path, line), next: opt(&c.next, |v| t(v)) }) }
        }
        fn risk(x: &h::Risk) -> e::Risk {
            match x {
                h::Risk::Payment => e::Risk::Payment, h::Risk::Delete => e::Risk::Delete, h::Risk::Send => e::Risk::Send, h::Risk::Account => e::Risk::Account,
                h::Risk::Submit => e::Risk::Submit, h::Risk::UnknownRisk => e::Risk::UnknownRisk, h::Risk::Credential => e::Risk::Credential, h::Risk::Upload => e::Risk::Upload,
            }
        }
        fn op(x: h::Op) -> e::Op {
            match x {
                h::Op::Click => e::Op::Click, h::Op::Press => e::Op::Press, h::Op::Type => e::Op::Type, h::Op::Dialog => e::Op::Dialog, h::Op::FillLogin => e::Op::FillLogin,
                h::Op::FillCode => e::Op::FillCode, h::Op::FillProfile => e::Op::FillProfile, h::Op::UploadOp => e::Op::UploadOp,
            }
        }
        fn prof(x: &h::ProfKind) -> e::ProfKind {
            match x {
                h::ProfKind::Name => e::ProfKind::Name, h::ProfKind::GivenName => e::ProfKind::GivenName, h::ProfKind::FamilyName => e::ProfKind::FamilyName,
                h::ProfKind::Organization => e::ProfKind::Organization, h::ProfKind::Email => e::ProfKind::Email, h::ProfKind::Tel => e::ProfKind::Tel,
                h::ProfKind::Country => e::ProfKind::Country, h::ProfKind::PostalCode => e::ProfKind::PostalCode, h::ProfKind::AddressLevel1 => e::ProfKind::AddressLevel1,
                h::ProfKind::AddressLevel2 => e::ProfKind::AddressLevel2, h::ProfKind::AddressLine1 => e::ProfKind::AddressLine1, h::ProfKind::AddressLine2 => e::ProfKind::AddressLine2,
            }
        }
        fn action(a: &h::BAction) -> e::BAction {
            e::BAction {
                risks: list(&a.risks, risk), op: op(a.op), origin: t(&a.origin), url: t(&a.url),
                target: opt(&a.target, |x| e::Target { role: t(&x.role), name: t(&x.name) }),
                destination: opt(&a.destination, |s| t(s)), text: opt(&a.text, |s| t(s)), dialog: opt(&a.dialog, |s| t(s)),
                fill: opt(&a.fill, |x| e::Fill {
                    part: match x.part { h::Part::Login => e::Part::Login, h::Part::Code => e::Part::Code, h::Part::Profile => e::Part::Profile },
                    kinds: list(&x.kinds, prof), count: x.count,
                    section: x.section.map(|s| match s { h::Section::Shipping => e::Section::Shipping, h::Section::Billing => e::Section::Billing,
                        h::Section::Named => e::Section::Named, h::Section::NoSection => e::Section::NoSection }),
                    index: x.index }),
                insecure: a.insecure, remember: a.remember,
                files: opt(&a.files, |x| e::Files { items: list(&x.items, |f| e::FileInfo { name: t(&f.name), size: f.size }) }),
                image: opt(&a.image, |x| e::Image { id: t(&x.id), width: x.width, height: x.height }),
                rect_json: opt(&a.rect_json, |s| t(s)),
            }
        }
        fn approval(a: &h::BApproval) -> e::BApproval {
            e::BApproval {
                kind: match a.kind { h::AKind::BrowserOrigin => e::AKind::BrowserOrigin, h::AKind::BrowserHandoff => e::AKind::BrowserHandoff,
                    h::AKind::BrowserAction => e::AKind::BrowserAction, h::AKind::OtherKind => e::AKind::OtherKind },
                status: match a.status { h::AStatus::Pending => e::AStatus::Pending, h::AStatus::Accepted => e::AStatus::Accepted,
                    h::AStatus::Declined => e::AStatus::Declined, h::AStatus::Expired => e::AStatus::Expired },
                origin: opt(&a.origin, |s| t(s)), url: opt(&a.url, |s| t(s)), tab_id: opt(&a.tab_id, |s| t(s)), handoff_agent: a.handoff_agent,
                scope: a.scope.map(|s| match s { h::Scope::Once => e::Scope::Once, h::Scope::Project => e::Scope::Project, h::Scope::ProjectAll => e::Scope::ProjectAll }),
                reason: opt(&a.reason, |s| t(s)), action: opt(&a.action, action),
            }
        }
        fn astatus(s: &h::AStatus) -> e::AStatus {
            match s { h::AStatus::Pending => e::AStatus::Pending, h::AStatus::Accepted => e::AStatus::Accepted, h::AStatus::Declined => e::AStatus::Declined,
                h::AStatus::Expired => e::AStatus::Expired }
        }
        fn lang(l: &h::Lang) -> e::Lang { match l { h::Lang::Ko => e::Lang::Ko, h::Lang::En => e::Lang::En } }
        fn item(x: &h::Item) -> e::Item {
            e::Item {
                id: t(&x.id), attempt_id: t(&x.attempt_id), item_id: opt(&x.item_id, |s| t(s)),
                kind: match x.kind { h::Kind::Command => e::Kind::Command, h::Kind::FileChange => e::Kind::FileChange, h::Kind::Question => e::Kind::Question,
                    h::Kind::Elicitation => e::Kind::Elicitation, h::Kind::BrowserOrigin => e::Kind::BrowserOrigin, h::Kind::BrowserHandoff => e::Kind::BrowserHandoff,
                    h::Kind::BrowserAction => e::Kind::BrowserAction, h::Kind::McpTool => e::Kind::McpTool, h::Kind::AppCall => e::Kind::AppCall },
                command: opt(&x.command, |s| t(s)),
                repeat: x.repeat.map(|v| match v { h::Tool::Bash => e::Tool::Bash, h::Tool::Powershell => e::Tool::Powershell, h::Tool::Exec => e::Tool::Exec }),
                allowed_for: x.allowed_for, allowed_by: x.allowed_by, app_action: opt(&x.app_action, app_action),
                mcp: opt(&x.mcp, |m| e::Mcp { label: t(&m.label), tool: t(&m.tool) }), cwd: t(&x.cwd), origin: opt(&x.origin, |s| t(s)), url: opt(&x.url, |s| t(s)),
                reason: opt(&x.reason, |s| t(s)), reason_i18n: opt(&x.reason_i18n, wire), details: opt(&x.details, |s| t(s)),
                questions: list(&x.questions, |q| e::Question { question: t(&q.question), header: t(&q.header), multi_select: q.multi_select,
                    options: list(&q.options, |o| e::Opt { label: t(&o.label), description: t(&o.description) }) }),
                has_questions: x.has_questions, answers: list(&x.answers, |p| e::Pair { key: t(&p.key), value: t(&p.value) }), has_answers: x.has_answers,
                elicitation_json: opt(&x.elicitation_json, |s| t(s)), elicitation_message: opt(&x.elicitation_message, |s| t(s)),
                content_json: opt(&x.content_json, |s| t(s)),
                action: x.action.map(|v| match v { h::Act::Accept => e::Act::Accept, h::Act::Decline => e::Act::Decline, h::Act::Cancel => e::Act::Cancel }),
                status: astatus(&x.status),
                answered: e::Answered { from: x.answered.from.as_ref().map(|v| match v { h::AFrom::Local => e::AFrom::Local, h::AFrom::Device => e::AFrom::Device }),
                    by: opt(&x.answered.by, |s| t(s)), device: opt(&x.answered.device, |s| t(s)) },
                created_at: t(&x.created_at), resolved_at: opt(&x.resolved_at, |s| t(s)), browser: approval(&x.browser),
            }
        }
        fn wait(w: &h::Wait) -> e::Wait {
            e::Wait {
                id: t(&w.id), kind: match w.kind { h::WKind::Handoff => e::WKind::Handoff, h::WKind::Takeover => e::WKind::Takeover }, at: t(&w.at),
                state: match w.state { h::WState::Waiting => e::WState::Waiting, h::WState::Returned => e::WState::Returned, h::WState::Closed => e::WState::Closed },
                reason: opt(&w.reason, |s| t(s)), url: opt(&w.url, |s| t(s)), ended_at: opt(&w.ended_at, |s| t(s)),
                auto: w.auto.map(|a| match a { h::Auto::Idle => e::Auto::Idle, h::Auto::Untouched => e::Auto::Untouched }),
            }
        }
        pub struct Rec { items: Vec<e::AItem>, exec: Option<h::Mode>, ctx: e::Ctx, structured: bool, browser: bool, waits: Vec<e::Wait> }
        pub fn rec(c: &Case) -> Rec {
            Rec {
                items: list(&c.items, |a| e::AItem { item: item(&a.item), auto: a.auto, rowless: a.rowless }),
                exec: c.exec,
                ctx: e::Ctx { lang: c.ctx.lang.map(|l| lang(&l)), session: c.ctx.session.map(|s| e::Sess { settings_assistant: s.settings_assistant, run_as: s.run_as }) },
                structured: c.structured, browser: c.browser, waits: list(&c.waits, wait),
            }
        }
        fn mode(m: Option<h::Mode>) -> Option<e::Mode> { m.map(|m| match m { h::Mode::Ask => e::Mode::Ask, h::Mode::Workspace => e::Mode::Workspace, h::Mode::Full => e::Mode::Full }) }
        pub fn exec(r: &Rec) -> String { sol::turn_approvals_of(&r.items, mode(r.exec), r.ctx, r.structured, r.browser, &r.waits).as_str().to_string() }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) { black_box(sol::turn_approvals_of(black_box(&r.items), mode(r.exec), black_box(r.ctx), r.structured, r.browser, black_box(&r.waits))); }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String { let c = r.0; h::turn_approvals_of(&c.items, c.exec, c.ctx, c.structured, c.browser, &c.waits) }
    pub fn shape(r: &Rec) { let c = r.0; black_box(h::turn_approvals_of(black_box(&c.items), c.exec, black_box(c.ctx), c.structured, c.browser, black_box(&c.waits))); }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke), all through turn_approvals_of
// S: one pending command approval, structured, context with session. M: 5 manual of mixed kinds (one app-action plan), 5 autos, 3 waits, browser on.
// L: 50 manual (10 app-action plans, 10 browser actions), 50 autos, 20 waits.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn blank(kind: h::Kind) -> h::Item {
    h::Item { id: "appr-0192".into(), attempt_id: "attempt-17".into(), item_id: some("item-3"), kind, command: None, repeat: None, allowed_for: false, allowed_by: false,
        app_action: None, mcp: None, cwd: "/Users/me/Projects/app".into(), origin: None, url: None, reason: None, reason_i18n: None, details: None, questions: Vec::new(),
        has_questions: false, answers: Vec::new(), has_answers: false, elicitation_json: None, elicitation_message: None, content_json: None, action: None,
        status: h::AStatus::Pending, answered: h::Answered { from: None, by: None, device: None }, created_at: "2026-12-10T00:00:00.000Z".into(), resolved_at: None,
        browser: h::BApproval { kind: h::AKind::OtherKind, status: h::AStatus::Pending, origin: None, url: None, tab_id: None, handoff_agent: false, scope: None,
            reason: None, action: None } }
}
fn command_item() -> h::Item {
    let mut i = blank(h::Kind::Command);
    i.command = some("cargo test --release");
    i.repeat = Some(h::Tool::Bash);
    i
}
fn plan_item() -> h::Item {
    let mut i = blank(h::Kind::AppCall);
    let steps = (0..5).map(|k| h::Step { action: "request.send".into(), title: format!("단계 {k}"), target: some("대화"), preview: vec!["미리보기 줄 /path/x".into()],
        irreversible: Some(k == 0), problem: None, problem_i18n: None, status: h::SStatus::Pending, result: None, result_i18n: None }).collect();
    i.app_action = Some(h::AppAction { action: "request.send".into(), title: "메시지 보내기".into(), targets: Some(vec!["대화 하나".into()]), change: None, undo: some("되돌리기"),
        undo_i18n_json: None, irreversible: Some(false), external: Some(true), details: some("대상: 대화 하나\n글: 빌드 결과를 확인해 줘"), details_i18n_json: None,
        plan: Some(h::Plan { id: "p1".into(), title: "계획".into(), steps, state: h::PState::Waiting, stop_requested: None, summary: some("요약") }), chain: None });
    i
}
fn browser_item() -> h::Item {
    let mut i = blank(h::Kind::BrowserAction);
    i.url = some("https://shop.example/checkout?step=2");
    i.origin = some("https://shop.example");
    i.browser = h::BApproval { kind: h::AKind::BrowserAction, status: h::AStatus::Pending, origin: some("https://shop.example"),
        url: some("https://shop.example/checkout?step=2"), tab_id: some("tab-4"), handoff_agent: false, scope: None, reason: None,
        action: Some(h::BAction { risks: vec![h::Risk::Payment, h::Risk::Submit], op: h::Op::Click, origin: "https://shop.example".into(),
            url: "https://shop.example/checkout?step=2".into(), target: Some(h::Target { role: "button".into(), name: "결제하기".into() }),
            destination: some("https://pay.example/confirm"), text: None, dialog: None, fill: None, insecure: false, remember: true, files: None,
            image: Some(h::Image { id: "cap-1".into(), width: 1280, height: 800 }), rect_json: some("{\"x\":0.5,\"y\":0.25,\"width\":0.2,\"height\":0.05}") }) };
    i
}
fn question_item() -> h::Item {
    let mut i = blank(h::Kind::Question);
    i.has_questions = true;
    i.questions = vec![h::Question { question: "어느 쪽으로 할까?".into(), header: "선택".into(), multi_select: false,
        options: (0..3).map(|j| h::Opt { label: format!("보기 {j}"), description: "그대로 진행".into() }).collect() }];
    i
}
fn mcp_item() -> h::Item {
    let mut i = blank(h::Kind::McpTool);
    i.mcp = Some(h::Mcp { label: "lair_app".into(), tool: "run_app_action".into() });
    i
}
fn mixed(k: usize) -> h::Item {
    match k % 5 { 0 => plan_item(), 1 => browser_item(), 2 => command_item(), 3 => question_item(), _ => mcp_item() }
}
fn waits(n: usize) -> Vec<h::Wait> {
    (0..n).map(|k| h::Wait { id: format!("wait-{k}"), kind: h::WKind::Handoff, at: "2026-12-10T00:00:00.000Z".into(), state: h::WState::Waiting,
        reason: some("로그인이 필요해"), url: some("https://shop.example/login"), ended_at: None, auto: None }).collect()
}
fn cell_case(name: &str) -> Case {
    let ctx = h::Ctx { lang: Some(h::Lang::Ko), session: Some(h::Sess { settings_assistant: false, run_as: false }) };
    let manual = |item| h::AItem { item, auto: false, rowless: false };
    let auto = |k: usize, item| h::AItem { item, auto: true, rowless: k % 3 == 0 };
    let (items, browser, w): (Vec<h::AItem>, bool, usize) = match name {
        "turn_approvals_S" => (vec![manual(command_item())], false, 0),
        "turn_approvals_M" => ((0..5).map(|k| manual(mixed(k))).chain((0..5).map(|k| auto(k, mixed(k + 2)))).collect(), true, 3),
        "turn_approvals_L" => ((0..50).map(|k| manual(mixed(k))).chain((0..50).map(|k| auto(k, mixed(k + 2)))).collect(), true, 20),
        other => panic!("unknown cell {other}"),
    };
    Case { items, exec: Some(h::Mode::Ask), ctx, structured: true, browser, waits: waits(w) }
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
