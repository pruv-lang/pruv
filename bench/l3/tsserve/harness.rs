#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-FG harness: `cases <file>` prints `<hand>#<pruv>` per case line; `perf <n> <cell> <lane>` times both lanes.
// run.py fills in the paths of the compiled Pruv module and the hand Rust. Case lines are the judge's host prep
// (judge.mjs): what the host reads and parses (CLI results, JSON fields with their JS type checks, map entries of the
// parsed serve config, the owned mark); strings are `x<UTF-8 hex>`. Every decision of inspect / serveOn / serveOff is a
// call into the module (inspect_phase, the serve_on_* / serve_off_* gates, used_ports / free_port, reason, ...); the
// driver only does the host steps Lair does around them (pop the binary, read status / serve, read / write / remove
// the mark file) and builds the state the judge projects. The same driver (a macro) runs over both modules.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(size: usize) {
    ALLOCS.fetch_add(1, Ordering::Relaxed);
    let live = LIVE.fetch_add(size as u64, Ordering::Relaxed) + size as u64;
    PEAK.fetch_max(live, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(size);
        System.realloc(p, l, size)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hx(b: &[u8]) -> String { let mut o = String::new(); for c in b { o.push_str(&format!("{c:02x}")); } o }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn st<T: Text>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

struct Toks<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Toks<'a> {
    fn w(&mut self) -> &'a str { self.0.next().unwrap() }
    fn s(&mut self) -> String { let w = self.w(); assert!(w.starts_with('x'), "{w}"); unhex(&w[1..]) }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn optional_port(&mut self) -> Option<i64> {
        match self.w() { "-" => None, value => Some(value.parse().unwrap()) }
    }
    fn b(&mut self) -> bool { self.i() == 1 }
}

// ---------------------------------------------------------------- parsed host facts
struct Tcp { key: String, truthy: bool, https: bool, fwd: bool, fwd_str: bool, fwd_text: String }
struct Web { key: String, handler: bool, proxy_str: bool, proxy: String, path_str: bool, path: String, text_str: bool, keys: Vec<String> }
struct Fg { obj: bool, tcp: Vec<(String, bool)>, web: Vec<String>, fun: Vec<String> }
struct Cfg { tcp: Vec<Tcp>, web: Vec<Web>, fun: Vec<(String, bool)>, fg: Vec<Fg> }
struct Read {
    status_ok: bool, backend: i64, state: String, has_id: bool, id: String, dns: String, https: bool,
    timed: bool, has_code: bool, code: i64, status_err: String, serve_err: String, serve_out: String, cfg_ok: bool, cfg: Cfg,
}
#[derive(Clone)]
struct Mark { node: String, port: i64, target: String, canvas: Option<i64> }

struct Act { err: String, out: String, timed: bool, has_code: bool, code: i64, urls: Vec<String> }
struct Script { reads: Vec<Read>, act: Act }
struct Op {
    op: i64, force: bool, port: i64, has_view: bool, view: i64, has_settings: bool, settings: i64,
    files: Vec<bool>, writes: Vec<bool>, mark: Option<Mark>, repeat: bool,
    work: Script, canvas: Option<(i64, Script)>,
}

