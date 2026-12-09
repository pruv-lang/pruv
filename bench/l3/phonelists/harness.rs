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
fn onum(f: &mut It) -> Option<usize> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn engine(x: &str) -> h::Engine {
    match x {
        "codex" => h::Engine::Codex, "claude" => h::Engine::Claude, "agy" => h::Engine::Agy, "grok" => h::Engine::Grok,
        "opencode" => h::Engine::Opencode, "kiro" => h::Engine::Kiro, "qwen" => h::Engine::Qwen, "gemini" => h::Engine::Gemini,
        "copilot" => h::Engine::Copilot, "cursor" => h::Engine::Cursor, _ => panic!("bad engine {x}"),
    }
}
fn allow(f: &mut It) -> h::Allow {
    let id = text(f);
    let engine = engine(take(f));
    let tool = match take(f) { "bash" => h::Tool::Bash, "powershell" => h::Tool::Powershell, "exec" => h::Tool::Exec, x => panic!("bad tool {x}") };
    let (command, cwd, at) = (text(f), text(f), text(f));
    let from = match take(f) { "-" => None, "local" => Some(h::Origin::Local), "device" => Some(h::Origin::Device), x => panic!("bad from {x}") };
    h::Allow { id, engine, tool, command, cwd, at, from }
}
fn wire_arg(f: &mut It) -> h::WireArg {
    let name = text(f);
    let value = match take(f) { "s" => h::ArgVal::Str(text(f)), "n" => h::ArgVal::Num(text(f)), x => panic!("bad arg {x}") };
    h::WireArg { name, value }
}
fn send_res(f: &mut It) -> h::SendRes {
    let (session_id, ok, code, message) = (text(f), flag(f), otext(f), text(f));
    let i18n = match take(f) {
        "-" => None,
        "W" => { let (key, has_args) = (text(f), flag(f)); Some(h::WireText { key, has_args, args: list(f, wire_arg) }) }
        x => panic!("bad i18n {x}"),
    };
    h::SendRes { session_id, ok, code, message, i18n }
}
fn server(f: &mut It) -> h::Server {
    let (id, label, enabled, engine_on, scope_all, scope_project) = (text(f), text(f), flag(f), flag(f), flag(f), text(f));
    let auth = match take(f) { "-" => h::Auth::Absent, "signed-in" => h::Auth::SignedIn, "signing-in" => h::Auth::SigningIn, "other" => h::Auth::Other, x => panic!("bad auth {x}") };
    h::Server { id, label, enabled, engine_on, scope_all, scope_project, auth }
}
fn mcp_in(f: &mut It) -> h::McpIn {
    let servers = list(f, server);
    let off = list(f, text);
    let (has_session, temporary, engine_is_string, engine) = (flag(f), flag(f), flag(f), text(f));
    let (has_project, project, has_last, last_status, has_mode, mode) = (flag(f), text(f), flag(f), text(f), flag(f), text(f));
    h::McpIn { servers, off, has_session, temporary, engine_is_string, engine, has_project, project, has_last, last_status, has_mode, mode }
}

