#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

const PHASES: [&str; 10] = ["missing", "error", "needs-login", "needs-machine-auth",
    "stopped", "conflict", "on", "ready", "needs-approval", "denied"];
const PREFIX: &str = "desktopRemote.tsServe.";

fn ints(field: &str) -> Vec<i64> {
    if field == "-" { return Vec::new(); }
    field.split(',').map(|part| part.parse().unwrap()).collect()
}

// Fixture strings contain only ASCII identifier and punctuation characters.
fn quote(s: &str) -> String { format!(r#""{s}""#) }
fn array(parts: &[String]) -> String { format!("[{}]", parts.join(",")) }
fn object(parts: &[String]) -> String { format!("{{{}}}", parts.join(",")) }
fn port(value: i64) -> String {
    if value < 0 { "null".into() } else { value.to_string() }
}
fn address(id: i64) -> String { format!("h{id}.example") }
fn origin(id: i64) -> String { format!("https://{}", address(id)) }
fn addresses(ids: &[i64]) -> String {
    array(&ids.iter().map(|&id| quote(&origin(id))).collect::<Vec<_>>())
}

#[derive(Clone, Copy)]
struct State { phase: i64, id: i64, owned: bool }
impl State {
    fn parse(field: &str) -> Self {
        let v = ints(field);
        Self { phase: v[0], id: v[1], owned: v[2] != 0 }
    }

    fn render(self, detail: &str) -> String {
        let addr = if self.id == 0 { "null".into() } else { quote(&address(self.id)) };
        array(&[quote(PHASES[self.phase as usize]), quote(detail), addr])
    }
}

struct View {
    port: i64,
    enabled: bool,
    addresses: Vec<i64>,
    flags: Vec<i64>,
    origins: Vec<i64>,
}

struct Host<'a> {
    views: &'a [&'a str],
    cursor: usize,
    trace: Vec<String>,
}
impl Host<'_> {
    fn current(&mut self) -> View {
        self.trace.push(format!(r#"["current",{}]"#, self.cursor));
        let parts: Vec<_> = self.views[self.cursor].split(':').map(ints).collect();
        self.cursor += 1;
        let header = &parts[0];
        View {
            port: header[0], enabled: header[1] != 0, addresses: parts[1].clone(),
            flags: if header[2] == 0 { Vec::new() } else { parts[2].clone() },
            origins: if header[2] == 0 { Vec::new() } else { parts[3].clone() },
        }
    }

    fn call(&mut self, name: &str, requested: i64, force: Option<bool>, answer: State) -> State {
        let settings = self.current().port;
        let force = force.map_or("null".into(), |value| value.to_string());
        self.trace.push(format!(r#"["{name}",{},{},{force},8765,"marker"]"#,
            port(requested), port(settings)));
        answer
    }

    fn save(&mut self, patch: &[String]) {
        self.trace.push(format!(r#"["save",{}]"#, object(patch)));
    }

    fn remove(&mut self, id: i64) {
        let mut list = self.current().addresses;
        list.retain(|&item| item != id);
        self.save(&[format!(r#""addresses":{}"#, addresses(&list))]);
    }
}

struct Script {
    requested: i64,
    force: bool,
    max: i64,
    mark: i64,
    old: State,
    peek: State,
    closed: State,
    served: State,
    back: State,
}

macro_rules! lane {
    ($name:ident, $core:ident) => {
        mod $name {
            use super::*;

            fn run_once(host: &mut Host<'_>, s: &Script, on: bool) -> String {
                if s.requested >= 0 && !(1..=65535).contains(&s.requested) {
                    return format!(r#"["{PREFIX}invalidPort"]"#);
                }
                if !on {
                    let off = host.call("off", s.requested, Some(s.force), s.closed);
                    let listed = off.id != 0 && off.phase == 7 && host.current().addresses.contains(&off.id);
                    if $core::off_save(off.id != 0, off.phase == 7, listed) == 1 {
                        host.remove(off.id);
                    }
                    return off.render("scripted");
                }
                let port_given = s.requested >= 0;
                if port_given {
                    host.trace.push(r#"["mark","marker"]"#.into());
                }
                let mut moving = false;
                let mut old_id = 0;
                if $core::moving_stage(port_given, port_given && s.mark >= 0, s.mark != s.requested) == 1 {
                    let old = host.call("read", s.mark, None, s.old);
                    match $core::moving_verdict(old.phase, old.owned) {
                        1 => { moving = true; old_id = old.id; }
                        2 => return old.render("scripted"),
                        _ => (),
                    }
                }
                let peek = host.call("read", s.requested, None, s.peek);
                // The moving guard precedes the settings read, so give it neutral address flags.
                if $core::peek_verdict(moving, peek.phase, false, false, false, 0, s.max) == 1 {
                    return peek.render("scripted");
                }
                let ids = host.current().addresses;
                if $core::peek_verdict(moving, peek.phase, peek.id != 0, ids.contains(&peek.id),
                    old_id != 0 && ids.contains(&old_id), ids.len() as i64, s.max) == 2
                {
                    return State { phase: 1, ..peek }.render(&format!("{PREFIX}addressesFull"));
                }
                if moving {
                    let closed = host.call("off", s.mark, None, s.closed);
                    match $core::close_verdict(closed.phase) {
                        0 => (),
                        1 => return closed.render(&format!("{PREFIX}closeOldFailed:{}", s.mark)),
                        _ => return closed.render("scripted"),
                    }
                }
                let served = host.call("on", s.requested, None, s.served);
                if $core::reopen_needed(moving, served.phase) == 1 {
                    let back = host.call("on", s.mark, None, s.back);
                    let listed = back.phase != 6 && old_id != 0 && host.current().addresses.contains(&old_id);
                    if $core::reopen_verdict(back.phase, listed) == 2 { host.remove(old_id); }
                    return served.render("scripted");
                }
                if $core::open_ok(served.phase, served.id != 0) == 0 {
                    return served.render("scripted");
                }

                let now = host.current();
                let binding_hits = old_id != 0 && now.flags.iter().zip(&now.origins)
                    .any(|(&flag, &id)| flag != 0 && id == old_id);
                let settings_port = if now.port < 0 { 443 } else { now.port };
                let plan = $core::patch_plan(old_id != 0 && now.addresses.contains(&old_id),
                    now.addresses.contains(&served.id), now.addresses.len() as i64, s.max, now.enabled,
                    port_given && s.requested != settings_port, binding_hits);
                let mut patch = Vec::new();
                if plan & 1 != 0 {
                    let replaced = $core::replace_origin(&now.addresses, old_id, served.id);
                    patch.push(format!(r#""addresses":{}"#, addresses(replaced.ints())));
                } else if plan & 2 != 0 {
                    let mut appended = now.addresses;
                    appended.push(served.id);
                    patch.push(format!(r#""addresses":{}"#, addresses(&appended)));
                }
                let mut tailscale = Vec::new();
                if plan & 8 != 0 { tailscale.push(r#""enabled":true"#.into()); }
                if plan & 16 != 0 { tailscale.push(format!(r#""servePort":{}"#, s.requested)); }
                if !tailscale.is_empty() { patch.push(format!(r#""tailscale":{}"#, object(&tailscale))); }
                if plan & 32 != 0 {
                    let codes = $core::bindings_rebind(&now.flags, &now.origins, old_id, served.id);
                    let mut bindings = Vec::new();
                    for (i, &code) in codes.ints().iter().enumerate() {
                        if code == 0 { continue; }
                        let (id, upstream) = if code == 2 { (served.id, address(served.id)) }
                            else { (now.origins[i], "original".into()) };
                        let tunnel = if now.flags[i] == 0 { "other" } else { "tailscale" };
                        bindings.push(format!(r#"{{"channelOrigin":"{}","id":{i},"tunnel":"{tunnel}","upstreamHost":"{upstream}"}}"#, origin(id)));
                    }
                    patch.push(format!(r#""web":{{"bindings":{}}}"#, array(&bindings)));
                }
                if plan & 64 != 0 { host.save(&patch); }
                if plan & 4 != 0 { return served.render(&format!("{PREFIX}addressesFullOpen")); }
                served.render("scripted")
            }

            pub fn case(line: &str) -> String {
                let w: Vec<_> = line.split('\t').collect();
                if w[0] == "L" {
                    let pair = ints(w[1]);
                    let list = $core::replace_origin(&ints(w[2]), pair[0], pair[1]);
                    let codes = $core::bindings_rebind(&ints(w[3]), &ints(w[4]), pair[0], pair[1]);
                    let code_json = array(&codes.ints().iter().map(i64::to_string).collect::<Vec<_>>());
                    return array(&[addresses(list.ints()), code_json]);
                }
                let c = ints(w[1]);
                let script = Script {
                    requested: c[1], force: c[2] != 0, max: c[3], mark: c[6],
                    old: State::parse(w[2]), peek: State::parse(w[3]), closed: State::parse(w[4]),
                    served: State::parse(w[5]), back: State::parse(w[6]),
                };
                let mut host = Host { views: &w[7..], cursor: 0, trace: Vec::new() };
                let on = c[0] != 0;
                let busy = format!(r#"["{PREFIX}busy"]"#);
                let start = $core::serve_gate(false, false, false) == 0;
                let next = if w[0] == "G" {
                    Some($core::serve_gate(start, on == (c[4] != 0), c[1] == c[5]))
                } else { None };
                let first = if start { run_once(&mut host, &script, on) } else { busy.clone() };
                if let Some(next) = next {
                    let second = if next == 1 { first.clone() } else { busy };
                    return array(&[array(&host.trace), (next == 1).to_string(), first, second]);
                }
                array(&[array(&host.trace), first])
            }

            pub fn perf(rounds: usize) {
                let mut rng = 2026_u64;
                let mut draw = || {
                    rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                    rng >> 32
                };
                let tuples: Vec<_> = (0..20_000).map(|_| (draw(), (draw() % 11) as i64)).collect();
                measure(concat!(stringify!($core), "/patch_plan M"), rounds, || {
                    tuples.iter().map(|&(f, count)| {
                        let f = black_box(f);
                        $core::patch_plan(f & 1 != 0, f & 2 != 0, count, 5, f & 4 != 0,
                            f & 8 != 0, f & 16 != 0)
                    }).sum()
                });
                let ids: Vec<i64> = (0..1_000).map(|_| (draw() % 32) as i64).collect();
                measure(concat!(stringify!($core), "/replace_origin L"), rounds, || {
                    (0..500).map(|_| $core::replace_origin(black_box(&ids), 3, 9).ints()
                        .iter().sum::<i64>()).sum()
                });
                measure(concat!(stringify!($core), "/serve_gate+moving_verdict tiny"), rounds, || {
                    (0..500_000).map(|i| {
                        let x = black_box(i);
                        $core::serve_gate(x % 2 == 0, x % 3 == 0, x % 5 == 0)
                            + $core::moving_verdict(x % 10, x % 3 == 0)
                    }).sum()
                });
            }
        }
    };
}
lane!(hand_lane, hand);
lane!(pruv_lane, sol);

fn measure(name: &str, rounds: usize, run: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut check = black_box(run());
    for _ in 0..rounds {
        let start = Instant::now();
        assert_eq!(black_box(run()), check);
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    check = black_box(check);
    println!("smoke {name}: median={} ns check={check}", samples[rounds / 2]);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "perf" {
        let rounds = args[2].parse().unwrap();
        hand_lane::perf(rounds);
        pruv_lane::perf(rounds);
        return;
    }
    let run = match args[1].as_str() {
        "hand" => hand_lane::case,
        "pruv" => pruv_lane::case,
        _ => panic!("unknown lane"),
    };
    for line in io::stdin().lock().lines() { println!("{}", run(&line.unwrap())); }
}
