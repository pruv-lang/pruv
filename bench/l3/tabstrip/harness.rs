#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Packet<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Packet<'a> {
    fn new(line: &'a str) -> Self { Self(line.split_whitespace()) }
    fn word(&mut self) -> &'a str { self.0.next().expect("packet field") }
    fn number<T: std::str::FromStr>(&mut self) -> T where T::Err: std::fmt::Debug {
        self.word().parse().expect("packet number")
    }
    fn bit(&mut self) -> bool {
        match self.word() { "0" => false, "1" => true, word => panic!("invalid bit {word}") }
    }
    fn text(&mut self) -> String {
        let word = self.word();
        if word == "." { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        String::from_utf8((0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
    }
    fn optional(&mut self) -> Option<String> { self.bit().then(|| self.text()) }
    fn vector<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.number::<usize>()).map(|_| read(self)).collect()
    }
}

fn hex(text: impl AsRef<[u8]>) -> String {
    let bytes = text.as_ref();
    if bytes.is_empty() { return ".".into(); }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn ids(out: &mut String, values: Vec<String>) {
    write!(out, "{}", values.len()).unwrap();
    for value in values { write!(out, " {}", hex(value)).unwrap(); }
}

mod regular {
    pub fn text(value: String) -> String { value }
    pub fn optional(value: Option<String>) -> Option<String> { value }
    pub fn tabs<T>(values: Vec<T>) -> Vec<T> { values }
}

macro_rules! lane {
    ($module:ident, $api:ident, $types:ident, $storage:ident, $active:ident, $who:ident, $rows:ident, $bytes:ident, $enabled:meta) => {
        mod $module {
            use super::*;
            use $api::{last_user_tab, look_of, owners_of, tab_name, LookDeps};
            #[cfg($enabled)]
            use $api::{group_members, strip_rows, visible_tabs};
            use $types::{Engine, LiveTip, Look, Name, Tab, TakeState, Tip, Who};
            #[cfg($enabled)]
            use $types::{EKind, Part, StripState};
            use $storage::{optional, tabs, text};

            fn engine(word: &str) -> Engine {
                match word {
                    "claude" => Engine::Claude, "codex" => Engine::Codex, "grok" => Engine::Grok,
                    "other" => Engine::Other, _ => panic!("unknown engine {word}"),
                }
            }

            fn engine_word(kind: &Engine) -> &str {
                match kind { Engine::Claude => "claude", Engine::Codex => "codex", Engine::Grok => "grok", Engine::Other => "other" }
            }

            fn take(word: &str) -> TakeState {
                match word {
                    "starting" => TakeState::Starting, "held" => TakeState::Held, _ => panic!("invalid state {word}"),
                }
            }

            fn tab(p: &mut Packet) -> Tab {
                let id = text(p.text());
                let title = text(p.text());
                let url = p.text();
                let host = text(p.optional().filter(|host| !host.is_empty()).unwrap_or_else(|| url.clone()));
                Tab {
                    id, title, url: text(url), host,
                    handoff: optional(p.optional()), takeover: optional(p.optional()),
                    owner: optional(p.optional()), shared: optional(p.optional()),
                    has_take: p.bit(), take_state: take(p.word()), last_used: p.number(),
                    pinned: p.bit(), suspended: p.bit(), keep: p.bit(), muted: p.bit(), audible: p.bit(),
                    agent_active: p.bit(), user_turn: p.bit(), loading: p.bit(), permission: p.bit(), dialog: p.bit(),
                    favicon: text(p.text()),
                }
            }

            fn look_text(look: Look) -> String {
                let tip = match look.tip { Tip::Agent => "agent", Tip::Shared => "shared", Tip::Plain => "plain" };
                let take = match look.take_state { TakeState::Starting => "starting", TakeState::Held => "held" };
                let mut fields: Vec<&str> = Vec::new();
                let bit = |value| if value { "1" } else { "0" };
                fields.extend([look.active, look.agent_active, look.pinned, look.suspended,
                    look.grouped, look.host, look.draggable].map(bit));
                let live_tip = match look.live_tip {
                    Some(LiveTip::UserTurn) => "browser.panel.userTurn",
                    Some(LiveTip::AgentLive) => "browser.tabs.agentLive",
                    None => "-",
                };
                let line = if look.has_engine { format!("var(--engine-{})", engine_word(&look.line)) } else { "-".into() };
                fields.extend([engine_word(&look.ec), bit(look.live), live_tip, bit(look.user_turn),
                    &line, tip, bit(look.favicon), bit(look.loading),
                    engine_word(&look.engine), bit(look.has_engine), bit(look.shared), bit(look.handoff),
                    bit(look.has_take), take, bit(look.take_badge)]);
                fields.extend([look.perm, look.offer, look.keep, look.dialog, look.sound, look.muted, look.close_block].map(bit));
                fields.join(" ")
            }

            fn prepare(mut p: Packet, kind: &str, out: bool) -> Box<dyn FnMut() -> Option<String>> {
                match kind {
                    "name" => {
                        let tab = tab(&mut p);
                        Box::new(move || {
                            let name = black_box(tab_name(black_box(&tab)));
                            out.then(|| match name {
                                Name::Title(value) => format!("title {}", hex($bytes!(&value))),
                                Name::Host(value) => format!("host {}", hex($bytes!(&value))),
                                Name::NewTab => "new".into(),
                            })
                        })
                    }
                    "owners" => {
                        let tab = tab(&mut p);
                        Box::new(move || {
                            let owners = black_box(owners_of(black_box(&tab)));
                            out.then(|| {
                                let mut answer = String::new();
                                ids(&mut answer, owners);
                                answer
                            })
                        })
                    }
                    "last" => {
                        let list = tabs(p.vector(tab));
                        Box::new(move || {
                            let id = black_box(last_user_tab(black_box(&list)));
                            out.then(|| match id { Some(id) => format!("1 {}", hex(id)), None => "0".into() })
                        })
                    }
                    "look" => {
                        let tab = tab(&mut p);
                        let who = Who {
                            has_owner: p.bit(), owner_engine: engine(p.word()),
                            has_sharer: p.bit(), sharer_engine: engine(p.word()),
                        };
                        let active = p.optional();
                        let deps = LookDeps {
                            host: p.bit(), offer: p.bit(), close_block: p.bit(), can_move: p.bit(), can_mute: p.bit(),
                        };
                        let grouped = p.bit();
                        Box::new(move || {
                            let look = black_box(look_of(black_box(&tab), $who!(who), $active!(active), deps, grouped));
                            out.then(|| look_text(look))
                        })
                    }
                    #[cfg(not($enabled))]
                    "rows" => Box::new(|| Some("off".into())),
                    #[cfg($enabled)]
                    "rows" => {
                        let steps = p.vector(|p| {
                            let own = tabs(p.vector(tab));
                            let remote = tabs(p.vector(tab));
                            let active = p.optional();
                            let collapsed = p.vector(Packet::text);
                            let probes = p.vector(Packet::text);
                            (own, remote, active, collapsed, probes)
                        });
                        let mut state = StripState { runs: Vec::new() };
                        Box::new(move || {
                            let mut answer = if out { steps.len().to_string() } else { String::new() };
                            for (own, remote, active, collapsed, probes) in &steps {
                                let rows = black_box(strip_rows(&mut state, black_box(own), remote, $active!(active), collapsed));
                                let shown = black_box(visible_tabs(&rows));
                                if !out { continue; }
                                write!(answer, " {}", rows.len()).unwrap();
                                for row in $rows!(rows) {
                                    let kind = match row.kind { EKind::TabAt => "tab", EKind::Head => "head", EKind::Sep => "sep" };
                                    write!(answer, " {kind} {} {} {} {}", hex($bytes!(&row.id)),
                                        u8::from(row.grouped), row.n, u8::from(row.perm)).unwrap();
                                }
                                answer.push(' ');
                                ids(&mut answer, shown);
                                write!(answer, " {}", probes.len()).unwrap();
                                for owner in probes {
                                    let Some(index) = group_members(&state.runs, owner) else {
                                        answer.push_str(" 0 0");
                                        continue;
                                    };
                                    let run = &state.runs[index];
                                    let source = match run.part { Part::Own => own, Part::Remote => remote };
                                    let Some(members) = source.get(run.start..run.end) else {
                                        answer.push_str(" invalid");
                                        continue;
                                    };
                                    write!(answer, " {}", members.len()).unwrap();
                                    for tab in members { write!(answer, " {}", hex($bytes!(&tab.id))).unwrap(); }
                                    match run.asking.and_then(|at| source.get(at)) {
                                        Some(tab) => write!(answer, " 1 {}", hex($bytes!(&tab.id))).unwrap(),
                                        None => answer.push_str(" 0"),
                                    }
                                }
                            }
                            out.then_some(answer)
                        })
                    }
                    _ => panic!("unknown case {kind}"),
                }
            }

            pub fn packet(line: &str, output: bool) -> Box<dyn FnMut() -> Option<String>> {
                let mut p = Packet::new(line);
                let kind = p.word();
                prepare(p, kind, output)
            }
        }
    }
}
macro_rules! borrow { ($value:ident) => { &$value }; }
macro_rules! value { ($value:ident) => { $value }; }
macro_rules! deref { ($value:ident) => { $value.as_deref() }; }
macro_rules! slice { ($value:ident) => { $value.as_slice() }; }
macro_rules! native_bytes { ($value:expr) => { ($value).as_bytes() }; }

lane!(hand_lane, hand, hand, regular, deref, borrow, slice, native_bytes, all());
lane!(pruv_lane, sol, sol, regular, borrow, value, slice, native_bytes, not(off_rows));

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[2]).unwrap();
    match args[1].as_str() {
        "cases" => {
            for line in input.lines() {
                println!("{}|{}", hand_lane::packet(line, true)().unwrap(), pruv_lane::packet(line, true)().unwrap());
            }
        }
        "perf" => {
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            let lane = match args[5].as_str() {
                "hand" => hand_lane::packet, "pruv" => pruv_lane::packet, _ => panic!("invalid lane"),
            };
            let mut check = DefaultHasher::new();
            let mut cases: Vec<_> = input.lines().map(|line| {
                lane(line, true)().hash(&mut check);
                lane(line, false)
            }).collect();
            let size = cases.len();
            let mut times = Vec::with_capacity(rounds);
            let mut allocations = 0;
            for _ in 0..rounds {
                let before = ALLOCS.load(Relaxed);
                let start = Instant::now();
                for call in 0..calls {
                    black_box(cases[call % size]());
                }
                times.push(start.elapsed().as_nanos());
                allocations += ALLOCS.load(Relaxed) - before;
            }
            times.sort_unstable();
            println!("{{\"median_ns\":{},\"allocs_per_round\":{},\"check\":{}}}",
                times[times.len() / 2], allocations as f64 / rounds as f64, check.finish());
        }
        _ => panic!("invalid mode"),
    }
}