enum Case { Allows(Vec<h::Allow>, usize, Option<usize>), Sends(Vec<h::SendRes>), Mcp(h::McpIn) }

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "a" => { let items = list(&mut f, allow); let total = num(&mut f); Case::Allows(items, total, onum(&mut f)) }
            "m" => Case::Sends(list(&mut f, send_res)),
            "s" => Case::Mcp(mcp_in(&mut f)),
            x => panic!("bad op {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model into the Pruv lane's types.
mod ad_sol {
    use super::*;
    use super::sol as e;
    fn t(x: &str) -> String { x.to_string() }
    fn engine(x: h::Engine) -> e::Engine {
        match x {
            h::Engine::Codex => e::Engine::Codex, h::Engine::Claude => e::Engine::Claude, h::Engine::Agy => e::Engine::Agy,
            h::Engine::Grok => e::Engine::Grok, h::Engine::Opencode => e::Engine::Opencode, h::Engine::Kiro => e::Engine::Kiro,
            h::Engine::Qwen => e::Engine::Qwen, h::Engine::Gemini => e::Engine::Gemini, h::Engine::Copilot => e::Engine::Copilot,
            h::Engine::Cursor => e::Engine::Cursor,
        }
    }
    fn allow(a: &h::Allow) -> e::Allow {
        e::Allow { id: t(&a.id), engine: engine(a.engine),
            tool: match a.tool { h::Tool::Bash => e::Tool::Bash, h::Tool::Powershell => e::Tool::Powershell, h::Tool::Exec => e::Tool::Exec },
            command: t(&a.command), cwd: t(&a.cwd), at: t(&a.at),
            from: a.from.map(|f| match f { h::Origin::Local => e::Origin::Local, h::Origin::Device => e::Origin::Device }) }
    }
    fn wire(w: &h::WireText) -> e::WireText {
        e::WireText { key: t(&w.key), has_args: w.has_args, args: w.args.iter().map(|a| e::WireArg { name: t(&a.name),
            value: match &a.value { h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }).collect() }
    }
    fn send_res(r: &h::SendRes) -> e::SendRes {
        e::SendRes { session_id: t(&r.session_id), ok: r.ok, code: r.code.clone(), message: t(&r.message), i18n: r.i18n.as_ref().map(wire) }
    }
    fn server(s: &h::Server) -> e::Server {
        e::Server { id: t(&s.id), label: t(&s.label), enabled: s.enabled, engine_on: s.engine_on, scope_all: s.scope_all, scope_project: t(&s.scope_project),
            auth: match s.auth { h::Auth::Absent => e::Auth::Absent, h::Auth::SignedIn => e::Auth::SignedIn, h::Auth::SigningIn => e::Auth::SigningIn, h::Auth::Other => e::Auth::Other } }
    }
    pub enum Rec { Allows(Vec<e::Allow>, usize, Option<usize>), Sends(Vec<e::SendRes>), Mcp(e::McpIn) }
    pub fn rec(c: &Case) -> Rec {
        match c {
            Case::Allows(a, n, x) => Rec::Allows(a.iter().map(allow).collect(), *n, *x),
            Case::Sends(r) => Rec::Sends(r.iter().map(send_res).collect()),
            Case::Mcp(m) => Rec::Mcp(e::McpIn { servers: m.servers.iter().map(server).collect(), off: m.off.clone(), has_session: m.has_session,
                temporary: m.temporary, engine_is_string: m.engine_is_string, engine: t(&m.engine), has_project: m.has_project, project: t(&m.project),
                has_last: m.has_last, last_status: t(&m.last_status), has_mode: m.has_mode, mode: t(&m.mode) }),
        }
    }
    pub fn exec(r: &Rec) -> Option<String> {
        Some(match r {
            Rec::Allows(a, n, x) => sol::command_allows_of(a, *n, *x).as_str().to_string(),
            Rec::Sends(s) => sol::multi_send_of(s).as_str().to_string(),
            Rec::Mcp(m) => sol::session_mcp_of(m).as_str().to_string(),
        })
    }
    // timed: the shaped text is dropped as returned (no copy).
    pub fn shape(r: &Rec) {
        match r {
            Rec::Allows(a, n, x) => { black_box(sol::command_allows_of(black_box(a), *n, *x)); }
            Rec::Sends(s) => { black_box(sol::multi_send_of(black_box(s))); }
            Rec::Mcp(m) => { black_box(sol::session_mcp_of(black_box(m))); }
        }
    }
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> Option<String> {
        Some(match r.0 {
            Case::Allows(a, n, x) => h::command_allows_of(a, *n, *x),
            Case::Sends(s) => h::multi_send_of(s),
            Case::Mcp(m) => h::session_mcp_of(m),
        })
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Allows(a, n, x) => { black_box(h::command_allows_of(black_box(a), *n, *x)); }
            Case::Sends(s) => { black_box(h::multi_send_of(black_box(s))); }
            Case::Mcp(m) => { black_box(h::session_mcp_of(black_box(m))); }
        }
    }
}

// ---------------------------------------------------------------- perf cells (smoke)
// allows-M: 50 items with every field, 1e5 calls. send-S: 1 ok target, 1e6 calls. send-M: 20 failed targets with i18n
// args and path messages, 1e5 calls. mcp-M: 30 usable servers, 10 off, 1e5 calls.
fn cell_case(name: &str) -> Case {
    match name {
        "allows-M" => Case::Allows((0..50).map(|i| h::Allow { id: format!("allow-{i:04}"), engine: h::Engine::Claude, tool: h::Tool::Bash,
            command: format!("npm run test -- --filter \"case {i}\"\n"), cwd: "/Users/me/project/한글 폴더".into(), at: "2026-12-10T00:00:00.000Z".into(),
            from: Some(if i % 2 == 0 { h::Origin::Local } else { h::Origin::Device }) }).collect(), 120, Some(50)),
        "send-S" => Case::Sends(vec![h::SendRes { session_id: "session-0001".into(), ok: true, code: None, message: String::new(), i18n: None }]),
        "send-M" => Case::Sends((0..20).map(|i| h::SendRes { session_id: format!("session-{i:04}"), ok: false, code: Some("busy".into()),
            message: format!("대화 {i} 를 열 수 없어: /Users/me/project/file-{i}.txt"),
            i18n: Some(h::WireText { key: "send.failed".into(), has_args: true, args: vec![
                h::WireArg { name: "path".into(), value: h::ArgVal::Str(format!("(/Users/me/project/{i}) 확인")) },
                h::WireArg { name: "count".into(), value: h::ArgVal::Num(format!("{i}")) }] }) }).collect()),
        "mcp-M" => Case::Mcp(h::McpIn { servers: (0..30).map(|i| h::Server { id: format!("server-{i:04}"), label: format!("서버 {i}"), enabled: true, engine_on: true,
                scope_all: i % 2 == 0, scope_project: if i % 2 == 0 { String::new() } else { "project-0001".into() },
                auth: if i % 4 == 0 { h::Auth::Other } else { h::Auth::Absent } }).collect(),
            off: (0..10).map(|i| format!("server-{:04}", i * 3)).collect(), has_session: true, temporary: false, engine_is_string: true, engine: "claude".into(),
            has_project: true, project: "project-0001".into(), has_last: true, last_status: "completed".into(), has_mode: true, mode: "normal".into() }),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let rec = $a::rec(&case);
            bench(lane, name, rounds, calls, || { $a::shape(&rec); });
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


fn answer(x: Option<String>) -> String { match x { Some(s) => hex(&s), None => "-".to_string() } }

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", answer(ad_hand::exec(&ad_hand::rec(&case))), answer(ad_sol::exec(&ad_sol::rec(&case))));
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
