#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled { Completed, Failed }

pub fn settled_state(status: &str) -> Option<Settled> {
    match status {
        "completed" => Some(Settled::Completed),
        "failed" => Some(Settled::Failed),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct Previous {
    pub terminal: bool,
}

pub fn should_emit(current: Option<Settled>, before: Option<Previous>) -> Option<Settled> {
    let before = before?;
    if before.terminal { None } else { current }
}

#[derive(Clone, Copy)]
pub struct Row<'a, T> {
    pub id: &'a str,
    pub text: &'a str,
    pub print: &'a str,
    pub value: T,
}

pub fn plan_rows<'a, T>(rows: Option<&'a [Row<'a, T>]>) -> &'a [Row<'a, T>] {
    rows.unwrap_or_default()
}

#[derive(Default)]
pub struct Texts<'a> {
    pub description: Option<&'a str>,
    pub task: Option<&'a str>,
    pub result: Option<&'a str>,
    pub partial: Option<&'a str>,
    pub error: Option<&'a str>,
    pub turn: Option<&'a str>,
    pub at: Option<&'a str>,
}

#[derive(Debug)]
pub struct Info<'a> {
    pub session: &'a str,
    pub id: &'a str,
    pub state: Settled,
    pub title: Option<&'a str>,
    pub excerpt: &'a str,
    pub turn: Option<&'a str>,
    pub at: Option<&'a str>,
}

pub fn nonempty(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

pub fn prefix_len(text: &str, cap: usize, first_line: bool) -> usize {
    let mut units = 0;
    for (index, byte) in text.bytes().enumerate() {
        if (128..192).contains(&byte) {
            continue;
        }
        let width = if byte >= 240 { 2 } else { 1 };
        if width > cap - units || (first_line && byte == b'\n') {
            return index;
        }
        units += width;
    }
    text.len()
}

pub fn settled_info<'a>(session: &'a str, id: &'a str, status: &str, text: &Texts<'a>) -> Option<Info<'a>> {
    let state = settled_state(status)?;
    let title = nonempty(text.description).or(nonempty(text.task))
        .and_then(|s| nonempty(Some(&s[..prefix_len(s, 200, true)])));
    let excerpt = nonempty(text.result).or(nonempty(text.partial)).or(nonempty(text.error)).unwrap_or("");
    Some(Info {
        session, id, state, title, excerpt: &excerpt[..prefix_len(excerpt, 2000, false)],
        turn: nonempty(text.turn), at: nonempty(text.at),
    })
}

pub struct Stored<'a> {
    pub session: &'a str,
    pub id: &'a str,
    pub head_exists: bool,
}

pub struct Keep<'a> {
    pub session: &'a str,
    pub ids: &'a [&'a str],
}

pub fn prune_plan(stored: &[Stored<'_>], keep: &[Keep<'_>]) -> Vec<usize> {
    prune_with(stored, keep, |group, id, head| if group { !id } else { !head })
}

pub fn prune_with(stored: &[Stored<'_>], keep: &[Keep<'_>], drop: impl Fn(bool, bool, bool) -> bool) -> Vec<usize> {
    stored.iter().enumerate().filter_map(|(index, row)| {
        let (group, id) = match keep.binary_search_by_key(&row.session, |group| group.session) {
            Ok(group) => (true, keep[group].ids.binary_search(&row.id).is_ok()),
            Err(_) => (false, false),
        };
        drop(group, id, row.head_exists).then_some(index)
    }).collect()
}

