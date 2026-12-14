// Test-only transport for raw command fixture fields and emitted event snapshots.
#[path = "commands.rs"]
mod hand;
#[path = "work/commands.rs"]
mod sol;
use std::fmt::Write;
use std::io::BufRead;
struct Input<'a>(std::str::Split<'a, char>);
impl<'a> Input<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        match self.token() {
            "-" => None,
            n => Some(n.parse().ok().unwrap()),
        }
    }
    fn opt(&mut self) -> Option<String> {
        let hex = self.token();
        if hex == "-" {
            return None;
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        Some(String::from_utf8(bytes).unwrap())
    }
    fn string(&mut self) -> String {
        self.opt().unwrap()
    }
}
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 32 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
mod generated {
    pub use super::sol::{
        commands, pruv_m_t_2_4_root_11_CommandPart as CommandPart,
        pruv_m_t_2_4_root_13_ActivityState as ActivityState,
        pruv_m_t_2_4_root_13_CommandAction as CommandAction,
        pruv_m_t_2_4_root_8_PartKind as PartKind, Event, Method, Row,
    };
}

macro_rules! runner {
    ($name:ident, $implementation:ident) => {
        mod $name {
            use super::$implementation::*;
            use super::{quote, Input, Write};
            pub fn decode(line: &str) -> Vec<Event> {
                let mut r = Input(line.split('\t'));
                let mut events = Vec::new();
                for _ in 0..r.number::<usize>().unwrap() {
                    let method = match r.token() {
                        "item/started" => Method::Start,
                        "item/completed" => Method::Complete,
                        "commandOutput" => Method::Output,
                        "tick" => Method::Tick,
                        "close" => Method::Close,
                        _ => panic!("bad event"),
                    };
                    let now = r.number().unwrap();
                    let id = r.string();
                    let command = r.string();
                    let status = r.string();
                    let aggregate = r.opt();
                    let delta = r.string();
                    let started = r.number();
                    let completed = r.number();
                    let duration = r.number();
                    let exit = r.number();
                    let mut parts = Vec::new();
                    for _ in 0..r.number::<usize>().unwrap() {
                        let tag = r.opt();
                        let kind = match tag.as_deref() {
                            Some("read") => PartKind::Read,
                            Some("listFiles") => PartKind::ListFiles,
                            Some("search") => PartKind::Search,
                            Some(_) => PartKind::Other,
                            None => PartKind::Absent,
                        };
                        parts.push(CommandPart {
                            kind,
                            other: tag.unwrap_or_default(),
                            command: r.opt(),
                            path: r.opt(),
                        });
                    }
                    events.push(Event {
                        method,
                        now,
                        id,
                        command,
                        status,
                        aggregate,
                        delta,
                        started,
                        completed,
                        duration,
                        exit,
                        parts,
                    });
                }
                assert!(r.0.next().is_none());
                events
            }
            pub fn measure(events: &Vec<Event>) {
                std::hint::black_box(commands(events, &Vec::new()));
            }
            pub fn run(line: &str) -> String {
                let rows = commands(&decode(line), &Vec::new());
                let mut out = String::from("[");
                for (i, a) in rows.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if a.dropped {
                        out.push_str(r#"{"kind":"activity-dropped"}"#);
                        continue;
                    }
                    let status = match a.status.unwrap() {
                        ActivityState::Running => "running",
                        ActivityState::Completed => "completed",
                        ActivityState::Failed => "failed",
                        ActivityState::Declined => "declined",
                        _ => unreachable!(),
                    };
                    out.push_str(r#"{"kind":"activity","activity":{"kind":"command""#);
                    write!(
                        out,
                        r#","id":{},"startedAt":{},"status":"{}","title":{},"titleCut":{}"#,
                        quote(&a.id),
                        a.started,
                        status,
                        quote(&a.title),
                        a.title_cut
                    )
                    .unwrap();
                    if let Some(n) = a.completed {
                        write!(out, r#","completedAt":{}"#, n).unwrap();
                    }
                    if let Some(n) = a.duration {
                        write!(out, r#","durationMs":{}"#, n).unwrap();
                    }
                    if let Some(n) = a.exit {
                        write!(out, r#","exitCode":{}"#, n).unwrap();
                    }
                    if let Some(action) = a.action {
                        let tag = match action {
                            CommandAction::Read => "read",
                            CommandAction::Search => "search",
                            CommandAction::List => "list",
                        };
                        write!(out, r#","action":"{}""#, tag).unwrap();
                    }
                    if !a.paths.is_empty() {
                        let paths: Vec<_> = a.paths.iter().map(|v| quote(v)).collect();
                        write!(out, r#","readPaths":[{}]"#, paths.join(",")).unwrap();
                    }
                    if a.search_exempt {
                        out.push_str(r#","searchExempt":true"#);
                    }
                    if let Some(name) = &a.delegation {
                        write!(out, r#","shellDelegation":{}"#, quote(name)).unwrap();
                    }
                    if !a.detail.is_empty() {
                        write!(out, r#","detail":{}"#, quote(&a.detail)).unwrap();
                    }
                    if a.truncated {
                        out.push_str(r#","truncated":true"#);
                    }
                    out.push_str("}}");
                }
                out.push(']');
                out
            }
        }
    };
}
runner!(reference, hand);
runner!(compiled, generated);
include!("timing.rs");
