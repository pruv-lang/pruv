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
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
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
fn wkind(x: &str) -> h::WKind { match x { "handoff" => h::WKind::Handoff, "takeover" => h::WKind::Takeover, _ => panic!("bad wait kind {x}") } }
fn wstate(x: &str) -> h::WState { match x { "waiting" => h::WState::Waiting, "returned" => h::WState::Returned, "closed" => h::WState::Closed, _ => panic!("bad wait state {x}") } }
fn auto(x: &str) -> h::Auto { match x { "idle" => h::Auto::Idle, "untouched" => h::Auto::Untouched, _ => panic!("bad auto {x}") } }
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
fn wait(f: &mut It) -> h::Wait {
    let (id, kind, at, state) = (text(f), wkind(take(f)), text(f), wstate(take(f)));
    let (reason, url, ended_at) = (otext(f), otext(f), otext(f));
    h::Wait { id, kind, at, state, reason, url, ended_at, auto: ostr_enum(take(f), auto) }
}

enum Case {
    Summary(h::BApproval, h::Lang),
    Parts(h::BApproval),
    Waits(Vec<h::Wait>),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "s" => { let a = approval(&mut f); Case::Summary(a, lang(take(&mut f))) }
            "p" => Case::Parts(approval(&mut f)),
            "w" => Case::Waits(list(&mut f, wait)),
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// The summary answers "N" (undefined) or "S" + text, so one string carries both.
fn summary_text(v: Option<String>) -> String { match v { None => "N".to_string(), Some(s) => format!("S{s}") } }

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn lang(x: h::Lang) -> e::Lang { match x { h::Lang::Ko => e::Lang::Ko, h::Lang::En => e::Lang::En } }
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
        fn wait(w: &h::Wait) -> e::Wait {
            e::Wait {
                id: t(&w.id), kind: match w.kind { h::WKind::Handoff => e::WKind::Handoff, h::WKind::Takeover => e::WKind::Takeover }, at: t(&w.at),
                state: match w.state { h::WState::Waiting => e::WState::Waiting, h::WState::Returned => e::WState::Returned, h::WState::Closed => e::WState::Closed },
                reason: opt(&w.reason, |s| t(s)), url: opt(&w.url, |s| t(s)), ended_at: opt(&w.ended_at, |s| t(s)),
                auto: w.auto.map(|a| match a { h::Auto::Idle => e::Auto::Idle, h::Auto::Untouched => e::Auto::Untouched }),
            }
        }
        pub enum Rec { Summary(e::BApproval, e::Lang), Parts(e::BApproval), Waits(Vec<e::Wait>) }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Summary(a, l) => Rec::Summary(approval(a), lang(*l)),
                Case::Parts(a) => Rec::Parts(approval(a)),
                Case::Waits(ws) => Rec::Waits(list(ws, wait)),
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Summary(a, l) => summary_text(sol::browser_summary_of(a, *l).map(|s| s.as_str().to_string())),
                Rec::Parts(a) => sol::browser_approval_parts(a).as_str().to_string(),
                Rec::Waits(ws) => sol::browser_waits_of(ws).as_str().to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Summary(a, l) => { black_box(sol::browser_summary_of(black_box(a), *l)); }
                Rec::Parts(a) => { black_box(sol::browser_approval_parts(black_box(a))); }
                Rec::Waits(ws) => { black_box(sol::browser_waits_of(black_box(ws))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 {
            Case::Summary(a, l) => summary_text(h::browser_summary_of(a, *l)),
            Case::Parts(a) => h::browser_approval_parts(a),
            Case::Waits(ws) => h::browser_waits_of(ws),
        }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Summary(a, l) => { black_box(h::browser_summary_of(black_box(a), *l)); }
            Case::Parts(a) => { black_box(h::browser_approval_parts(black_box(a))); }
            Case::Waits(ws) => { black_box(h::browser_waits_of(black_box(ws))); }
        }
    }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// summary_S: browser-origin accepted, short origin, 1e6 calls. parts_M: pending browser-action with 8 risks, 4 KiB text and dialog, a profile fill of 12 kinds,
// 64 files, an image and a rect, 1e5 calls. summary_M: browser-handoff with a 4 KiB reason holding paths to scrub, 1e5 calls. waits_L: 2000 waits with 300-char
// reasons holding paths, 100 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn big(unit: &str, n: usize) -> String { clip(&unit.repeat(n / unit.len() + 1), n) }
fn approval_case(kind: h::AKind, status: h::AStatus) -> h::BApproval {
    h::BApproval { kind, status, origin: None, url: None, tab_id: None, handoff_agent: false, scope: None, reason: None, action: None }
}
fn cell_case(name: &str) -> Case {
    match name {
        "summary_S" => {
            let mut a = approval_case(h::AKind::BrowserOrigin, h::AStatus::Accepted);
            a.origin = some("https://example.com");
            Case::Summary(a, h::Lang::Ko)
        }
        "parts_M" => {
            let mut a = approval_case(h::AKind::BrowserAction, h::AStatus::Pending);
            a.origin = some("https://example.com");
            a.url = some("https://example.com/checkout?a=1");
            a.tab_id = some("tab-0042");
            a.scope = Some(h::Scope::Project);
            a.action = Some(h::BAction {
                risks: vec![h::Risk::Payment, h::Risk::Delete, h::Risk::Send, h::Risk::Account, h::Risk::Submit, h::Risk::UnknownRisk, h::Risk::Credential, h::Risk::Upload],
                op: h::Op::FillProfile, origin: "https://example.com".into(), url: "https://example.com/checkout?a=1".into(),
                target: Some(h::Target { role: "button".into(), name: "결제하기 \"Pay\"".into() }), destination: some("https://pay.example.com/ok"),
                text: Some(big("입력 텍스트 \"quoted\" \\ line\n", 4096)), dialog: Some(big("다이얼로그 문구 😀 ", 4096)),
                fill: Some(h::Fill { part: h::Part::Profile, kinds: vec![h::ProfKind::Name, h::ProfKind::GivenName, h::ProfKind::FamilyName, h::ProfKind::Organization,
                    h::ProfKind::Email, h::ProfKind::Tel, h::ProfKind::Country, h::ProfKind::PostalCode, h::ProfKind::AddressLevel1, h::ProfKind::AddressLevel2,
                    h::ProfKind::AddressLine1, h::ProfKind::AddressLine2], count: 12, section: Some(h::Section::Shipping), index: Some(2) }),
                insecure: true, remember: true,
                files: Some(h::Files { items: (0..64).map(|i| h::FileInfo { name: format!("첨부 파일 {i:03}.txt"), size: i * 1024 }).collect() }),
                image: Some(h::Image { id: "img-42".into(), width: 1920, height: 1080 }),
                rect_json: some("{\"x\":0.25,\"y\":0.5,\"width\":0.125,\"height\":0.0625}"),
            });
            Case::Parts(a)
        }
        "summary_M" => {
            let mut a = approval_case(h::AKind::BrowserHandoff, h::AStatus::Pending);
            a.handoff_agent = true;
            a.reason = Some(big("로그인이 필요해 /Users/me/Library/x 를 열어줘 (\"~/y\") ", 4096));
            Case::Summary(a, h::Lang::En)
        }
        "waits_L" => Case::Waits((0..2000).map(|i| h::Wait { id: format!("wait-{i:05}"), kind: if i % 2 == 0 { h::WKind::Handoff } else { h::WKind::Takeover },
            at: "2026-12-10T00:00:00.000Z".into(), state: h::WState::Waiting, reason: Some(big("사용자 확인 필요 /Users/me/a b.txt (/c) ", 300)),
            url: some("https://example.com/login"), ended_at: None, auto: Some(h::Auto::Idle) }).collect()),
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
