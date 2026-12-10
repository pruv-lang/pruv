#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;
// call right before the timed loop: (allocations so far, live bytes), with the peak reset to the live bytes
fn mark() -> (usize, usize) {
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    (ALLOCS.load(Relaxed), live)
}

struct Fields<'a>(std::str::Split<'a, char>);

impl Fields<'_> {
    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn string(&mut self) -> String {
        let hex = self.0.next().unwrap();
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn list<T>(&mut self, get: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.int()).map(|_| get(self)).collect()
    }
}

macro_rules! kind {
    ($lane:ident, $f:ident) => {
        match $f.int() {
            0 => $lane::Kind::Missing,
            1 => $lane::Kind::Str,
            2 => $lane::Kind::Bool,
            3 => $lane::Kind::Int,
            4 => $lane::Kind::Array,
            5 => $lane::Kind::Object,
            6 => $lane::Kind::Other,
            n => panic!("unknown kind {n}"),
        }
    };
}

macro_rules! text {
    ($lane:ident, $f:ident) => {
        $lane::Text { kind: kind!($lane, $f), text: $f.string() }
    };
}

macro_rules! num {
    ($lane:ident, $f:ident) => {
        $lane::Num { kind: kind!($lane, $f), value: $f.int() }
    };
}

macro_rules! name {
    ($result:expr, $lane:ident :: $error:ident { $($v:ident)* }) => {
        match $result {
            None => "ok",
            $(Some($lane::$error::$v) => stringify!($v),)*
        }
    };
}

macro_rules! call {
    ($lane:ident, $op:expr, $wire:expr) => {{
        let mut f = Fields($wire.clone());
        let verdict: &str = match $op {
            "uuid" => if $lane::session_id_ok(&f.string()) { "1" } else { "0" },
            "ids" => if $lane::history_ids_ok(&f.list(Fields::string)) { "1" } else { "0" },
            "strings" => {
                let array = kind!($lane, f);
                let items = f.list(|f| kind!($lane, f));
                name!($lane::strings_code(array, &items), $lane::StringsError { Shape Item })
            }
            "codeInput" => {
                let input = $lane::CodeInput {
                    source: f.string(),
                    text: text!($lane, f),
                    tab_id: text!($lane, f),
                    item_id: text!($lane, f),
                    username: text!($lane, f),
                    origin: text!($lane, f),
                };
                name!($lane::code_input_code(&input),
                    $lane::CodeInputError { Source Text TabId ItemId Username Origin })
            }
            "fill" => {
                let fill = $lane::ProfileFill { section: num!($lane, f), on: kind!($lane, f) };
                let items = f.list(|f| num!($lane, f));
                name!($lane::profile_fill_code(&fill, &items), $lane::ProfileFillError { Section On })
            }
            "profileInput" => {
                let input = $lane::ProfileInput {
                    values: kind!($lane, f),
                    value_kinds: f.list(|f| kind!($lane, f)),
                    values_text: f.list(Fields::string),
                    label: text!($lane, f),
                    id: text!($lane, f),
                    rev: kind!($lane, f),
                };
                name!($lane::profile_input_code(&input),
                    $lane::ProfileInputError { Values Value Label Id Rev })
            }
            "importInput" => {
                let input = $lane::ImportInput {
                    kind: f.string(),
                    browser_id: text!($lane, f),
                    profile_id: text!($lane, f),
                    token: text!($lane, f),
                    passwords: kind!($lane, f),
                    cookies: kind!($lane, f),
                    conflict: f.string(),
                    primary: text!($lane, f),
                };
                name!($lane::import_input_code(&input), $lane::ImportInputError {
                    SourceKind BrowserId ProfileId Token Passwords Cookies Conflict PrimaryPassword })
            }
            "historyQueryOf" => {
                let query = $lane::HistoryQuery {
                    object: kind!($lane, f),
                    viewer: text!($lane, f),
                    query: text!($lane, f),
                    who: text!($lane, f),
                    offset: num!($lane, f),
                    limit: num!($lane, f),
                    id: text!($lane, f),
                };
                name!($lane::history_query_code(&query),
                    $lane::HistoryQueryError { Object Viewer Query Who Offset Limit Id })
            }
            "historyTargetOf" => {
                let target = $lane::HistoryTarget {
                    object: kind!($lane, f),
                    ids: kind!($lane, f),
                    range: f.string(),
                    who: f.string(),
                };
                let ids = f.list(Fields::string);
                name!($lane::history_target_code(&target, &ids),
                    $lane::HistoryTargetError { Object Ids IdItem Range Who })
            }
            "bookmarkActionOf" => {
                let action = $lane::BookmarkAction {
                    object: kind!($lane, f),
                    action: f.string(),
                    id: text!($lane, f),
                    title: text!($lane, f),
                    url: text!($lane, f),
                };
                name!($lane::bookmark_action_code(&action),
                    $lane::BookmarkActionError { Object Action Url Title Id })
            }
            _ => panic!("unknown operation"),
        };
        assert!(f.0.next().is_none(), "unused fields for {}", $op);
        verdict
    }};
}

