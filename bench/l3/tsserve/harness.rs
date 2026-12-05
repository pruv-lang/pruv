#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-FG harness: `cases <file>` prints `<hand>#<pruv>` per case line; `perf <rounds> <n> <cell>` times both lanes.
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
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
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
    fn b(&mut self) -> bool { self.i() == 1 }
}

// ---------------------------------------------------------------- parsed host facts
struct Tcp { key: String, truthy: bool, https: bool, fwd: bool, fwd_str: bool, fwd_text: String }
struct Web { key: String, handler: bool, proxy_str: bool, proxy: String, path_str: bool, path: String, text_str: bool }
struct Fg { obj: bool, tcp: Vec<(String, bool)>, web: Vec<String>, fun: Vec<String> }
struct Cfg { tcp: Vec<Tcp>, web: Vec<Web>, fun: Vec<(String, bool)>, fg: Vec<Fg> }
struct Read {
    status_ok: bool, backend: i64, state: String, has_id: bool, id: String, dns: String, https: bool,
    timed: bool, has_code: bool, code: i64, status_err: String, serve_err: String, serve_out: String, cfg_ok: bool, cfg: Cfg,
}
struct Op {
    op: i64, force: bool, port: i64, has_view: bool, view: i64, has_settings: bool, settings: i64, files: Vec<bool>, write_ok: bool,
    mark: Option<(String, i64, String)>, reads: Vec<Read>, err: String, out: String, timed: bool, has_code: bool, code: i64, urls: Vec<String>,
}

fn parse_cfg(t: &mut Toks) -> Cfg {
    let n = t.i();
    let tcp = (0..n).map(|_| Tcp { key: t.s(), truthy: t.b(), https: t.b(), fwd: t.b(), fwd_str: t.b(), fwd_text: t.s() }).collect();
    let n = t.i();
    let web = (0..n).map(|_| Web { key: t.s(), handler: t.b(), proxy_str: t.b(), proxy: t.s(), path_str: t.b(), path: t.s(), text_str: t.b() }).collect();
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
    let write_ok = t.b();
    let has = t.b();
    let (node, mport, target) = (t.s(), t.i(), t.s());
    let mark = if has { Some((node, mport, target)) } else { None };
    let n = t.i();
    let reads = (0..n).map(|_| parse_read(t)).collect();
    let (err, out, timed, has_code, code) = (t.s(), t.s(), t.b(), t.b(), t.i());
    let n = t.i();
    let urls = (0..n).map(|_| t.s()).collect();
    Op { op, force, port, has_view, view, has_settings, settings, files, write_ok, mark, reads, err, out, timed, has_code, code, urls }
}

// The state the judge projects: phase;servePort;address;command;offCommand;existingProxy;approvalUrl;hint;detail;owned;httpsAllowed;suggested
#[derive(Clone)]
struct State {
    phase: i64, serve_port: i64, address: Option<String>, command: String, off_command: String, existing: Option<String>,
    approval: Option<String>, hint: bool, detail: Option<String>, owned: Option<bool>, https: Option<bool>, suggested: i64,
}
fn opt(v: &Option<String>) -> String { v.as_ref().map(|s| hx(s.as_bytes())).unwrap_or_else(|| "-".into()) }
fn tri(v: Option<bool>) -> String { v.map(|b| (b as i64).to_string()).unwrap_or_else(|| "-".into()) }
fn proj(s: &State, mark: &Option<(String, i64, String)>) -> String {
    let m = match mark { Some((n, p, t)) => format!("{},{p},{}", hx(n.as_bytes()), hx(t.as_bytes())), None => "-".into() };
    format!("{};{};{};{};{};{};{};{};{};{};{};{}|{m}", s.phase, s.serve_port, opt(&s.address), hx(s.command.as_bytes()),
            hx(s.off_command.as_bytes()), opt(&s.existing), opt(&s.approval), s.hint as i64, opt(&s.detail), tri(s.owned), tri(s.https),
            if s.suggested > 0 { s.suggested.to_string() } else { "-".into() })
}
fn d(key: &str) -> Option<String> { Some(format!("desktopRemote.tsServe.{key}")) }

