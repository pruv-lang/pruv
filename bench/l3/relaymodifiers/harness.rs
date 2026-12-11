#[path = "hand/relaymodifiers.rs"]
#[cfg_attr(pruv, allow(dead_code))]
mod hand;

#[cfg(pruv)]
#[allow(dead_code, non_camel_case_types, non_snake_case)]
mod solution;

use std::io::{self, BufRead, Write};

#[cfg(not(pruv))]
fn hand_names(event: [bool; 6]) -> Vec<&'static str> {
    use hand::Modifier::{Alt, Control, Meta, Shift};
    let [shift, ctrl, alt, meta, local_mac, host_mac] = event;
    hand::modifiers_of(shift, ctrl, alt, meta, local_mac, host_mac)
        .iter()
        .map(|modifier| match modifier {
            Shift => "shift",
            Control => "control",
            Alt => "alt",
            Meta => "meta",
        })
        .collect()
}

#[cfg(pruv)]
fn solution_names(event: [bool; 6]) -> Vec<&'static str> {
    use solution::Modifier::{Alt, Control, Meta, Shift};
    let [shift, ctrl, alt, meta, local_mac, host_mac] = event;
    solution::modifiers_of(shift, ctrl, alt, meta, local_mac, host_mac)
        .as_slice()
        .iter()
        .map(|modifier| match modifier {
            Shift => "shift",
            Control => "control",
            Alt => "alt",
            Meta => "meta",
        })
        .collect()
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("layout") => {
            println!(
                "{} {}",
                std::mem::size_of::<hand::Modifier>(),
                std::mem::align_of::<hand::Modifier>()
            );
            #[cfg(pruv)]
            println!(
                "{} {}",
                std::mem::size_of::<solution::Modifier>(),
                std::mem::align_of::<solution::Modifier>()
            );
            return Ok(());
        }
        #[cfg(pruv)]
        Some("pruv") => {}
        #[cfg(not(pruv))]
        Some("hand") => {}
        _ => panic!("expected hand, pruv, or layout"),
    }
    let input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in input.lines() {
        let line = line?;
        let flags: [u8; 6] = line.as_bytes().try_into().expect("six event flags");
        let event = flags.map(|flag| match flag {
            b'0' => false,
            b'1' => true,
            _ => panic!("event flag must be 0 or 1"),
        });
        #[cfg(pruv)]
        let names = solution_names(event);
        #[cfg(not(pruv))]
        let names = hand_names(event);
        writeln!(output, "{}", names.join(","))?;
    }
    output.flush()
}