fn parse_cfg(t: &mut Toks) -> Cfg {
    let n = t.i();
    let tcp = (0..n).map(|_| Tcp { key: t.s(), truthy: t.b(), https: t.b(), fwd: t.b(), fwd_str: t.b(), fwd_text: t.s() }).collect();
    let n = t.i();
    let web = (0..n).map(|_| Web { key: t.s(), handler: t.b(), proxy_str: t.b(), proxy: t.s(), path_str: t.b(), path: t.s(), text_str: t.b(), keys: { let n = t.i(); (0..n).map(|_| t.s()).collect() } }).collect();
    let n = t.i();
    let fun = (0..n).map(|_| (t.s(), t.b())).collect();
    let n = t.i();
    let fg = (0..n).map(|_| {
        let obj = t.b();
        let k = t.i();
        let tcp = (0..k).map(|_| (t.s(), t.b())).collect();
        let k = t.i();
        let web = (0..k).map(|_| t.s()).collect();
        let k = t.i();
        let fun = (0..k).map(|_| t.s()).collect();
        Fg { obj, tcp, web, fun }
    }).collect();
    Cfg { tcp, web, fun, fg }
}
fn parse_read(t: &mut Toks) -> Read {
    let (status_ok, backend, state, has_id, id) = (t.b(), t.i(), t.s(), t.b(), t.s());
    let _dns_str = t.b();
    let (dns, https, timed, has_code, code) = (t.s(), t.b(), t.b(), t.b(), t.i());
    let (status_err, serve_err, serve_out, cfg_ok) = (t.s(), t.s(), t.s(), t.b());
    let cfg = parse_cfg(t);
    Read { status_ok, backend, state, has_id, id, dns, https, timed, has_code, code, status_err, serve_err, serve_out, cfg_ok, cfg }
}
fn parse_op(t: &mut Toks) -> Op {
    let (op, force, port, has_view, view, has_settings, settings) = (t.i(), t.b(), t.i(), t.b(), t.i(), t.b(), t.i());
    let n = t.i();
    let files = (0..n).map(|_| t.b()).collect();
    let n = t.i();
    let writes = (0..n).map(|_| t.b()).collect();
    let has_mark = t.b();
    let mark = Mark { node: t.s(), port: t.i(), target: t.s(), canvas: t.optional_port() };
    let repeat = t.b();
    let work = parse_script(t);
    let canvas = t.optional_port().map(|port| (port, parse_script(t)));
    Op { op, force, port, has_view, view, has_settings, settings, files, writes,
        mark: has_mark.then_some(mark), repeat, work, canvas }
}

fn parse_script(t: &mut Toks) -> Script {
    let n = t.i();
    let reads = (0..n).map(|_| parse_read(t)).collect();
    let (err, out, timed, has_code, code) = (t.s(), t.s(), t.b(), t.b(), t.i());
    let n = t.i();
    let urls = (0..n).map(|_| t.s()).collect();
    Script { reads, act: Act { err, out, timed, has_code, code, urls } }
}

// The state the judge projects: phase;servePort;address;command;offCommand;existingProxy;approvalUrl;hint;detail;owned;httpsAllowed;suggested
#[derive(Clone)]
struct State {
    phase: i64, serve_port: i64, address: Option<String>, command: String, off_command: String, existing: Option<String>,
    approval: Option<String>, hint: bool, detail: Option<String>, owned: Option<bool>, https: Option<bool>, suggested: i64,
}
fn opt(v: &Option<String>) -> String { v.as_ref().map(|s| hx(s.as_bytes())).unwrap_or_else(|| "-".into()) }
fn tri(v: Option<bool>) -> String { v.map(|b| (b as i64).to_string()).unwrap_or_else(|| "-".into()) }
fn mark_proj(mark: &Mark) -> String {
    let canvas = mark.canvas.map_or_else(|| "-".into(), |p| p.to_string());
    format!("{},{},{},{canvas}", hx(mark.node.as_bytes()), mark.port, hx(mark.target.as_bytes()))
}

fn proj(s: &State, mark: Option<&Mark>, effects: &[String]) -> String {
    let m = mark.map_or_else(|| "-".into(), mark_proj);
    format!("{};{};{};{};{};{};{};{};{};{};{};{}|{m}|{}", s.phase, s.serve_port, opt(&s.address), hx(s.command.as_bytes()),
            hx(s.off_command.as_bytes()), opt(&s.existing), opt(&s.approval), s.hint as i64, opt(&s.detail), tri(s.owned), tri(s.https),
            if s.suggested > 0 { s.suggested.to_string() } else { "-".into() }, effects.join(";"))
}

fn d(key: &str) -> Option<String> { Some(format!("desktopRemote.tsServe.{key}")) }

