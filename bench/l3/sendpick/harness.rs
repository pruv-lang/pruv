#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use hand::{Host, ListIn, Turn, TurnStatus};
use std::{env, fs, hint::black_box, time::Instant};

#[cfg(llvm)]
use sol::{pruv_elements as abi, pruv_owned::PruvOwned as Owned};
#[cfg(not(llvm))]
use sol as abi;

#[cfg(llvm)]
type PortVec<T> = Owned<T>;
#[cfg(not(llvm))]
type PortVec<T> = Vec<T>;
#[cfg(llvm)]
type PortText = sol::pruv_owned::PruvText;
#[cfg(not(llvm))]
type PortText = String;

#[cfg(llvm)]
fn port_index(value: abi::PruvOption<usize>) -> Option<usize> {
    match value { abi::PruvOption::Some(i) => Some(i), abi::PruvOption::None => None }
}
#[cfg(not(llvm))]
fn port_index(value: Option<usize>) -> Option<usize> { value }

#[cfg(llvm)]
fn pack<T: sol::pruv_owned::PruvElement>(values: impl ExactSizeIterator<Item = T>) -> PortVec<T> {
    let mut result = Owned::with_capacity(values.len());
    for value in values { result.push(value); }
    result
}
#[cfg(not(llvm))]
fn pack<T>(values: impl ExactSizeIterator<Item = T>) -> PortVec<T> {
    values.collect()
}
fn text(s: &str) -> PortText {
    #[cfg(llvm)]
    { Owned::from_str(s) }
    #[cfg(not(llvm))]
    { s.to_owned() }
}
fn as_text(s: &PortText) -> &str {
    #[cfg(llvm)]
    { std::str::from_utf8(s.as_slice()).unwrap() }
    #[cfg(not(llvm))]
    { s }
}
fn port_turn(t: &Turn) -> abi::Turn {
    let status = match t.status {
        TurnStatus::Running => abi::TurnStatus::Running,
        TurnStatus::Completed => abi::TurnStatus::Completed,
        TurnStatus::Failed => abi::TurnStatus::Failed,
        TurnStatus::Cancelled => abi::TurnStatus::Cancelled,
    };
    abi::Turn { status, reply: port_option(t.reply.as_deref()), prompt: text(&t.prompt) }
}
fn port_turns(turns: &[Turn]) -> PortVec<abi::Turn> {
    pack(turns.iter().map(port_turn))
}
fn port_host(h: &Host) -> abi::Host {
    abi::Host { host_id: text(&h.host_id), name: text(&h.name), current: h.current }
}
fn port_hosts(hosts: &[Host]) -> PortVec<abi::Host> {
    pack(hosts.iter().map(port_host))
}
#[cfg(llvm)]
fn port_option(s: Option<&str>) -> abi::PruvOption<PortText> {
    match s { Some(t) => abi::PruvOption::Some(text(t)), None => abi::PruvOption::None }
}
#[cfg(not(llvm))]
fn port_option(s: Option<&str>) -> Option<PortText> { s.map(text) }
fn port_list(input: &ListIn) -> abi::ListIn {
    abi::ListIn { loading: input.loading, failed: input.failed, picked: port_option(input.picked.as_deref()),
        rows: pack(input.rows.iter().map(|s| text(s))), new_chat: input.new_chat }
}
fn port_pick(output: &abi::ListOut) -> Option<&str> {
    #[cfg(llvm)]
    { match &output.picked { abi::PruvOption::Some(t) => Some(as_text(t)), abi::PruvOption::None => None } }
    #[cfg(not(llvm))]
    { output.picked.as_deref() }
}

fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn opt(s: &str) -> Option<String> { (s != "-").then(|| unhex(s)) }
fn enc(s: Option<&str>) -> String { s.map(hex).unwrap_or_else(|| "-".into()) }
fn bit(b: bool) -> String { u8::from(b).to_string() }
fn flag(s: &str) -> bool { match s { "1" => true, "0" => false, _ => panic!("bad boolean") } }
fn error(value: Option<impl std::fmt::Debug>, locked: bool) -> String {
    format!("{},{}", value.map(|e| format!("{e:?}")).unwrap_or_else(|| "-".into()), bit(locked))
}
fn turn_case(index: Option<usize>, all: Option<String>) -> String {
    let index = index.map(|i| i.to_string()).unwrap_or_else(|| "-1".into());
    format!("{index},{}", enc(all.as_deref()))
}
const LABELS: (&str, &str, &str) = ("request", "reply", "truncated:200");

