use std::io::{self, BufRead, Write};

#[cfg(not(pruv))]
#[path = "@HAND@"]
mod hand;
#[cfg(not(pruv))]
use hand::{Browser, Step};

#[cfg(pruv)]
#[path = "@SOL@"]
mod solution;
#[cfg(pruv)]
use solution::Step;

#[cfg(pruv)]
struct Browser {
    steps: Option<Vec<Step>>,
}

fn unhex(field: &str) -> Option<String> {
    if field == "-" {
        return None;
    }
    assert_eq!(field.len() % 2, 0);
    let bytes = (0..field.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&field[offset..offset + 2], 16).unwrap())
        .collect();
    Some(String::from_utf8(bytes).unwrap())
}

fn decode(input: &str) -> Option<Browser> {
    match input {
        "!" => None,
        "?" => Some(Browser { steps: None }),
        "" => Some(Browser { steps: Some(Vec::new()) }),
        _ => {
            let steps = input.split(';').map(|row| {
                let mut fields = row.split(',');
                let tab_id = unhex(fields.next().unwrap());
                let url = unhex(fields.next().unwrap());
                let human = match fields.next() {
                    Some("0") => false,
                    Some("1") => true,
                    _ => panic!("invalid step operation flag"),
                };
                assert!(fields.next().is_none());
                Step { tab_id, url, human }
            }).collect();
            Some(Browser { steps: Some(steps) })
        }
    }
}

#[cfg(not(pruv))]
fn write_hex(out: &mut impl Write, text: &str) -> io::Result<()> {
    for byte in text.bytes() {
        write!(out, "{byte:02x}")?;
    }
    Ok(())
}

#[cfg(not(pruv))]
fn project(browser: Option<&Browser>, out: &mut impl Write) -> io::Result<()> {
    for (index, tab) in hand::used_tabs(browser).iter().enumerate() {
        if index != 0 {
            write!(out, ";")?;
        }
        write_hex(out, tab.tab_id)?;
        write!(out, ",")?;
        write_hex(out, tab.url)?;
    }
    writeln!(out)
}

#[cfg(pruv)]
fn project(browser: Option<&Browser>, out: &mut impl Write) -> io::Result<()> {
    let empty = Vec::new();
    let steps = browser.and_then(|browser| browser.steps.as_ref()).unwrap_or(&empty);
    writeln!(out, "{}", solution::distinct_tab_count(steps))
}

fn main() -> io::Result<()> {
    let input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in input.lines() {
        let browser = decode(&line?);
        project(browser.as_ref(), &mut output)?;
    }
    output.flush()
}
