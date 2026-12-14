#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

struct Fields<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Fields<'a> {
    fn next(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn flag(&mut self) -> bool {
        match self.next() {
            "1" => true,
            "0" => false,
            _ => panic!("bad flag"),
        }
    }
    fn text(&mut self) -> String {
        unhex(self.next())
    }
    fn opt(&mut self) -> Option<String> {
        let t = self.next();
        (t != "-").then(|| unhex(t))
    }
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.next().parse::<usize>().unwrap())
            .map(|_| read(self))
            .collect()
    }
}

fn hex(v: Option<&str>) -> String {
    let Some(s) = v else { return "-".into() };
    let mut out = String::from("s");
    for b in s.as_bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut f = Fields(line.split_whitespace());
        let mode = match f.next() {
            "plan" => Mode::Plan,
            "research" => Mode::Research,
            "execute" => Mode::Execute,
            _ => unreachable!(),
        };
        let lang = match f.next() {
            "ko" => Language::Ko,
            "en" => Language::En,
            _ => unreachable!(),
        };
        let participant = f.flag();
        let session = Session {
            parent: f.opt(),
            settings_assistant: f.flag(),
            turns: f.list(|r| Prior {
                id: r.text(),
                plan: r.opt(),
            }),
        };
        let turn = Turn {
            id: f.text(),
            prompt: f.text(),
            plan_of: f.opt(),
            revise_of: f.opt(),
            no_parent_report: f.flag(),
            handoff: f.opt(),
            delivery: f.flag().then(|| Delivery { text: f.opt() }),
            relocated: f.flag().then(|| Relocation {
                old_path: f.text(),
                new_path: f.text(),
            }),
            answer: f.flag().then(|| Answer {
                name: f.text(),
                code: f.text(),
                changed_from: f.opt(),
            }),
            execution: f.flag().then(|| Execution {
                engine: f.text(),
                output_folder: f.opt(),
                folders: f.list(|r| r.text()),
            }),
        };
        let tools = f.list(|r| AppTool { name: r.text() });
        let attachments = f.list(|r| Attachment { id: r.text() });
        let deps = Deps {
            chat: f.opt(),
            source: f.opt(),
            memory: f.opt(),
            catalog: f.opt(),
            stop: f.opt(),
            rules: f.opt(),
            child_actions: f.flag(),
            stop_actions: f.flag(),
            restart_long: f.flag(),
            pick_memory: f.flag(),
            pick_rules: f.flag(),
            pick_output: f.flag(),
        };
        assert!(f.0.next().is_none());
        let run = || {
            engine_request_text(
                black_box(&session),
                black_box(&turn),
                mode,
                lang,
                participant,
                black_box(&tools),
                black_box(&attachments),
                black_box(&deps),
            )
        };
        let result = run();
        if smoke {
            drop(result);
            let start = Instant::now();
            for _ in 0..10000 {
                drop(black_box(run()));
            }
            println!("{}", start.elapsed().as_nanos());
        } else {
            println!(
                "{}",
                [
                    Some(branch_extra_head(lang)),
                    result.mode_note.as_deref(),
                    result.approved_plan.as_deref(),
                    Some(result.prompt.as_str()),
                    result.context.as_deref(),
                    result.app_tools_context.as_deref()
                ]
                .map(hex)
                .join(" ")
            );
        }
    }
}
