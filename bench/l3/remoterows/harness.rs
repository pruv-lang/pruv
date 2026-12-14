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

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str {
        self.0.next().expect("fixture field")
    }
    fn num(&mut self) -> i64 {
        self.token().parse().unwrap()
    }
    fn bit(&mut self) -> bool {
        self.num() != 0
    }
    fn text(&mut self) -> String {
        unhex(self.token())
    }
    fn opt(&mut self) -> Option<String> {
        let t = self.token();
        (t != "-").then(|| unhex(t))
    }
    fn int(&mut self) -> Option<i64> {
        let t = self.token();
        (t != "-").then(|| t.parse().unwrap())
    }
    fn flag(&mut self) -> Option<bool> {
        self.int().map(|v| v != 0)
    }
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| f(self)).collect()
    }
    fn deps(&mut self) -> Deps {
        Deps {
            sessions: self.list(|t| Session {
                id: t.text(),
                pinned: t.flag(),
                updated_at: t.text(),
                temporary: t.bit(),
                hidden: t.bit(),
                project_path: t.text(),
                title: t.text(),
                preview: t.text(),
                comments: t.num(),
                open_comments: t.num(),
                foreign: t.bit(),
                draft: Draft {
                    text: t.text(),
                    revision: t.num(),
                    temporary: t.flag(),
                },
            }),
            schedules: self.list(|t| Schedule {
                id: t.text(),
                name: t.text(),
                local: t.bit(),
                script: t.bit(),
                done: t.bit(),
                no_chat: t.bit(),
                same: t.opt(),
                last: t.opt(),
                runs: t.list(Self::text),
                next_at: t.opt(),
                paused: t.bit(),
            }),
            folders: self.list(|t| SessionFolder {
                id: t.text(),
                name: t.text(),
                path: t.opt(),
                auto: t.flag(),
                created_at: t.text(),
                order: t.int(),
            }),
            projects: self.list(|t| Project {
                id: t.text(),
                name: t.text(),
                path: t.text(),
                has_folders: t.bit(),
                folders: t.list(Self::text),
                default_folder_id: t.opt(),
                created_at: t.text(),
                group_id: t.opt(),
                role_policy: t.opt(),
                policy_state: t.opt(),
                policy_revision: t.opt(),
                auto_compact: t.int(),
            }),
            tags: self.list(|t| Tag {
                id: t.text(),
                color: t.text(),
                name: t.opt(),
            }),
            workspace: self.opt(),
            project_paths: self.list(Self::text),
            statuses: self.list(|t| Status {
                path: t.text(),
                missing: t.flag(),
                branch: t.opt(),
                commit: t.opt(),
                worktree: t.flag(),
            }),
            visible_state: self.text(),
            hidden_state: self.text(),
        }
    }
}

