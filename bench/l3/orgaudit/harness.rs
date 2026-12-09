#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, Read};
use std::time::Instant;

use sol as abi;

type PortVec<T> = Vec<T>;

fn port_vec<T>(values: impl ExactSizeIterator<Item = T>) -> PortVec<T> {
    let mut out = PortVec::with_capacity(values.len());
    for value in values {
        out.push(value);
    }
    out
}

fn port_input(text: &str) -> String {
    text.to_owned()
}

fn port_optional(origin: &Option<String>) -> Option<String> {
    origin.clone()
}

#[cfg(pruv_llvm)]
fn port_output(text: sol::pruv_owned::PruvText) -> String {
    text.into_string()
}
#[cfg(not(pruv_llvm))]
fn port_output(text: String) -> String {
    text
}


type Fields<'a> = std::str::SplitWhitespace<'a>;

fn next<'a>(fields: &mut Fields<'a>) -> &'a str {
    fields.next().expect("missing wire field")
}

fn number<T: std::str::FromStr>(fields: &mut Fields<'_>) -> T
where T::Err: std::fmt::Debug {
    next(fields).parse().unwrap()
}

fn flag(fields: &mut Fields<'_>) -> bool {
    match next(fields) {
        "0" => false,
        "1" => true,
        value => panic!("invalid flag {value}"),
    }
}

fn unhex(token: &str) -> String {
    let digits = token.strip_prefix('s').unwrap();
    assert_eq!(digits.len() % 2, 0);
    String::from_utf8((0..digits.len()).step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn text(fields: &mut Fields<'_>) -> String {
    unhex(next(fields))
}

fn opt(fields: &mut Fields<'_>) -> Option<String> {
    let token = next(fields);
    (token != "-").then(|| unhex(token))
}

fn texts(fields: &mut Fields<'_>) -> Vec<String> {
    let n: usize = number(fields);
    (0..n).map(|_| text(fields)).collect()
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("s");
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn debug_wire(value: impl std::fmt::Debug) -> String {
    hex(format!("{value:?}").as_bytes())
}


fn actor_text_wire(value: sol::ActorText) -> String { debug_wire(value) }

fn action_line_wire(value: sol::ActionLine) -> String { debug_wire(value) }

fn detail_line_wire(value: Vec<sol::Label>) -> String { debug_wire(value) }

fn port_provider(r: &hand::ProviderIn) -> abi::ProviderIn {
    abi::ProviderIn {
        has_oidc: r.has_oidc,
        saved_issuer: port_input(&r.saved_issuer),
        saved_revision: port_input(&r.saved_revision),
        saved_label: port_input(&r.saved_label),
        domains: port_vec(r.domains.iter().map(|value| port_input(value))),
        issuer: port_input(&r.issuer),
        client_id: port_input(&r.client_id),
        secret: port_input(&r.secret),
        label: port_input(&r.label),
        domains_text: port_input(&r.domains_text),
        form_for_matches: r.form_for_matches,
    }
}

fn port_audit(r: &hand::AuditIn) -> abi::AuditIn {
    abi::AuditIn {
        person_name: port_optional(&r.person_name),
        device_name: port_optional(&r.device_name),
        project_name: port_optional(&r.project_name),
        person_id: port_optional(&r.person_id),
        device_id: port_optional(&r.device_id),
        project_id: port_optional(&r.project_id),
        from: port_optional(&r.from),
        before: port_optional(&r.before),
        to: port_optional(&r.to),
        after: port_optional(&r.after),
        role: port_optional(&r.role),
        run: port_optional(&r.run),
        changed: port_optional(&r.changed),
        reason: port_optional(&r.reason),
        result: port_optional(&r.result),
    }
}

fn port_actor(r: &hand::ActorIn) -> abi::ActorIn {
    abi::ActorIn {
        kind: match r.kind {
            hand::ActorKind::OwnerWindow => abi::ActorKind::OwnerWindow,
            hand::ActorKind::OwnerDevice => abi::ActorKind::OwnerDevice,
            hand::ActorKind::Participant => abi::ActorKind::Participant,
            hand::ActorKind::System => abi::ActorKind::System,
            hand::ActorKind::Anonymous => abi::ActorKind::Anonymous,
        },
        id: port_input(&r.id),
        via: match r.via {
            hand::Via::Web => abi::Via::Web,
            hand::Via::Desktop => abi::Via::Desktop,
        },
        actor_name: port_optional(&r.actor_name),
        device_name: port_optional(&r.device_name),
        person_name: port_optional(&r.person_name),
        project_name: port_optional(&r.project_name),
    }
}

#[derive(Clone, Copy)]
enum Lane { Cases, Hand, Port }

const REPEATS: u128 = 64;

fn time<T>(mut call: impl FnMut() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..REPEATS { black_box(call()); }
    start.elapsed().as_nanos()
}

fn pair(h: impl std::fmt::Display, p: impl std::fmt::Display) -> String {
    format!("{h}\t{p}")
}

fn row(line: &str, lane: Lane) -> (String, u128) {
    let mut f = line.split_whitespace();
    macro_rules! lanes {
        ($h:expr, $p:expr, |$hand:ident, $port:ident| $wire:expr) => {{
            assert!(f.next().is_none());
            match lane {
                Lane::Cases => {
                    let $hand = $h;
                    let $port = $p;
                    ($wire, 0)
                }
                Lane::Hand => (String::new(), time(|| $h)),
                Lane::Port => (String::new(), time(|| $p)),
            }
        }};
    }
    match next(&mut f) {
        "tail6" => {
            let id = text(&mut f);
            lanes!(hand::tail6(black_box(&id)), sol::tail6(black_box(&id)),
                |h, p| pair(hex(h.as_bytes()), hex(port_output(p).as_bytes())))
        }
        "limit_value" => {
            let raw = text(&mut f);
            lanes!(hand::limit_value(&raw), sol::limit_value(&raw), |h, p| pair(debug_wire(h), debug_wire(p)))
        }
        "limit_text" => {
            let token = next(&mut f);
            let value = (token != "-").then(|| token.parse::<i64>().unwrap());
            lanes!(hand::limit_text(value), sol::limit_text(value),
                |h, p| pair(hex(h.as_bytes()), hex(port_output(p).as_bytes())))
        }
        "provider_key" => {
            let has_oidc = flag(&mut f);
            let issuer = text(&mut f);
            let revision = text(&mut f);
            lanes!(hand::provider_key(has_oidc, &issuer, &revision), sol::provider_key(has_oidc, &issuer, &revision),
                |h, p| pair(hex(h.as_bytes()), hex(port_output(p).as_bytes())))
        }
        "provider_dirty" => {
            let row = hand::ProviderIn {
                has_oidc: flag(&mut f),
                saved_issuer: text(&mut f),
                saved_revision: text(&mut f),
                saved_label: text(&mut f),
                domains: texts(&mut f),
                issuer: text(&mut f),
                client_id: text(&mut f),
                secret: text(&mut f),
                label: text(&mut f),
                domains_text: text(&mut f),
                form_for_matches: flag(&mut f),
            };
            let port = port_provider(&row);
            lanes!(hand::provider_dirty(&row), sol::provider_dirty(&port),
                |h, p| pair(u8::from(h), u8::from(p)))
        }
        "non_sign_in_devices" => {
            let n: usize = number(&mut f);
            let rows: Vec<_> = (0..n).map(|_| hand::DeviceRow {
                revoked: flag(&mut f), person: flag(&mut f), sign_in: flag(&mut f),
            }).collect();
            let port = port_vec(rows.iter().map(|row| abi::DeviceRow {
                revoked: row.revoked, person: row.person, sign_in: row.sign_in,
            }));
            lanes!(hand::non_sign_in_devices(black_box(&rows)), sol::non_sign_in_devices(black_box(&port)),
                |h, p| pair(h, p))
        }
        "actor_text" => {
            let kind = match next(&mut f) {
                "owner-window" => hand::ActorKind::OwnerWindow,
                "owner-device" => hand::ActorKind::OwnerDevice,
                "participant" => hand::ActorKind::Participant,
                "system" => hand::ActorKind::System,
                "anonymous" => hand::ActorKind::Anonymous,
                value => panic!("invalid actor kind {value}"),
            };
            let row = hand::ActorIn {
                kind, id: text(&mut f),
                via: if flag(&mut f) { hand::Via::Web } else { hand::Via::Desktop },
                actor_name: opt(&mut f), device_name: opt(&mut f),
                person_name: opt(&mut f), project_name: opt(&mut f),
            };
            let port = port_actor(&row);
            lanes!(hand::actor_text(&row), sol::actor_text(&port),
                |h, p| pair(debug_wire(h), actor_text_wire(p)))
        }
        "action_line" => {
            let category = text(&mut f);
            let action = text(&mut f);
            let row = hand::AuditIn {
                person_name: opt(&mut f),
                device_name: opt(&mut f),
                project_name: opt(&mut f),
                person_id: opt(&mut f),
                device_id: opt(&mut f),
                project_id: opt(&mut f),
                from: opt(&mut f),
                before: opt(&mut f),
                to: opt(&mut f),
                after: opt(&mut f),
                role: opt(&mut f),
                run: opt(&mut f),
                changed: opt(&mut f),
                reason: opt(&mut f),
                result: opt(&mut f),
            };
            let port = port_audit(&row);
            lanes!(hand::action_line(black_box(&category), black_box(&action), black_box(&row)),
                sol::action_line(black_box(&category), black_box(&action), black_box(&port)),
                |h, p| pair(debug_wire(h), action_line_wire(p)))
        }
        "detail_line" => {
            let key = text(&mut f);
            let values = texts(&mut f);
            lanes!(hand::detail_line(black_box(&key), black_box(&values)),
                sol::detail_line(black_box(&key), black_box(&values)),
                |h, p| pair(debug_wire(h), detail_line_wire(p)))
        }
        value => panic!("unknown operation {value}"),
    }
}

fn main() {
    let mut data = String::new();
    io::stdin().read_to_string(&mut data).unwrap();
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in data.lines() { println!("{}", row(line, Lane::Cases).0); }
        }
        "perf" => {
            let lane = match args[3].as_str() {
                "hand" => Lane::Hand,
                "pruv" => Lane::Port,
                value => panic!("unknown lane {value}"),
            };
            let ns: u128 = data.lines().map(|line| {
                assert_eq!(line.split_whitespace().next(), Some(args[2].as_str()));
                row(line, lane).1
            }).sum();
            println!("{}", ns / REPEATS);
        }
        _ => panic!("expected cases or perf"),
    }
}
