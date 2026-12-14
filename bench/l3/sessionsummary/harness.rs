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
    fmt::Write,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};
struct Reader<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn n(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn b(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            _ => panic!(),
        }
    }
    fn opt(&mut self) -> Option<String> {
        let s = self.token();
        if s == "-" {
            return None;
        }
        let hex = s.strip_prefix('s').unwrap();
        Some(
            String::from_utf8(
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                    .collect(),
            )
            .unwrap(),
        )
    }
    fn s(&mut self) -> String {
        self.opt().unwrap()
    }
    fn i(&mut self) -> i64 {
        self.token().parse().unwrap()
    }
    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        match self.token() {
            "-" => None,
            v => Some(v.parse().ok().unwrap()),
        }
    }
    fn flag(&mut self) -> Option<bool> {
        match self.token() {
            "-" => None,
            "0" => Some(false),
            "1" => Some(true),
            _ => panic!(),
        }
    }
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.n()).map(|_| f(self)).collect()
    }
    fn entry(&mut self) -> Entry {
        Entry {
            session: Session {
                id: self.s(),
                title: self.s(),
                temporary: self.b(),
                settings_assistant: self.opt(),
                pinned: self.flag(),
                folder_id: self.opt(),
                project_id: self.opt(),
                tag_id: self.opt(),
                no_folder: self.b(),
                project_path: self.s(),
                engine: self.opt(),
                model: self.s(),
                created_at: self.s(),
                updated_at: self.s(),
                turns: self.list(|r| Turn {
                    status: r.opt(),
                    created_at: r.s(),
                    async_questions: r.list(Self::s),
                }),
                queue: self.list(|r| Queued { state: r.s() }),
                compactions: self.list(|r| Compaction {
                    status: r.s(),
                    kind: r.opt(),
                    created_at: r.s(),
                }),
                delegations: self.list(|r| Delegation {
                    status: r.s(),
                    mode: r.s(),
                    created_at: r.s(),
                }),
                chat_folder: self.b().then(|| Folder {
                    made: self.b(),
                    path: self.opt(),
                }),
                worktree_id: self.opt(),
                branch: self.opt(),
                parent_id: self.opt(),
                auto_compact_tokens: self.number(),
                sync: self.b().then(|| SyncData {
                    conflict_of: self.opt(),
                    conflict_title: self.opt(),
                }),
                scheduled: self.b().then(|| Schedule {
                    schedule_id: self.s(),
                    name: self.s(),
                }),
                approval_override: self.opt(),
                run_as: self.b().then(|| Person {
                    person_id: self.s(),
                    name: self.s(),
                }),
                imported_source: self.opt(),
                terminal: self.b().then(|| Terminal {
                    state: self.opt(),
                    started: self.flag(),
                    done_at: self.opt(),
                }),
            },
            attention: self.list(|r| Attention {
                kind: r.s(),
                at: r.s(),
                sync: r.opt(),
            }),
            parts: SummaryParts {
                comment_count: self.i(),
                sync_foreign: self.opt(),
                approval: self.s(),
                locked_reason: self.opt(),
                locked_i18n: self.opt(),
                ending: self.b(),
                source_root: self.opt(),
                parent_live: self.b(),
                running: self.b(),
                effective_auto_compact: match self.token() {
                    "null" => None,
                    n => Some(n.parse().unwrap()),
                },
            },
            can_delete: self.b(),
        }
    }
}

fn text(out: &mut String, v: &str) {
    out.push_str(" s");
    for b in v.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
}
fn opt(out: &mut String, v: &Option<String>) {
    if let Some(s) = v {
        text(out, s)
    } else {
        out.push_str(" -")
    }
}
fn flag_value(out: &mut String, v: Option<bool>) {
    out.push_str(match v {
        Some(true) => " 1",
        Some(false) => " 0",
        None => " -",
    });
}
fn num(out: &mut String, v: Option<impl std::fmt::Display>) {
    if let Some(n) = v {
        write!(out, " {n}").unwrap()
    } else {
        out.push_str(" -")
    }
}
fn marks(out: &mut String, m: &Marks) {
    flag_value(out, m.unread);
    if let Some(v) = &m.outcome {
        out.push_str(" 1");
        text(out, &v.at);
        flag_value(out, Some(v.answer_only));
    } else {
        out.push_str(" 0")
    }
    flag_value(out, m.asking);
}
fn row(out: &mut String, r: &Summary) {
    let a = &r.activity;
    text(out, &r.id);
    text(out, &r.title);
    for v in [r.temporary, r.settings_assistant, r.ending, Some(r.pinned)] {
        flag_value(out, v)
    }
    for v in [&r.folder_id, &r.project_id, &r.tag_id] {
        opt(out, v)
    }
    flag_value(out, r.no_folder);
    for v in [
        &r.project_path,
        &r.engine,
        &r.model,
        &r.created_at,
        &r.updated_at,
        &a.status,
        &r.approval,
    ] {
        text(out, v)
    }
    for v in [
        &r.locked_reason,
        &r.locked_i18n,
        &r.chat_folder_path,
        &r.worktree_id,
        &r.source_root,
    ] {
        opt(out, v)
    }
    marks(out, &r.marks);
    opt(out, &r.branch);
    opt(out, &r.parent_id);
    num(out, r.auto_compact_tokens);
    if r.effective_auto_compact_tokens.is_some() {
        num(out, r.effective_auto_compact_tokens)
    } else {
        out.push_str(" null")
    }
    flag_value(out, r.open_question);
    opt(out, &r.sync_foreign);
    flag_value(out, r.sync_conflict);
    opt(out, &r.conflict_title);
    if let Some(v) = &r.scheduled {
        out.push_str(" 1");
        text(out, &v.schedule_id);
        text(out, &v.name);
        flag_value(out, v.only_scheduled);
    } else {
        out.push_str(" 0")
    }
    opt(out, &r.approval_override);
    if let Some(v) = &r.run_as {
        out.push_str(" 1");
        text(out, &v.person_id);
        text(out, &v.name);
    } else {
        out.push_str(" 0")
    }
    num(out, r.comment_count);
    num(out, r.queued);
    num(out, r.held);
    flag_value(out, a.compacting);
    flag_value(out, a.summarizing);
    opt(out, &a.since);
    num(out, a.delegating);
    num(out, a.commands);
    flag_value(out, r.from_lair);
    if let Some(v) = &r.terminal {
        out.push_str(" 1");
        opt(out, &v.state);
        flag_value(out, v.started);
        opt(out, &v.done_at);
    } else {
        out.push_str(" 0")
    }
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    let mut samples = Vec::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut r = Reader(line.split_whitespace());
        let hide = r.b();
        let entries = r.list(Reader::entry);
        assert!(r.0.next().is_none());
        if smoke {
            samples.extend(entries);
            continue;
        }
        let rows = snapshot_rows(&entries, hide);
        let mut out = rows.len().to_string();
        for item in &rows {
            row(&mut out, item)
        }
        write!(&mut out, " {}", entries.len()).unwrap();
        for e in &entries {
            marks(&mut out, &attention_marks(e));
        }
        println!("{out}");
    }
    if smoke {
        let start = Instant::now();
        for i in 0..20000 {
            black_box(attention_marks(black_box(&samples[i % samples.len()])));
        }
        println!("{}", start.elapsed().as_nanos());
    }
}
