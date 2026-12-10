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
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(size: u64) {
    PEAK.fetch_max(LIVE.fetch_add(size, Ordering::Relaxed) + size, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grow(layout.size() as u64);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grow(size as u64);
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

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
    gate: impl Fn(bool, usize) -> bool,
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
    if gate(count >= 0, count.max(0) as usize) {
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

macro_rules! engine {
    ($lane:ident, $word:expr) => {
        match $word {
            "codex" => $lane::Engine::Codex,
            "claude" => $lane::Engine::Claude,
            "grok" => $lane::Engine::Grok,
            "agy" => $lane::Engine::Agy,
            "opencode" => $lane::Engine::Opencode,
            "kiro" => $lane::Engine::Kiro,
            "qwen" => $lane::Engine::Qwen,
            "gemini" => $lane::Engine::Gemini,
            "copilot" => $lane::Engine::Copilot,
            "cursor" => $lane::Engine::Cursor,
            other => panic!("unknown engine {other}"),
        }
    };
}

// The judge prints `indexOf`, so a missing row is -1 on the wire only.
fn position(found: Option<usize>) -> i64 {
    found.map_or(-1, |i| i as i64)
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut tokens = $line.split_whitespace();
        match tokens.next().unwrap() {
            "R" => $lane::request_id_ok(&text(tokens.next().unwrap())).to_string(),
            "M" => {
                let ids = texts(tokens.next().unwrap());
                let id = text(tokens.next().unwrap());
                let current = optional(tokens.next().unwrap());
                let engine = engine!($lane, tokens.next().unwrap());
                let listed = position($lane::listed_model(&ids, &id));
                let by_engine = position($lane::engine_listed_model(engine, &ids, &id));
                let source = $lane::with_stored(&ids, &current);
                let mut models: Vec<_> = ids.iter().enumerate()
                    .map(|(index, id)| Model::fixture(id, index)).collect();
                if let Some(from) = source {
                    models.push(models[from].stored(current.as_deref().unwrap()));
                }
                let mut output = format!("{listed}|{by_engine}|{}", position(source));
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

fn measure(output: &mut [i64], call: impl Fn(usize) -> i64) -> (u128, u64, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let start = Instant::now();
    for (i, result) in output.iter_mut().enumerate() {
        *result = black_box(call(i));
    }
    let ns = start.elapsed().as_nanos();
    (ns, ALLOCS.load(Ordering::Relaxed) - before, PEAK.load(Ordering::Relaxed) - live)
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
        let peak = samples.iter().map(|sample| sample.2).max().unwrap();
        println!("{name} {lane} {ns} {min_allocs} {max_allocs} {peak}");
    }
}

fn run_perf(cell: &str, rounds: usize) {
    if cell == "M" {
        let mut models: Vec<_> = (0..19).map(|i| format!("model{i}")).collect();
        models.push("sonnet".into());
        let queries = ["model0", "model18", "absent", "claude-sonnet-5-5"];
        perf("listed", rounds, 1_000_000,
            |i| position(hand::listed_model(black_box(&models), black_box(queries[i % queries.len()]))),
            |i| position(sol::listed_model(black_box(&models), black_box(queries[i % queries.len()]))));
        let mut aliases = models.clone();
        aliases.push("opus".into());
        let queries = ["model18", "opus[1m]", "claude-opus-5-5[1M]", "absent[1m]"];
        perf("engine_listed", rounds, 1_000_000,
            |i| position(hand::engine_listed_model(black_box(hand::Engine::Claude), black_box(&aliases),
                black_box(queries[i % queries.len()]))),
            |i| position(sol::engine_listed_model(black_box(sol::Engine::Claude), black_box(&aliases),
                black_box(queries[i % queries.len()]))));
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