fn list<T>(xs: &[T], f: impl Fn(&T) -> String) -> String {
    format!("[{}]", xs.iter().map(f).collect::<Vec<_>>().join(","))
}
fn strings(xs: &[String]) -> String {
    list(xs, |s| quoted(s))
}
fn object(fields: &[(&str, Option<String>)]) -> String {
    let parts = fields
        .iter()
        .filter_map(|(k, v)| v.as_ref().map(|val| format!("{}:{}", quoted(k), val)))
        .collect::<Vec<_>>();
    format!("{{{}}}", parts.join(","))
}
fn str_opt(s: &Option<String>) -> Option<String> {
    s.as_deref().map(quoted)
}
fn q(s: &str) -> Option<String> {
    Some(quoted(s))
}
fn raw<T: ToString>(v: Option<T>) -> Option<String> {
    v.map(|s| s.to_string())
}
fn status(st: &Status) -> String {
    object(&[
        ("missing", raw(st.missing)),
        ("branch", str_opt(&st.branch)),
        ("commit", str_opt(&st.commit)),
        ("worktree", raw(st.worktree)),
    ])
}
fn mark(m: &Mark) -> String {
    object(&[
        ("id", q(&m.id)),
        ("name", q(&m.name)),
        ("kind", q(if m.same { "same" } else { "new" })),
        ("nextAt", str_opt(&m.next_at)),
        ("paused", raw(m.paused.then_some(true))),
    ])
}
fn show_row(r: &Row) -> String {
    object(&[
        ("id", q(&r.id)),
        ("title", q(&r.title)),
        ("preview", q(&r.preview)),
        ("comments", raw(Some(r.comments))),
        ("scheduleMarks", Some(list(&r.marks, mark))),
    ])
}
fn folder(f: &SessionFolder) -> String {
    object(&[
        ("id", q(&f.id)),
        ("name", q(&f.name)),
        ("createdAt", q(&f.created_at)),
        ("order", raw(f.order)),
        ("path", str_opt(&f.path)),
        ("auto", raw(f.auto)),
    ])
}
fn project(p: &Project) -> String {
    object(&[
        ("id", q(&p.id)),
        ("name", q(&p.name)),
        ("path", q(&p.path)),
        ("createdAt", q(&p.created_at)),
        (
            "folders",
            p.has_folders
                .then(|| list(&p.folders, |s| object(&[("path", q(s))]))),
        ),
        ("defaultFolderId", str_opt(&p.default_folder_id)),
        ("groupId", str_opt(&p.group_id)),
        ("rolePolicy", p.role_policy.clone()),
        ("rolePolicyState", str_opt(&p.policy_state)),
        ("rolePolicyRevision", str_opt(&p.policy_revision)),
        ("autoCompactTokens", raw(p.auto_compact)),
    ])
}
fn tag(t: &Tag) -> String {
    object(&[
        ("id", q(&t.id)),
        ("color", q(&t.color)),
        ("name", str_opt(&t.name)),
    ])
}
fn draft(d: &Draft) -> String {
    object(&[
        ("text", q(&d.text)),
        ("revision", raw(Some(d.revision))),
        ("temporary", raw(d.temporary)),
    ])
}
fn envelope(result: String, paths: &[String]) -> String {
    object(&[("result", Some(result)), ("paths", Some(strings(paths)))])
}
fn rows(r: Rows) -> String {
    let result = if let Some(e) = r.error {
        object(&[("code", q(&e.code)), ("text", q(&e.text))])
    } else {
        object(&[
            ("rows", Some(list(&r.rows, show_row))),
            ("missing", Some(strings(&r.missing))),
            ("folders", r.all.then(|| list(&r.folders, folder))),
            ("projects", r.all.then(|| list(&r.projects, project))),
            ("tags", r.all.then(|| list(&r.tags, tag))),
            (
                "folderStatus",
                r.all.then(|| {
                    object(
                        &r.statuses
                            .iter()
                            .map(|s| (s.path.as_str(), Some(status(s))))
                            .collect::<Vec<_>>(),
                    )
                }),
            ),
        ])
    };
    envelope(result, &r.paths)
}
fn open(r: Open) -> String {
    envelope(
        object(&[
            ("state", q(&r.state)),
            (
                "row",
                Some(r.row.as_ref().map(show_row).unwrap_or("null".into())),
            ),
            (
                "draft",
                Some(r.draft.as_ref().map(draft).unwrap_or("null".into())),
            ),
            ("folderStatus", r.status.as_ref().map(status)),
        ]),
        &r.paths,
    )
}
fn judge<T>(smoke: bool, call: impl Fn() -> T, show: impl Fn(T) -> String) {
    if smoke {
        for _ in 0..50 {
            black_box(call());
        }
        let start = Instant::now();
        for _ in 0..500 {
            black_box(call());
        }
        println!("{}", start.elapsed().as_nanos());
    } else {
        println!("{}", show(call()))
    }
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut t = Tokens(line.split_whitespace());
        let kind = t.num();
        if kind == 3 {
            let arg = Id { text: t.opt() };
            let is_temporary = t.bit();
            let d = t.deps();
            judge(
                smoke,
                || read_remote_open(black_box(&arg), is_temporary, black_box(&d)),
                open,
            );
        } else {
            let input = match kind {
                0 => Input::Undefined,
                1 => Input::Null,
                2 => Input::Array,
                4 => Input::Other,
                _ => unreachable!(),
            };
            let ids = t.list(|t| Id { text: t.opt() });
            let d = t.deps();
            judge(
                smoke,
                || read_remote_rows(input, black_box(&ids), black_box(&d)),
                rows,
            );
        }
        assert!(t.0.next().is_none());
    }
}
