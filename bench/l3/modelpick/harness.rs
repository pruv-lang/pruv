#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Text {
    fn bytes(&self) -> &[u8];
}
impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}
@OUTIMPL@

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn text(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn optional(word: &str) -> Option<String> {
    match word {
        "_" | "!" => None,
        _ => Some(text(word)),
    }
}

fn texts(word: &str) -> Vec<String> {
    match word {
        "." | "_" => Vec::new(),
        _ => word.split(',').map(text).collect(),
    }
}

#[derive(Clone)]
struct Model {
    id: String,
    label: String,
    label_key: Option<String>,
    note: Option<String>,
    note_key: Option<String>,
    effort: String,
}

impl Model {
    fn fixture(id: &str, index: usize) -> Self {
        Self {
            id: id.into(), label: format!("label{index}"), label_key: Some("label.key".into()),
            note: Some(format!("note{index}")), note_key: Some("note.key".into()),
            effort: format!("effort{index}"),
        }
    }

    fn stored(&self, current: &str) -> Self {
        let mut row = self.clone();
        row.id = current.into();
        row.label = current.into();
        row.label_key = None;
        row.note = None;
        row.note_key = None;
        row
    }

    fn encode(&self) -> String {
        [
            Some(self.id.as_str()), Some(self.label.as_str()), self.label_key.as_deref(),
            self.note.as_deref(), self.note_key.as_deref(), Some(self.effort.as_str()),
        ].map(|field| field.map_or_else(|| "_".into(), |s| hex(s.as_bytes()))).join(",")
    }
}

struct Session {
    temporary: bool,
    ids: Vec<String>,
}

fn requests<'a>(mut tokens: impl Iterator<Item = &'a str>,
    gate: impl Fn(bool, i64) -> i64,
    found: impl Fn(bool, bool, &str, bool, bool, &Vec<String>) -> bool,
) -> String {
    let mut next = || tokens.next().unwrap();
    let mut sessions = HashMap::new();
    for _ in 0..next().parse::<usize>().unwrap() {
        let key = text(next());
        let temporary = next() == "1";
        let mut ids = Vec::new();
        for _ in 0..next().parse::<usize>().unwrap() {
            ids.push(text(next()));
            ids.extend(texts(next()));
            ids.extend(texts(next()));
        }
        ids.extend(texts(next()));
        ids.extend(texts(next()));
        sessions.insert(key, Session { temporary, ids });
    }

    let count: i64 = next().parse().unwrap();
    if gate(count >= 0, count.max(0)) != 0 {
        return format!("error|{}|{}", hex("잘못된 요청이야.".as_bytes()),
            hex(b"wireRequests.comments.badRequest"));
    }

    let empty = Vec::new();
    let mut output = Vec::new();
    for _ in 0..count {
        let (session_id, request_id) = match next() {
            "N" | "P" => (None, None),
            "O" => (optional(next()), optional(next())),
            tag => panic!("unknown item {tag}"),
        };
        let session = session_id.as_ref().and_then(|key| sessions.get(key));
        let id = request_id.as_deref().unwrap_or("");
        if found(session_id.is_some(), request_id.is_some(), id, session.is_some(),
            session.is_some_and(|s| s.temporary), session.map_or(&empty, |s| &s.ids))
        {
            output.push(hex(id.as_bytes()));
        }
    }
    format!("ok|{}", output.join(","))
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut tokens = $line.split_whitespace();
        match tokens.next().unwrap() {
            "T" => format!("{},{}", hex(Text::bytes(&$lane::fallback_from())),
                hex(Text::bytes(&$lane::fallback_to()))),
            "R" => $lane::request_id_ok(&text(tokens.next().unwrap())).to_string(),
            "M" => {
                let ids = texts(tokens.next().unwrap());
                let id = text(tokens.next().unwrap());
                let current = optional(tokens.next().unwrap());
                let current_id = current.as_deref().unwrap_or("");
                let listed = $lane::listed_index(&ids, &id);
                let source = $lane::stored_row_index(&ids, current.is_some(), current_id);
                let mut models: Vec<_> = ids.iter().enumerate()
                    .map(|(index, id)| Model::fixture(id, index)).collect();
                if source >= 0 {
                    models.push(models[source as usize].stored(current_id));
                }
                let mut output = format!("{listed}|{source}");
                for row in models {
                    output.push('|');
                    output.push_str(&row.encode());
                }
                output
            }
            "F" => requests(tokens, $lane::items_gate, |s, r, id, has, temporary, ids| {
                $lane::item_found(s, r, id, has, temporary, ids)
            }),
            tag => panic!("unknown case {tag}"),
        }
    }};
}

const HIT: &str = "abcdef12-1234-1234-1234-123456789abc";
const MISS: &str = "abcdef12-1234-1234-1234-123456789abd";

fn measure(output: &mut [i64], call: impl Fn(usize) -> i64) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for (i, result) in output.iter_mut().enumerate() {
        *result = black_box(call(i));
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

fn perf(name: &str, rounds: usize, calls: usize, hand: impl Fn(usize) -> i64,
        pruv: impl Fn(usize) -> i64) {
    let mut results = [vec![0; calls], vec![0; calls]];
    let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for round in 0..rounds {
        for lane in [round % 2, 1 - round % 2] {
            let sample = if lane == 0 {
                measure(&mut results[lane], &hand)
            } else {
                measure(&mut results[lane], &pruv)
            };
            samples[lane].push(sample);
        }
        assert_eq!(results[0], results[1], "{name} value mismatch in round {round}");
    }
    for (lane, samples) in ["hand", "pruv"].into_iter().zip(samples.iter_mut()) {
        samples.sort_unstable();
        let ns = samples[rounds / 2].0;
        let min_allocs = samples.iter().map(|sample| sample.1).min().unwrap();
        let max_allocs = samples.iter().map(|sample| sample.1).max().unwrap();
        println!("{name} {lane} {ns} {min_allocs} {max_allocs}");
    }
}

fn run_perf(cell: &str, rounds: usize) {
    if cell == "M" {
        let mut models: Vec<_> = (0..19).map(|i| format!("model{i}")).collect();
        models.push("sonnet".into());
        let queries = ["model0", "model18", "absent", "claude-sonnet-5-5"];
        perf("listed", rounds, 1_000_000,
            |i| hand::listed_index(black_box(&models), black_box(queries[i % queries.len()])),
            |i| sol::listed_index(black_box(&models), black_box(queries[i % queries.len()])));
        let queries = [HIT, "ABCDEF12-1234-1234-1234-123456789ABC", "short",
            "abcdef12-1234-1234-1234-123456789abz"];
        perf("reqid", rounds, 1_000_000,
            |i| hand::request_id_ok(black_box(queries[i % queries.len()])) as i64,
            |i| sol::request_id_ok(black_box(queries[i % queries.len()])) as i64);
    } else {
        assert_eq!(cell, "L");
        let mut ids: Vec<_> = (0..9_999).map(|i| format!("{i:08x}-0000-0000-0000-000000000000")).collect();
        ids.push(HIT.into());
        let queries = [HIT, MISS];
        perf("found", rounds, 1_000,
            |i| hand::item_found(true, true, black_box(queries[i % 2]), true, false, black_box(&ids)) as i64,
            |i| sol::item_found(true, true, black_box(queries[i % 2]), true, false, black_box(&ids)) as i64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => run_perf(&args[3], args[2].parse().unwrap()),
        mode => panic!("unknown mode {mode}"),
    }
}