macro_rules! code_sample {
    ($lane:ident) => {
        $lane::CodeInput {
            source: "text".to_owned(),
            text: $lane::Text { kind: $lane::Kind::Str, text: "sample".to_owned() },
            tab_id: $lane::Text { kind: $lane::Kind::Missing, text: String::new() },
            item_id: $lane::Text { kind: $lane::Kind::Missing, text: String::new() },
            username: $lane::Text { kind: $lane::Kind::Missing, text: String::new() },
            origin: $lane::Text { kind: $lane::Kind::Missing, text: String::new() },
        }
    };
}

macro_rules! query_sample {
    ($lane:ident, $uuid:expr) => {
        $lane::HistoryQuery {
            object: $lane::Kind::Object,
            viewer: $lane::Text { kind: $lane::Kind::Str, text: $uuid.to_owned() },
            query: $lane::Text { kind: $lane::Kind::Str, text: "sample".to_owned() },
            who: $lane::Text { kind: $lane::Kind::Str, text: "agent".to_owned() },
            offset: $lane::Num { kind: $lane::Kind::Int, value: 0 },
            limit: $lane::Num { kind: $lane::Kind::Int, value: 100 },
            id: $lane::Text { kind: $lane::Kind::Missing, text: String::new() },
        }
    };
}

macro_rules! perf {
    ($lane:ident, $cell:expr) => {{
        let ids = vec!["0123456789".to_owned(); 10_000];
        let uuid = "01234567-abcd-9876-ABCD-0123456789ef";
        let code = code_sample!($lane);
        let query = query_sample!($lane, uuid);
        let before = mark();
        let start = Instant::now();
        match $cell {
            "history_ids_ok" => for _ in 0..200 {
                black_box($lane::history_ids_ok(black_box(&ids)));
            },
            "session_id_ok" => for _ in 0..1_000_000 {
                black_box($lane::session_id_ok(black_box(uuid)));
            },
            "code_input_code" => for _ in 0..1_000_000 {
                black_box($lane::code_input_code(black_box(&code)).is_none());
            },
            "history_query_code" => for _ in 0..1_000_000 {
                black_box($lane::history_query_code(black_box(&query)).is_none());
            },
            _ => panic!("unknown perf cell"),
        }
        let ns = start.elapsed().as_nanos();
        println!("{ns} {} {}", ALLOCS.load(Relaxed) - before.0, PEAK.load(Relaxed) - before.1);
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [lane, cell] = args.as_slice() {
        match lane.as_str() {
            "hand" => perf!(hand, cell.as_str()),
            "pruv" => perf!(sol, cell.as_str()),
            _ => panic!("unknown lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut wire = line.split('\t');
        let op = wire.next().unwrap();
        println!("{}\t{}", call!(hand, op, wire), call!(sol, op, wire));
    }
}
