#[path = "@HAND@"]
mod hand;

#[cfg(port_lane)]
#[path = "@PORT@"]
mod port;

use std::io::{self, BufRead};

#[derive(Clone, Copy)]
struct Observation {
    kind: i64,
    number: f64,
}

struct Input {
    present: bool,
    modern: Observation,
    legacy: Observation,
    parent: Observation,
    project: Observation,
    own: Observation,
    summary: Observation,
}

fn read_input(line: &str) -> Input {
    let mut fields = line.split('\t');
    let present = fields.next().unwrap() == "1";
    let mut read = || Observation {
        kind: fields.next().unwrap().parse().unwrap(),
        number: f64::from_bits(u64::from_str_radix(fields.next().unwrap(), 16).unwrap()),
    };
    let input = Input {
        present,
        modern: read(),
        legacy: read(),
        parent: read(),
        project: read(),
        own: read(),
        summary: read(),
    };
    assert!(fields.next().is_none());
    input
}

macro_rules! lane {
    ($module:ident, $call:ident) => {
        fn $call(input: Input) {
            let Input { present, modern, legacy, parent, project, own, summary } = input;
            let global = $module::read_global(present, modern.kind, modern.number, legacy.kind, legacy.number);
            let inherited = $module::read_inherited(
                present, modern.kind, modern.number, legacy.kind, legacy.number,
                parent.kind, parent.number, project.kind, project.number,
            );
            let effective = $module::read_effective(
                present, modern.kind, modern.number, legacy.kind, legacy.number,
                own.kind, own.number, summary.kind, summary.number,
            );
            println!("{}:{:016x} {}:{:016x} {}:{:016x}",
                u8::from(global.present), global.value.to_bits(),
                u8::from(inherited.present), inherited.value.to_bits(),
                u8::from(effective.present), effective.value.to_bits(),
            );
        }
    };
}

lane!(hand, hand_call);
#[cfg(port_lane)]
lane!(port, port_call);

fn main() {
    let call = match std::env::args().nth(1).as_deref() {
        Some("hand") => hand_call,
        #[cfg(port_lane)]
        Some("port") => port_call,
        _ => panic!("expected a compiled lane"),
    };
    for line in io::stdin().lock().lines() {
        call(read_input(&line.unwrap()));
    }
}