fn cases(line: &str) -> (String, String) {
    let fields: Vec<_> = line.split('\t').collect();
    let f = &fields[1..];
    match fields[0] {
        "steps" => {
            let (a,b,c) = hand::last_turn_steps();
            let (x,y,z) = sol::last_turn_steps();
            (format!("{a},{b},{c}"), format!("{x},{y},{z}"))
        }
        "error" => {
            let code = opt(f[0]);
            (error(hand::send_error_code(&code), hand::lock_on_error(&code)),
             error(sol::send_error_code(&code), sol::lock_on_error(&code)))
        }
        "turns" => {
            let turns: Vec<_> = f.chunks_exact(3).map(|t| Turn {
                status: match t[0] {
                    "running" => TurnStatus::Running, "completed" => TurnStatus::Completed,
                    "failed" => TurnStatus::Failed, "cancelled" => TurnStatus::Cancelled,
                    _ => panic!("bad turn status"),
                },
                reply: opt(t[1]), prompt: unhex(t[2]),
            }).collect();
            let port = port_turns(&turns);
            let (req, rep, cut) = LABELS;
            (turn_case(hand::last_replied(&turns), hand::content_all(&turns, req, rep, cut)),
             turn_case(port_index(sol::last_replied(&port)), sol::content_all(&port, req, rep, cut)))
        }
        "hosts" => {
            let wired = flag(f[0]);
            let hosts: Vec<_> = f[1..].chunks_exact(3).map(|h| Host {
                host_id: unhex(h[0]), name: unhex(h[1]), current: flag(h[2]),
            }).collect();
            let port = port_hosts(&hosts);
            let mut a = vec![bit(hand::available(&hosts, wired))];
            let mut b = vec![bit(sol::available(&port, wired))];
            for h in hand::receivable(&hosts, wired) {
                a.extend([hex(&h.host_id), hex(&h.name), bit(h.current)]);
            }
            for h in sol::receivable(&port, wired).as_slice() {
                b.extend([hex(as_text(&h.host_id)), hex(as_text(&h.name)), bit(h.current)]);
            }
            (a.join(","), b.join(","))
        }
        "view" => view_case(f),
        _ => panic!("bad operation"),
    }
}

fn view_case(f: &[&str]) -> (String, String) {
    let (session, host) = (unhex(f[0]), unhex(f[1]));
    let input = ListIn { loading: f[3] == "loading", failed: f[3] == "failed", picked: opt(f[2]),
        new_chat: flag(f[6]), rows: f[10..].iter().map(|s| unhex(s)).collect() };
    let (busy, closed, sending, unconfirmed) = (flag(f[4]), flag(f[5]), flag(f[7]), flag(f[8]));
    let count: usize = f[9].parse().unwrap();
    let (loading, new_chat, picked) = (input.loading, input.new_chat, &input.picked);
    let a = hand::paint_list(&input);
    let b = sol::paint_list(&port_list(&input));
    let mut hand_fields = vec![
        hex(&hand::target_key(&session, &host, picked)),
        bit(hand::locked(sending, unconfirmed)),
        bit(hand::send_disabled(busy, loading, picked.is_some(), new_chat, sending, unconfirmed)),
        bit(hand::submit_blocked(busy, loading, sending, unconfirmed)),
        bit(hand::submit_stale(closed, sending, unconfirmed)),
        format!("{:?}", hand::pill_mode(count)),
        format!("{:?}", a.view), enc(a.picked.as_deref()), bit(a.new_chat),
    ];
    let mut port_fields = vec![
        hex(as_text(&sol::target_key(&session, &host, picked))),
        bit(sol::locked(sending, unconfirmed)),
        bit(sol::send_disabled(busy, loading, picked.is_some(), new_chat, sending, unconfirmed)),
        bit(sol::submit_blocked(busy, loading, sending, unconfirmed)),
        bit(sol::submit_stale(closed, sending, unconfirmed)),
        format!("{:?}", sol::pill_mode(i64::try_from(count).unwrap())),
        port_view(&b.view).into(), enc(port_pick(&b)), bit(b.new_chat),
    ];
    let new = new_chat.then_some(None);
    let rows = input.rows.iter().filter(|_| !loading && !input.failed).map(|id| Some(id.clone()));
    for id in new.into_iter().chain(rows) {
        let key = enc(id.as_deref());
        hand_fields.push(format!("{key}:{}", bit(hand::row_selected(picked, &id))));
        port_fields.push(format!("{key}:{}", bit(sol::row_selected(picked, &id))));
    }
    (hand_fields.join(","), port_fields.join(","))
}

