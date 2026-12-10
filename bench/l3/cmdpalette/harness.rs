// Test harness for Lair dc75b4738 palette decisions: packets in, hand and Pruv answers (or timing) out.
#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[allow(unused_parens)]
#[path = "@SOL@"] mod sol;

mod rust_storage {
    pub fn text(value: String) -> String { value }
    pub fn vector<T>(values: Vec<T>) -> Vec<T> { values }
    pub fn score(value: Option<i64>) -> Option<i64> { value }
}

mod hand_lane {
    pub use super::{hand::*, rust_storage::*};
    pub use super::rust_storage::vector as back_flags;
    pub fn sessions(rows: &[Sess], current: &Option<String>) -> Vec<String> {
        session_picks(rows, current.as_deref())
    }
    pub fn select(back: &[bool], query: bool, state: &PState) -> Sel {
        first_select(back, query, *state)
    }
    pub fn key(active: Option<usize>, length: usize, down: bool) -> Sel {
        key_move(active, length, down)
    }
}

mod pruv_lane {
    pub use super::{rust_storage::*, sol::*};
    pub fn sessions(rows: &Vec<Sess>, current: &Option<String>) -> Vec<String> {
        session_picks(rows, current)
    }
    pub use super::rust_storage::vector as back_flags;
    type BackFlags = Vec<bool>;
    pub fn select(back: &BackFlags, query: bool, state: &PState) -> Sel {
        first_select(back, query, *state)
    }
    pub fn key(active: Option<usize>, length: usize, down: bool) -> Sel {
        key_move(active, length, down)
    }
}

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grew(size: usize) {
    let live = LIVE.fetch_add(size as u64, Relaxed) + size as u64;
    PEAK.fetch_max(live, Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grew(layout.size());
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grew(layout.size());
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        grew(size);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Packet<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Packet<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn number<T: std::str::FromStr>(&mut self) -> T { self.word().parse().ok().unwrap() }
    fn bit(&mut self) -> bool { self.word() == "1" }
    fn optional<T>(&mut self, parse: impl FnOnce(&str) -> T) -> Option<T> {
        let word = self.word();
        (word != "-").then(|| parse(word))
    }
    fn score(&mut self) -> Option<i64> { self.optional(|s| s.parse().unwrap()) }
    fn text(&mut self) -> String { decode(self.word()) }
    fn texts(&mut self) -> Vec<String> { self.rows(Self::text) }
    fn rows<T>(&mut self, mut parse: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.number::<usize>()).map(|_| parse(self)).collect()
    }
}

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(out: &mut String, text: &str) {
    out.push('x');
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
}

trait Text {
    fn as_text(&self) -> &str;
}
impl Text for String {
    fn as_text(&self) -> &str { self }
}

trait Output {
    fn encode(&self) -> String;
    fn digest(&self) -> u64;
}
trait Row {
    fn encode_row(&self, out: &mut String);
    fn hash_row(&self, hash: &mut DefaultHasher);
}
impl Row for String {
    fn encode_row(&self, out: &mut String) { hex(out, self); }
    fn hash_row(&self, hash: &mut DefaultHasher) { self.hash(hash); }
}
impl<T: Row> Output for [T] {
    fn encode(&self) -> String {
        let mut out = self.len().to_string();
        for row in self {
            out.push(' ');
            row.encode_row(&mut out);
        }
        out
    }
    fn digest(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        self.len().hash(&mut hash);
        for row in self { row.hash_row(&mut hash); }
        hash.finish()
    }
}
impl Output for bool {
    fn encode(&self) -> String { u8::from(*self).to_string() }
    fn digest(&self) -> u64 { u64::from(*self) }
}

macro_rules! group_map {
    ($lane:path, $value:expr, decode) => {{
        use $lane as Group;
        match $value {
            "go" => Group::Go, "chat" => Group::Chat, "pane" => Group::Pane,
            "view" => Group::View, "project" => Group::Project, "settings" => Group::Settings,
            "help" => Group::Help, other => panic!("bad group {other}"),
        }
    }};
    ($lane:path, $value:expr, encode) => {{
        use $lane as Group;
        match $value {
            Group::Go => "go", Group::Chat => "chat", Group::Pane => "pane",
            Group::View => "view", Group::Project => "project", Group::Settings => "settings",
            Group::Help => "help",
        }
    }};
}