macro_rules! driver {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::*;
            struct Host<'a> {
                op: &'a Op, bin: usize, work_read: usize, canvas_read: usize, write: usize,
                mark: Option<Mark>, effects: Vec<String>,
            }
            impl<'a> Host<'a> {
                fn binary(&mut self) -> bool { let f = self.op.files[self.bin.min(self.op.files.len() - 1)]; self.bin += 1; f }
                fn read(&mut self, view: Option<i64>) -> &'a Read {
                    let (script, cursor) = match &self.op.canvas {
                        Some((port, script)) if Some(*port) == view => (script, &mut self.canvas_read),
                        _ => (&self.op.work, &mut self.work_read),
                    };
                    let rd = &script.reads[(*cursor).min(script.reads.len() - 1)];
                    *cursor += 1;
                    rd
                }
                fn read_effect(&mut self, view: Option<i64>, args: &[&str]) {
                    let port = view.map_or_else(|| "-".into(), |p| p.to_string());
                    let args = args.iter().map(|s| hx(s.as_bytes())).collect::<Vec<_>>().join(",");
                    self.effects.push(format!("R:{port}:{args}"));
                }
                fn command(&mut self, port: i64, args: &[impl Text]) -> &'a Act {
                    let args = args.iter().map(|arg| hx(arg.bytes())).collect::<Vec<_>>().join(",");
                    self.effects.push(format!("C:{args}"));
                    match &self.op.canvas {
                        Some((canvas, script)) if *canvas == port => &script.act,
                        _ => &self.op.work.act,
                    }
                }
                fn write(&mut self, mark: Mark) -> bool {
                    let ok = self.op.writes[self.write.min(self.op.writes.len() - 1)];
                    self.write += 1;
                    self.effects.push(format!("W:{}:{}", mark_proj(&mark), ok as u8));
                    if ok {
                        self.mark = $m::is_valid_serve_port(mark.port).then_some(mark);
                    } else {
                        self.effects.push("X".into());
                    }
                    ok
                }
                fn remove(&mut self) {
                    self.effects.push("D".into());
                    self.mark = None;
                }
            }
            struct Inspected { state: State, node: String, vacant: bool }
            fn canvas_phase(phase: i64) -> $m::CanvasPhase {
                match phase {
                    6 => $m::CanvasPhase::On,
                    7 => $m::CanvasPhase::Ready,
                    5 => $m::CanvasPhase::Conflict,
                    _ => $m::CanvasPhase::Other,
                }
            }
            fn base(port: i64, sp: i64, phase: i64) -> State {
                State { phase, serve_port: sp, address: None, command: st($m::tailscale_serve_command(port, sp)),
                        off_command: st($m::tailscale_serve_off_command(sp)), existing: None, approval: None, hint: false, detail: None,
                        owned: None, https: None, suggested: 0 }
            }
            fn reason_or(text: &str, or: &str) -> String { let r = st($m::reason(text)); if r.is_empty() { or.to_string() } else { r } }

            // Script the CLI reads and project the compiled decision into the host state.
            fn inspect(h: &mut Host, port: i64, has_view: bool, view: i64) -> Inspected {
                let op = h.op;
                let has_settings = op.has_settings;
                let provisional = $m::pick_serve_port(has_view, view, false, 0, has_settings, op.settings);
                let file_ok = h.binary();
                let shown_port = has_view.then_some(view);
                let rd = if file_ok {
                    h.read_effect(shown_port, &["status", "--json"]);
                    Some(h.read(shown_port))
                } else { None };
                let status_ok = rd.map_or(false, |r| r.status_ok);
                let node = match rd { Some(r) if r.has_id => r.id.clone(), _ => String::new() };
                let (has_mark, mnode, mport, mtarget) = match &h.mark {
                    Some(mark) => (true, mark.node.clone(), mark.port, mark.target.clone()),
                    None => (false, String::new(), 0, String::new()),
                };
                let owned = $m::owned_here(has_mark, &mnode, &node);
                let sp = $m::pick_serve_port(has_view, view, owned, mport, has_settings, op.settings);
                let empty = Read { status_ok: false, backend: 4, state: String::new(), has_id: false, id: String::new(), dns: String::new(),
                    https: false, timed: false, has_code: false, code: 0, status_err: String::new(), serve_err: String::new(),
                    serve_out: String::new(), cfg_ok: false, cfg: Cfg { tcp: vec![], web: vec![], fun: vec![], fg: vec![] } };
                let r = rd.unwrap_or(&empty);
                let dns_ok = $m::has_dns(&r.dns);
                let serve_ok = !r.timed && (!r.has_code || r.code == 0);
                let is_empty = $m::serve_text_empty(&r.serve_out);
                let config_ok = is_empty || r.cfg_ok;
                let none = Cfg { tcp: vec![], web: vec![], fun: vec![], fg: vec![] };
                let cfg = if is_empty { &none } else { &r.cfg };
                let spk = sp.to_string();
                let key = st($m::serve_key(&r.dns, sp));
                let fg_uses = cfg.fg.iter().any(|f| {
                    let hit = f.obj && f.tcp.iter().any(|(k, v)| *k == spk && *v);
                    f.obj && $m::uses_port(hit, &f.web, sp)
                });
                let funnel_on = cfg.fun.iter().any(|(k, v)| *k == key && *v);
                let tcp = cfg.tcp.iter().find(|x| x.key == spk);
                let web = cfg.web.iter().find(|x| x.key == key);
                let handler = web.map_or(false, |w| w.handler);
                let proxy = match web { Some(w) if w.proxy_str => w.proxy.clone(), _ => String::new() };
                let path = match web { Some(w) if w.path_str => w.path.clone(), _ => String::new() };
                let proxy_same = $m::same_target(&proxy, port);
                let mark_same = $m::same_target(&mtarget, port);
                let code = $m::inspect_phase(file_ok, status_ok, r.backend, dns_ok, serve_ok, config_ok, fg_uses, funnel_on,
                    tcp.map_or(false, |x| x.truthy), tcp.map_or(false, |x| x.https), tcp.map_or(false, |x| x.fwd),
                    tcp.map_or(false, |x| x.fwd_str), handler, !proxy.is_empty(), proxy_same, !path.is_empty(),
                    web.map_or(false, |w| w.text_str), owned, mport, sp, mark_same);
                let phase = $m::phase_of(code);
                let sub = $m::sub_of(code);
                if phase >= 5 || (phase == 1 && sub >= 4) {
                    h.read_effect(shown_port, &["serve", "status", "--json"]);
                }
                let mut s = base(port, if phase == 0 || (phase == 1 && sub == 1) { provisional } else { sp }, phase);
                if phase >= 5 || (phase == 1 && sub >= 3) {
                    s.https = Some(r.https);
                }
                if $m::has_address(code) {
                    s.address = Some(st($m::address_of(&r.dns, sp)));
                }
                s.detail = match (phase, sub) {
                    (0, _) => d("missing"),
                    (1, 1) => d(&format!("readFailed|reason={}", reason_or(&r.status_err, "status"))),
                    (2, _) => d("needsLogin"),
                    (3, _) => d("needsMachineAuth"),
                    (4, _) => d("stopped"),
                    (1, 2) => d(&format!("notReady|state={}", r.state)),
                    (1, 3) => d("noDns"),
                    (1, 4) => d(&format!("readFailed|reason={}", reason_or(&r.serve_err, "serve status"))),
                    (1, 5) => d("readFailed|reason=serve status"),
                    (5, 1) => d(&format!("foregroundConflict|port={sp}")),
                    (5, 2) => d(&format!("funnelConflict|port={sp}")),
                    (5, 3) | (5, 4) => d(&format!("tcpConflict|port={sp}")),
                    _ => None,
                };
                if phase == 5 {
                    let existing = match sub {
                        1 => "foreground".to_string(), 2 => "funnel".to_string(),
                        3 => format!("TCP {}", tcp.unwrap().fwd_text), 4 => "TCP".to_string(),
                        5 => proxy.clone(), 6 => path.clone(), 7 => "text".to_string(), _ => "/".to_string(),
                    };
                    if sub >= 5 {
                        s.detail = d(&format!("conflict|existing={existing}|port={sp}"));
                    }
                    s.existing = Some(existing);
                    let mut tk: Vec<String> = cfg.tcp.iter().map(|x| x.key.clone()).collect();
                    let mut wk: Vec<String> = cfg.web.iter().map(|x| x.key.clone()).collect();
                    let mut fk: Vec<String> = cfg.fun.iter().map(|x| x.0.clone()).collect();
                    for f in cfg.fg.iter().filter(|f| f.obj) {
                        tk.extend(f.tcp.iter().map(|x| x.0.clone()));
                        wk.extend(f.web.iter().cloned());
                        fk.extend(f.fun.iter().cloned());
                    }
                    let used = $m::used_ports(&tk, &wk, &fk);
                    s.suggested = $m::free_port(&used, sp);
                }
                if phase == 6 {
                    s.owned = Some($m::flag_of(code));
                }
                if phase == 7 && $m::flag_of(code) {
                    h.remove();
                }
                let empty_keys = Vec::new();
                let handler_keys = web.map_or(&empty_keys, |w| &w.keys);
                let vacant = $m::canvas_vacant(canvas_phase(phase), tcp.is_some_and(|x| x.truthy), handler_keys);
                Inspected { state: s, node, vacant }
            }

            pub fn op_case(t: &mut Toks) -> String {
                let op = parse_op(t);
                let mark = op.mark.clone().map(|m| Mark { canvas: $m::canvas_mark_port(m.canvas), ..m });
                let mut h = Host { op: &op, bin: 0, work_read: 0, canvas_read: 0, write: 0,
                    mark, effects: Vec::new() };
                let mut one = || {
                    let before = inspect(&mut h, op.port, op.has_view, op.view);
                    let s = match op.op {
                        0 => before.state,
                        1 => serve_on(&mut h, before),
                        _ => serve_off(&mut h, before.state),
                    };
                    proj(&s, h.mark.as_ref(), &std::mem::take(&mut h.effects))
                };
                let first = one();
                if op.repeat { format!("{first}~{}", one()) } else { first }
            }

            fn open_canvas(h: &mut Host, work_port: i64, node: &str) {
                let file_ok = h.binary();
                let mark = h.mark.clone();
                let sp = $m::canvas_open_port(work_port, file_ok, mark.as_ref().map(|m| m.port),
                    mark.as_ref().map_or("", |m| m.node.as_str()), node);
                let Some(sp) = sp else { return };
                let before = inspect(h, h.op.port, true, sp);
                if !before.vacant { return; }
                h.command(sp, &$m::tailscale_serve_args(h.op.port, sp));
                let after = inspect(h, h.op.port, true, sp);
                if let Some(port) = $m::canvas_open_after(canvas_phase(after.state.phase), sp) {
                    h.write(Mark { canvas: Some(port), ..mark.unwrap() });
                }
            }

            fn serve_on(h: &mut Host, before: Inspected) -> State {
                let op = h.op;
                let Inspected { state: before, node, .. } = before;
                let sp = before.serve_port;
                if $m::canvas_backfill(canvas_phase(before.phase), before.owned == Some(true), !node.is_empty()) {
                    open_canvas(h, sp, &node);
                    return before;
                }
                let mut g = $m::serve_on_gate(before.phase, true);
                if g == -1 {
                    g = $m::serve_on_gate(before.phase, h.binary());
                }
                if g != -1 {
                    if before.phase == 7 {
                        let mut s = base(op.port, sp, 0);
                        s.detail = d("missing");
                        return s;
                    }
                    return before;
                }
                let act = h.command(sp, &$m::tailscale_serve_args(op.port, sp));
                let url = act.urls.iter().find(|u| $m::is_approval_url(u));
                let c = $m::serve_on_check(url.is_some(), $m::is_denied(&act.err, &act.out));
                if c == 8 {
                    return State { phase: 8, approval: url.cloned(), detail: d("approval"), ..before };
                }
                if c == 9 {
                    return State { phase: 9, hint: true, detail: d("denied"), ..before };
                }
                let Inspected { state: after, node, .. } = inspect(h, op.port, true, sp);
                let a = $m::serve_on_after(after.phase, !node.is_empty());
                if $m::phase_of(a) == 6 {
                    if !$m::flag_of(a) {
                        return State { owned: Some(false), ..after };
                    }
                    let written = h.write(Mark { node: node.clone(), port: sp, target: st($m::target(op.port)), canvas: None });
                    if written { open_canvas(h, sp, &node); }
                    return State { owned: Some(written), ..after };
                }
                let why = st($m::fail_reason(&act.err, &act.out, act.timed, act.has_code, act.code));
                State { phase: 1, detail: d(&format!("failed|reason={why}")), ..after }
            }

            fn close_canvas(h: &mut Host, sp: i64, mark: &Mark) -> bool {
                if !h.binary() { return false; }
                let before = inspect(h, h.op.port, true, sp);
                match $m::canvas_close_before(canvas_phase(before.state.phase), &before.node, &mark.node) {
                    $m::CanvasClose::Skip => return true,
                    $m::CanvasClose::Fail => return false,
                    $m::CanvasClose::Run => (),
                }
                h.command(sp, &$m::tailscale_serve_off_args(sp));
                let after = inspect(h, h.op.port, true, sp);
                $m::canvas_close_after(canvas_phase(after.state.phase))
            }

            fn serve_off(h: &mut Host, before: State) -> State {
                let op = h.op;
                let sp = before.serve_port;
                let owned = before.owned == Some(true);
                let mark = h.mark.clone();
                let mut g = $m::serve_off_gate(before.phase, owned, op.force, true);
                if g == -1 {
                    g = $m::serve_off_gate(before.phase, owned, op.force, h.binary());
                }
                if g != -1 {
                    if before.phase != 6 {
                        return before;
                    }
                    if g == 0 {
                        let mut s = base(op.port, sp, 0);
                        s.detail = d("missing");
                        return s;
                    }
                    return State { detail: d(&format!("notOwned|port={sp}")), ..before };
                }
                let plan = $m::off_plan(sp, mark.as_ref().map(|m| m.port), mark.as_ref().and_then(|m| m.canvas));
                let mut result = None;
                for step in [plan.first, plan.second] {
                    match step {
                        $m::OffStep::Done => (),
                        $m::OffStep::Canvas(port) => {
                            if !close_canvas(h, port, mark.as_ref().unwrap()) {
                                return State { phase: 1, detail: d(&format!("offFailed|reason={port}")), ..before };
                            }
                        }
                        $m::OffStep::Work(port) => {
                            result = Some(close_work(h, port, plan.mark_matches));
                        }
                    }
                }
                result.unwrap()
            }

            fn close_work(h: &mut Host, sp: i64, mark_matches: bool) -> State {
                let act = h.command(sp, &$m::tailscale_serve_off_args(sp));
                let after = inspect(h, h.op.port, true, sp).state;
                let a = $m::serve_off_after(after.phase, $m::is_denied(&act.err, &act.out), mark_matches);
                match $m::phase_of(a) {
                    7 => {
                        if $m::flag_of(a) { h.remove(); }
                        after
                    }
                    9 => State { phase: 9, hint: true, detail: d("denied"), ..after },
                    _ => {
                        let why = st($m::fail_reason(&act.err, &act.out, act.timed, act.has_code, act.code));
                        State { phase: 1, detail: d(&format!("offFailed|reason={why}")), ..after }
                    }
                }
            }

            fn keys(t: &mut Toks) -> Vec<String> { let n = t.i(); (0..n).map(|_| t.s()).collect() }

            pub fn case(line: &str) -> String {
                let mut t = Toks(line.split(' ').collect::<Vec<_>>().into_iter());
                match t.w() {
                    "O" => op_case(&mut t),
                    "T" => { let (v, p) = (t.s(), t.i()); ($m::same_target(&v, p) as i64).to_string() }
                    "U" => {
                        let cur = t.i();
                        let (tk, wk, fk) = (keys(&mut t), keys(&mut t), keys(&mut t));
                        $m::free_port(&$m::used_ports(&tk, &wk, &fk), cur).to_string()
                    }
                    "P" => { let v = t.s(); ($m::is_approval_url(&v) as i64).to_string() }
                    "R" => { let v = t.s(); hx($m::reason(&v).bytes()) }
                    k => panic!("case kind {k}"),
                }
            }
        }
    };
}
driver!(hand, dh);
driver!(sol, ds);