macro_rules! driver {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::*;
            struct Host<'a> { op: &'a Op, bin: usize, r: i64, mark: Option<(String, i64, String)> }
            impl<'a> Host<'a> {
                fn binary(&mut self) -> bool { let f = self.op.files[self.bin.min(self.op.files.len() - 1)]; self.bin += 1; f }
                fn read(&mut self) -> &'a Read { self.r = (self.r + 1).min(self.op.reads.len() as i64 - 1); &self.op.reads[self.r as usize] }
            }
            fn base(port: i64, sp: i64, phase: i64) -> State {
                State { phase, serve_port: sp, address: None, command: st($m::tailscale_serve_command(port, sp)),
                        off_command: st($m::tailscale_serve_off_command(sp)), existing: None, approval: None, hint: false, detail: None,
                        owned: None, https: None, suggested: 0 }
            }
            fn reason_or(text: &str, or: &str) -> String { let r = st($m::reason(text)); if r.is_empty() { or.to_string() } else { r } }

            // inspect (l191-258): returns the state, the phase code and whether a node id was read
            fn inspect(h: &mut Host, port: i64, has_view: bool, view: i64) -> (State, i64, bool) {
                let op = h.op;
                let has_settings = op.has_settings;
                let provisional = $m::pick_serve_port(has_view, view, false, 0, has_settings, op.settings);
                let file_ok = h.binary();
                let rd = if file_ok { Some(h.read()) } else { None };
                let status_ok = rd.map_or(false, |r| r.status_ok);
                let node = match rd { Some(r) if r.has_id => r.id.clone(), _ => String::new() };
                let (has_mark, mnode, mport, mtarget) = match &h.mark {
                    Some((n, p, t)) => (true, n.clone(), *p, t.clone()), None => (false, String::new(), 0, String::new()) };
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
                    h.mark = None;
                }
                (s, code, !node.is_empty())
            }

            pub fn op_case(t: &mut Toks) -> String {
                let op = parse_op(t);
                let mut h = Host { op: &op, bin: 0, r: -1, mark: op.mark.clone() };
                let (before, _, _) = inspect(&mut h, op.port, op.has_view, op.view);
                let s = match op.op {
                    0 => before,
                    1 => serve_on(&mut h, before),
                    _ => serve_off(&mut h, before),
                };
                proj(&s, &h.mark)
            }

            fn serve_on(h: &mut Host, before: State) -> State {
                let op = h.op;
                let sp = before.serve_port;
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
                let url = op.urls.iter().find(|u| $m::is_approval_url(u));
                let c = $m::serve_on_check(url.is_some(), $m::is_denied(&op.err, &op.out));
                if c == 8 {
                    return State { phase: 8, approval: url.cloned(), detail: d("approval"), ..before };
                }
                if c == 9 {
                    return State { phase: 9, hint: true, detail: d("denied"), ..before };
                }
                let (after, _, has_node) = inspect(h, op.port, true, sp);
                let a = $m::serve_on_after(after.phase, has_node);
                if $m::phase_of(a) == 6 {
                    if !$m::flag_of(a) {
                        return State { owned: Some(false), ..after };
                    }
                    let node = h.op.reads[h.r as usize].id.clone();
                    if op.write_ok && $m::is_valid_serve_port(sp) {
                        h.mark = Some((node, sp, st($m::target(op.port))));
                    }
                    return State { owned: Some(op.write_ok), ..after };
                }
                let why = st($m::fail_reason(&op.err, &op.out, op.timed, op.has_code, op.code));
                State { phase: 1, detail: d(&format!("failed|reason={why}")), ..after }
            }

            fn serve_off(h: &mut Host, before: State) -> State {
                let op = h.op;
                let sp = before.serve_port;
                let owned = before.owned == Some(true);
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
                let (after, _, _) = inspect(h, op.port, true, sp);
                let mark_match = matches!(&h.mark, Some((_, p, _)) if *p == sp);
                let a = $m::serve_off_after(after.phase, $m::is_denied(&op.err, &op.out), mark_match);
                match $m::phase_of(a) {
                    7 => {
                        if $m::flag_of(a) {
                            h.mark = None;
                        }
                        after
                    }
                    9 => State { phase: 9, hint: true, detail: d("denied"), ..after },
                    _ => {
                        let why = st($m::fail_reason(&op.err, &op.out, op.timed, op.has_code, op.code));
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
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, cell: &str) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut tk = Vec::new();
    let mut wk = Vec::new();
    let mut fk = Vec::new();
    for k in 0..n {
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
    let (tk, wk, fk, ts, rs) = (&tk, &wk, &fk, &targets, &rows);
    macro_rules! ip {
        ($m:ident, $r:expr) => {{ let r = $r; $m::inspect_phase(r[0] == 1, r[1] == 1, r[2], r[3] == 1, r[4] == 1, r[5] == 1, r[6] == 1,
            r[7] == 1, r[8] == 1, r[9] == 1, r[10] == 1, r[11] == 1, r[12] == 1, r[13] == 1, r[14] == 1, r[15] == 1, r[16] == 1,
            r[17] == 1, r[18], r[19], r[20] == 1) }};
    }
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = match cell {
        "used_ports" => vec![
            ("used_ports_hand", Box::new(move || hand::used_ports(black_box(tk), black_box(wk), black_box(fk)).codes().iter().map(|&x| x as u64).sum())),
            ("used_ports_pruv", Box::new(move || sol::used_ports(black_box(tk), black_box(wk), black_box(fk)).codes().iter().map(|&x| x as u64).sum())),
        ],
        "same_target" => vec![
            ("same_target_hand", Box::new(move || (0..n).map(|k| { let t = &ts[k % 64]; hand::same_target(black_box(&t.0), t.1) as u64 }).sum())),
            ("same_target_pruv", Box::new(move || (0..n).map(|k| { let t = &ts[k % 64]; sol::same_target(black_box(&t.0), t.1) as u64 }).sum())),
        ],
        "inspect_phase" => vec![
            ("inspect_phase_hand", Box::new(move || (0..n).map(|k| ip!(hand, black_box(&rs[k % 64])) as u64).sum())),
            ("inspect_phase_pruv", Box::new(move || (0..n).map(|k| ip!(sol, black_box(&rs[k % 64])) as u64).sum())),
        ],
        c => panic!("perf cell {c}"),
    };
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}#{}", dh::case(line), ds::case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <cell>"),
    }
}