macro_rules! section_map {
    ($lane:path, $value:expr, decode) => {{
        use $lane as Section;
        match $value {
            "Now" => Section::Now, "Frequent" => Section::Frequent, "Recent" => Section::Recent,
            "Start" => Section::Start, "Browse" => Section::Browse, "Back" => Section::Back,
            "Command" => Section::Command, "Set" => Section::Set, "Legacy" => Section::Legacy,
            "Session" => Section::Session, other => panic!("bad section {other}"),
        }
    }};
    ($lane:path, $value:expr, encode) => {{
        use $lane as Section;
        match $value {
            Section::Now => "Now", Section::Frequent => "Frequent", Section::Recent => "Recent",
            Section::Start => "Start", Section::Browse => "Browse", Section::Back => "Back",
            Section::Command => "Command", Section::Set => "Set", Section::Legacy => "Legacy",
            Section::Session => "Session",
        }
    }};
}

macro_rules! row_types {
    ($lane:ident) => {
        impl Row for $lane::Count {
            fn encode_row(&self, out: &mut String) {
                hex(out, self.id.as_text());
                write!(out, " {}", self.n).unwrap();
            }
            fn hash_row(&self, hash: &mut DefaultHasher) {
                (self.id.as_text(), self.n).hash(hash);
            }
        }
        impl Row for $lane::TopRow {
            fn encode_row(&self, out: &mut String) {
                out.push_str(section_map!($lane::Section, self.section, encode));
                out.push(' ');
                hex(out, self.id.as_text());
            }
            fn hash_row(&self, hash: &mut DefaultHasher) {
                (section_map!($lane::Section, self.section, encode), self.id.as_text()).hash(hash);
            }
        }
        impl Row for $lane::BrowseRow {
            fn encode_row(&self, out: &mut String) {
                write!(out, "{} {}", group_map!($lane::Group, self.group, encode), self.n).unwrap();
            }
            fn hash_row(&self, hash: &mut DefaultHasher) {
                (group_map!($lane::Group, self.group, encode), self.n).hash(hash);
            }
        }
    };
}
row_types!(hand);
row_types!(sol);

macro_rules! sel_output {
    ($lane:ident) => {
        impl Output for $lane::Sel {
            fn encode(&self) -> String {
                match self {
                    Self::Nothing => "-".into(),
                    Self::At(i) => i.to_string(),
                }
            }
            fn digest(&self) -> u64 {
                match self {
                    Self::Nothing => 0,
                    Self::At(i) => *i as u64 + 1,
                }
            }
        }
    };
}
sel_output!(hand);
sel_output!(sol);