// The host owns the JSON input. Leaves contain its opaque scalar values.
#[derive(Clone, Debug)]
pub enum Value<'a> {
    Scalar(&'a str),
    List(Vec<Value<'a>>),
    Record(Vec<(&'a str, Value<'a>)>),
}
use Value::{List, Record};

pub fn plain_record(value: Option<&Value<'_>>) -> bool {
    matches!(value, Some(Record(_)))
}

#[derive(Clone, Copy)]
pub enum Fields { Root, Prior, Apply, Write, Attempt, Operation, File }

impl Fields {
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Self::Root => &["id", "origin", "mode", "status", "engine", "model", "speed", "account", "createdAt", "completedAt", "interruption", "usage", "costUsd"],
            Self::Prior => &["engine", "account", "usage", "costUsd"],
            Self::Apply => &["attempt", "state", "detail"],
            Self::Write => &["attemptsRequested", "outcome"],
            Self::Attempt => &["id", "index", "status", "engine", "speed", "account", "defaultAccount", "workerStarted", "usage", "costUsd", "engineModels"],
            Self::Operation => &["id", "kind", "stage", "attemptId", "startedAt", "completedAt", "error"],
            Self::File => &["result"],
        }
    }
}

type RecordFields<'a> = Vec<(&'a str, Value<'a>)>;

fn field<'a, 'b>(value: &'b Value<'a>, name: &str) -> Option<&'b Value<'a>> {
    let Record(fields) = value else { return None };
    fields.iter().find(|(key, _)| *key == name).map(|(_, value)| value)
}

fn pick<'a>(value: &Value<'a>, fields: Fields, keep: &impl Fn(Fields, &str) -> bool) -> Option<RecordFields<'a>> {
    let Record(entries) = value else { return None };
    Some(entries.iter().filter(|(key, _)| keep(fields, key)).cloned().collect())
}

fn pick_list<'a>(value: Option<&Value<'a>>, each: impl FnMut(&Value<'a>) -> Option<RecordFields<'a>>) -> Option<Value<'a>> {
    let Some(List(items)) = value else { return None };
    Some(List(items.iter().filter_map(each).map(Record).collect()))
}

fn add_prior<'a>(output: &mut RecordFields<'a>, input: &Value<'a>, keep: &impl Fn(Fields, &str) -> bool) {
    if let Some(prior) = pick_list(field(input, "priorUsage"), |item| pick(item, Fields::Prior, keep)) {
        output.push(("priorUsage", prior));
    }
}

pub fn removed_record<'a>(item: &Value<'a>) -> Option<Value<'a>> {
    removed_with(item, &|fields, key| fields.names().contains(&key))
}

pub fn removed_with<'a>(item: &Value<'a>, keep: &impl Fn(Fields, &str) -> bool) -> Option<Value<'a>> {
    let pick = |value: &Value<'a>, fields| pick(value, fields, keep);
    let add_prior = |output: &mut RecordFields<'a>, input: &Value<'a>| add_prior(output, input, keep);
    let mut out = pick(item, Fields::Root)?;
    add_prior(&mut out, item);
    if let Some(apply) = field(item, "mainApply").and_then(|value| pick(value, Fields::Apply)) {
        out.push(("mainApply", Record(apply)));
    }
    if let Some(source) = field(item, "write") {
        if let Some(mut write) = pick(source, Fields::Write) {
            let attempts = pick_list(field(source, "attempts"), |value| {
                let mut attempt = pick(value, Fields::Attempt)?;
                add_prior(&mut attempt, value);
                if let Some(List(files)) = field(value, "files") {
                    attempt.push(("files", List(files.iter().map(|_| Record(Vec::new())).collect())));
                }
                Some(attempt)
            }).unwrap_or_else(|| List(Vec::new()));
            write.push(("attempts", attempts));
            if let Some(List(ops)) = field(source, "ops") {
                if let Some(op) = ops.last() {
                    if let Some(mut last) = pick(op, Fields::Operation) {
                        let files = pick_list(field(op, "files"), |value| pick(value, Fields::File))
                            .unwrap_or_else(|| List(Vec::new()));
                        last.push(("files", files));
                        write.push(("ops", List(vec![Record(last)])));
                    }
                }
            }
            out.push(("write", Record(write)));
        }
    }
    Some(Record(out))
}