// Deterministic perf input. used_ports: n keys split over TCP (bare ports, some with spaces / `+` / junk), Web and
// AllowFunnel (`host:port`), one call per round. same_target: 64 targets around `http://127.0.0.1:<port>` (localhost,
// case, trailing slashes, spaces, other ports), n calls. inspect_phase: 64 fact rows that reach every phase, n calls.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
fn perf(n: usize, cell: &str, lane: &str) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut tk = Vec::new();
    let mut wk = Vec::new();
    let mut fk = Vec::new();
    let key_count = if cell == "used_ports" { n } else { 0 };
    for k in 0..key_count {
        let p = 1 + pick(&mut s, 65535);
        match k % 3 {
            0 => tk.push(match pick(&mut s, 8) { 0 => format!(" {p} "), 1 => format!("+{p}"), 2 => format!("{p}x"), _ => p.to_string() }),
            1 => wk.push(format!("host{}.tail1a2b.ts.net:{p}", pick(&mut s, 100))),
            _ => fk.push(format!("host{}.tail1a2b.ts.net:{p}", pick(&mut s, 100))),
        }
    }
    let targets: Vec<(String, i64)> = (0..64).map(|_| {
        let p = [3000, 80, 8080, 12345][pick(&mut s, 4)] as i64;
        let v = match pick(&mut s, 8) {
            0 => format!("http://127.0.0.1:{p}"), 1 => format!("http://localhost:{p}/"), 2 => format!("HTTP://LocalHost:{p}//"),
            3 => format!(" http://127.0.0.1:{p} "), 4 => format!("http://127.0.0.1:{}", p + 1), 5 => format!("http://127.0.0.1:{p}/x"),
            6 => format!("http://localhost:{p}//localhost"), _ => format!("http://127.0.0.1:{p}////"),
        };
        (v, p)
    }).collect();
    let rows: Vec<[i64; 21]> = (0..64).map(|k| {
        let mut r = [0i64; 21];
        for (i, x) in r.iter_mut().enumerate() {
            *x = match i { 2 => if k % 5 == 0 { pick(&mut s, 5) as i64 } else { 3 }, 18 | 19 => [443, 8443][pick(&mut s, 2)],
                           0 | 1 | 3 | 4 | 5 => (pick(&mut s, 12) != 0) as i64, _ => (pick(&mut s, 3) == 0) as i64 };
        }
        r
    }).collect();
    let handlers = vec![String::from("/other")];
    let empty = Vec::new();
    let (tk, wk, fk, ts, rs) = (&tk, &wk, &fk, &targets, &rows);
    macro_rules! ip {
        ($m:ident, $r:expr) => {{ let r = $r; $m::inspect_phase(r[0] == 1, r[1] == 1, r[2], r[3] == 1, r[4] == 1, r[5] == 1, r[6] == 1,
            r[7] == 1, r[8] == 1, r[9] == 1, r[10] == 1, r[11] == 1, r[12] == 1, r[13] == 1, r[14] == 1, r[15] == 1, r[16] == 1,
            r[17] == 1, r[18], r[19], r[20] == 1) }};
    }
    macro_rules! action {
        ($m:ident, $step:expr) => {{
            match $step {
                $m::OffStep::Canvas(port) => 2 * port as u64,
                $m::OffStep::Work(port) => port as u64,
                $m::OffStep::Done => 0,
            }
        }};
    }
    macro_rules! sample {
        ($m:ident) => {{
            let allocs = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let start = Instant::now();
            let check: u64 = match cell {
                "used_ports" => $m::used_ports(black_box(tk), black_box(wk), black_box(fk))
                    .codes().iter().map(|&x| x as u64).sum(),
                "same_target" => (0..n).map(|k| {
                    let t = &ts[k % 64];
                    $m::same_target(black_box(&t.0), t.1) as u64
                }).sum(),
                "inspect_phase" => (0..n).map(|k| ip!($m, black_box(&rs[k % 64])) as u64).sum(),
                "off_plan" => (0..n).map(|k| {
                    let k = black_box(k);
                    let plan = $m::off_plan(8443, (k % 2 == 0).then_some(8443), (k % 3 == 0).then_some(8448));
                    action!($m, plan.first) + 3 * action!($m, plan.second) + u64::from(plan.mark_matches)
                }).sum(),
                "canvas_open" => (0..n).map(|k| {
                    let k = black_box(k);
                    let keys = if k % 2 == 0 { &handlers } else { &empty };
                    let allowed = $m::canvas_vacant($m::CanvasPhase::Ready, k % 7 == 0, black_box(keys));
                    let port = $m::canvas_open_port(8443, allowed, Some(8443), black_box("nodeA"), black_box("nodeA"));
                    port.map_or(0, |port| $m::canvas_open_after($m::CanvasPhase::On, port).unwrap() as u64)
                }).sum(),
                _ => panic!("unknown cell {cell}"),
            };
            let ns = start.elapsed().as_nanos();
            let count = ALLOCS.load(Ordering::Relaxed) - allocs;
            let peak = PEAK.load(Ordering::Relaxed) - live;
            println!("{ns} {count} {peak} {}", black_box(check));
        }};
    }
    match lane {
        "hand" => sample!(hand),
        "pruv" => sample!(sol),
        _ => panic!("unknown lane {lane}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}#{}", dh::case(line), ds::case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases <file> | perf <n> <cell> <lane>"),
    }
}