fn measure<T>(rounds: usize, mut call: impl FnMut(usize) -> T) {
    let start = Instant::now();
    for i in 0..rounds { black_box(call(i)); }
    println!("{{\"ns_per_call\":{}}}", start.elapsed().as_nanos() as f64 / rounds as f64);
}
fn perf(cell: &str, rounds: usize, lane: &str) {
    match cell {
        "content_all-S" | "content_all-M" | "last_replied-S" => {
            let sizes: &[usize] = if cell == "content_all-M" { &[20, 80, 200] } else { &[1, 8, 20] };
            let turn = |i: usize| Turn {
                status: if i % 3 == 0 { TurnStatus::Completed } else { TurnStatus::Running },
                reply: Some(if i % 19 == 0 { String::new() }
                    else if i % 7 == 0 { " \u{3000} ".to_owned() }
                    else if cell == "content_all-M" {
                        if i % 17 == 0 { "x".repeat(4096) } else { "x".repeat(1 + i * 197 % 4096) }
                    } else { "x".repeat(i * 13) }),
                prompt: " \u{feff}question ".into(),
            };
            let (req, rep, cut) = LABELS;
            if lane == "hand" {
                let turns: Vec<Vec<_>> = sizes.iter().map(|&n| (0..n).map(turn).collect()).collect();
                if cell == "last_replied-S" { measure(rounds, |i| hand::last_replied(black_box(&turns[i % turns.len()]))); }
                else { measure(rounds, |i| hand::content_all(black_box(&turns[i % turns.len()]), black_box(req), black_box(rep), black_box(cut))); }
            } else {
                let port: Vec<_> = sizes.iter().map(|&n| pack((0..n).map(|i| port_turn(&turn(i))))).collect();
                if cell == "last_replied-S" { measure(rounds, |i| sol::last_replied(black_box(&port[i % port.len()]))); }
                else { measure(rounds, |i| sol::content_all(black_box(&port[i % port.len()]), black_box(req), black_box(rep), black_box(cut))); }
            }
        }
        "send_error_code-tiny" => {
            let codes = [None, Some("unconfirmed".into()), Some("remote-denied".into()), Some("unknown".into())];
            if lane == "hand" { measure(rounds * 1000, |i| hand::send_error_code(black_box(&codes[i % codes.len()]))); }
            else { measure(rounds * 1000, |i| sol::send_error_code(black_box(&codes[i % codes.len()]))); }
        }
        "receivable-S" => {
            let sizes = [0, 4, 16, 64];
            let host = |i| Host {
                host_id: format!("host-{i}"), name: format!("Host {i}"), current: i == 0,
            };
            if lane == "hand" {
                let hosts: Vec<Vec<_>> = sizes.iter().map(|&n| (0..n).map(host).collect()).collect();
                measure(rounds, |i| hand::receivable(black_box(&hosts[i % hosts.len()]), black_box(true)));
            }
            else {
                let port: Vec<_> = sizes.iter().map(|&n| pack((0..n).map(|i| port_host(&host(i))))).collect();
                measure(rounds, |i| sol::receivable(black_box(&port[i % port.len()]), black_box(true)));
            }
        }
        _ => panic!("bad smoke cell"),
    }
}
fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "cases" => for line in fs::read_to_string(&args[2]).unwrap().lines() {
            let (hand, port) = cases(line);
            println!("{hand}|{port}");
        },
        "perf" => perf(&args[2], args[3].parse().unwrap(), &args[4]),
        _ => panic!("bad command"),
    }
}

fn port_view(view: &abi::View) -> &str {
    match view {
        abi::View::Loading => "Loading", abi::View::Failed => "Failed",
        abi::View::Empty => "Empty", abi::View::Rows => "Rows",
    }
}