macro_rules! operation {
    ($lane:ident, $line:expr, $method:ident) => {{
        let mut p = Packet($line.split_whitespace());
        let state = |value| match value {
            "Top" => $lane::PState::Top,
            "InGroup" => $lane::PState::InGroup,
            "Legacy" => $lane::PState::Legacy,
            _ => panic!("bad palette state {value}"),
        };
        let groups = |p: &mut Packet<'_>| $lane::vector(p.rows(|p| $lane::GroupCount {
            group: group_map!($lane::Group, p.word(), decode),
            browse: p.number(), legacy: p.number(),
        }));
        let cmds = |p: &mut Packet<'_>| $lane::vector(p.rows(|p| $lane::Cmd {
            id: $lane::text(p.text()), group: group_map!($lane::Group, p.word(), decode),
            visible: p.bit(), label_score: $lane::score(p.score()), kw_score: $lane::score(p.score()),
        }));
        let counts = |p: &mut Packet<'_>| $lane::vector(p.rows(|p| $lane::Count {
            id: $lane::text(p.text()), n: p.number(),
        }));
        let strings = |p: &mut Packet<'_>| $lane::vector(p.rows(|p| $lane::text(p.text())));
        let entry = p.word();
        match entry {
            "recent" => {
                let rows = $lane::vector(p.rows(|p| $lane::RawRecent {
                    text: {
                        let (is_str, s) = (p.bit(), p.text());
                        is_str.then(|| $lane::text(s))
                    },
                }));
                let known = p.texts();
                Box::new(move || $lane::read_recent(black_box(&rows), &known).as_slice().$method())
            }
            "counts" => {
                let rows = $lane::vector(p.rows(|p| {
                    let (id, is_int, n) = (p.text(), p.bit(), p.number());
                    $lane::RawCount {
                        id: $lane::text(id),
                        value: if is_int { $lane::CountVal::Int(n) } else { $lane::CountVal::Other },
                    }
                }));
                let known = p.texts();
                Box::new(move || $lane::read_counts(black_box(&rows), &known).as_slice().$method())
            }
            "remember" => {
                let (recent, id) = (p.texts(), p.text());
                Box::new(move || $lane::remember_recent(black_box(&recent), &id).as_slice().$method())
            }
            "bump" => {
                let (rows, id) = (counts(&mut p), p.text());
                Box::new(move || $lane::bump_count(black_box(&rows), &id).as_slice().$method())
            }
            "sessions" => {
                let current = p.optional(decode).map($lane::text);
                let rows = $lane::vector(p.rows(|p| $lane::Sess {
                    id: $lane::text(p.text()), score: $lane::score(p.score()), updated_ms: p.number(),
                }));
                Box::new(move || $lane::sessions(black_box(&rows), black_box(&current)).as_slice().$method())
            }
            "sets" => {
                let rows = $lane::vector(p.rows(|p| $lane::SetRow {
                    id: $lane::text(p.text()), current: p.bit(), number: p.number(), score: $lane::score(p.score()),
                }));
                Box::new(move || $lane::set_picks(black_box(&rows)).as_slice().$method())
            }
            "matching" => {
                let rows = cmds(&mut p);
                Box::new(move || $lane::matching(black_box(&rows)).as_slice().$method())
            }
            "legacy" => {
                let query = p.bit();
                let rows = $lane::vector(p.rows(|p| $lane::Scored { id: $lane::text(p.text()), score: $lane::score(p.score()) }));
                Box::new(move || $lane::legacy_filter(black_box(&rows), query).as_slice().$method())
            }
            "top" => {
                let input = $lane::TopIn {
                    attention: p.bit(), visible: strings(&mut p), recent: strings(&mut p),
                    counts: counts(&mut p), groups: groups(&mut p),
                };
                Box::new(move || $lane::top_entries(black_box(&input)).as_slice().$method())
            }
            "browse" => {
                let groups = groups(&mut p);
                Box::new(move || $lane::browse_counts(black_box(&groups)).as_slice().$method())
            }
            "render" => {
                let input = $lane::RenderIn {
                    state: state(p.word()), group: group_map!($lane::Group, p.word(), decode), query: p.bit(),
                    top: $lane::vector(p.rows(|p| $lane::TopRow {
                        section: section_map!($lane::Section, p.word(), decode), id: $lane::text(p.text()),
                    })),
                    cmds: cmds(&mut p), sets: strings(&mut p), legacy: strings(&mut p), sessions: strings(&mut p),
                };
                Box::new(move || $lane::render_entries(black_box(&input)).as_slice().$method())
            }
            "first" | "notice" => {
                let state = state(p.word());
                let query = p.bit();
                let back = $lane::back_flags(p.rows(Packet::bit));
                if entry == "notice" {
                    Box::new(move || matches!($lane::select(black_box(&back), true, &state), $lane::Sel::Nothing).$method())
                } else {
                    Box::new(move || $lane::select(black_box(&back), query, &state).$method())
                }
            }
            "keys" => {
                let active = p.optional(|s| s.parse().unwrap());
                let (length, down) = (p.number(), p.bit());
                Box::new(move || $lane::key(black_box(active), length, down).$method())
            }
            _ => panic!("bad entry {entry}"),
        }
    }};
}
fn perf(rounds: usize, calls: usize, cell: &str, lane: &str) {
    let input = std::fs::read_to_string(format!("perf-{cell}.txt")).unwrap();
    let operations: Vec<Box<dyn Fn() -> u64>> = input.lines().map(|line| {
        let operation: Box<dyn Fn() -> u64> = match lane {
            "hand" => operation!(hand_lane, line, digest),
            "pruv" => operation!(pruv_lane, line, digest),
            _ => panic!("bad lane {lane}"),
        };
        operation
    }).collect();
    assert!(!operations.is_empty() && calls > 0 && rounds > 0);
    let mut times = Vec::with_capacity(rounds);
    let mut allocs = Vec::with_capacity(rounds);
    let mut check = 0u64;
    let mut peak = 0u64;
    for _ in 0..rounds {
        let before = ALLOCS.load(Relaxed);
        let base = LIVE.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        for i in 0..calls {
            check = check.wrapping_add(black_box(operations[i % operations.len()]()));
        }
        times.push(start.elapsed().as_nanos());
        allocs.push(ALLOCS.load(Relaxed) - before);
        peak = peak.max(PEAK.load(Relaxed) - base);
    }
    times.sort_unstable();
    allocs.sort_unstable();
    println!("{{\"median_ns\":{},\"allocs_per_round\":{},\"peak_heap\":{peak},\"check\":{check}}}", times[rounds / 2], allocs[rounds / 2]);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let h: Box<dyn Fn() -> String> = operation!(hand_lane, line, encode);
                let p: Box<dyn Fn() -> String> = operation!(pruv_lane, line, encode);
                println!("{}|{}", h(), p());
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4], &args[5]),
        mode => panic!("bad mode {mode}"),
    }
}
