#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(pruv_llvm)]
use port::{pruv_elements::{Received, TargetItem}, pruv_owned::PruvOwned};
#[cfg(not(pruv_llvm))]
use port::{Received, TargetItem};

#[cfg(pruv_llvm)]
type PortItems = PruvOwned<TargetItem>;
#[cfg(not(pruv_llvm))]
type PortItems = Vec<TargetItem>;

#[derive(Clone, Copy)]
enum Kind { Set, Session }

impl Kind {
    fn parse(token: &str) -> Self {
        match token {
            "set" => Self::Set,
            "session" => Self::Session,
            _ => panic!("unknown target kind {token}"),
        }
    }

    fn hand(self) -> hand::TargetKind {
        match self { Self::Set => hand::TargetKind::Set, Self::Session => hand::TargetKind::Session }
    }

    fn port(self) -> port::TargetKind {
        match self { Self::Set => port::TargetKind::Set, Self::Session => port::TargetKind::Session }
    }
}

enum Case {
    Key(Kind, String),
    Has(Option<String>, bool),
    Receive { revision: i64, kept: i64, host: String, hand: Vec<hand::TargetItem>, port: PortItems },
    Ids(Kind, Vec<String>),
    Gone(Vec<String>, Vec<String>),
    Sets(Vec<String>, Vec<String>, Vec<String>),
}

#[cfg(pruv_llvm)]
type PortIndices = PruvOwned<i64>;
#[cfg(not(pruv_llvm))]
type PortIndices = Vec<i64>;

enum Answer {
    Key(String),
    Has(bool),
    Stale,
    Indices(Vec<usize>),
    PortIndices(PortIndices),
    Ids(Vec<String>),
}

fn hex(text: &str) -> String {
    let mut out = String::from("s");
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn decode(token: &str) -> String {
    let rest = token.strip_prefix('s').unwrap();
    assert_eq!(rest.len() % 2, 0);
    let bytes = (0..rest.len()).step_by(2)
        .map(|i| u8::from_str_radix(&rest[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn strings(fields: &mut SplitWhitespace<'_>) -> Vec<String> {
    let n = fields.next().unwrap().parse::<usize>().unwrap();
    (0..n).map(|_| decode(fields.next().unwrap())).collect()
}

fn flag(fields: &mut SplitWhitespace<'_>) -> bool {
    match fields.next().unwrap() {
        "1" => true,
        "0" => false,
        bit => panic!("invalid flag {bit}"),
    }
}

#[cfg(pruv_llvm)]
fn item_text(s: &str) -> PruvOwned<u8> { PruvOwned::from_str(s) }
#[cfg(not(pruv_llvm))]
fn item_text(s: &str) -> String { s.to_owned() }

#[cfg(pruv_llvm)]
fn item_kind(kind: Kind) -> port::pruv_elements::TargetKind {
    match kind {
        Kind::Set => port::pruv_elements::TargetKind::Set,
        Kind::Session => port::pruv_elements::TargetKind::Session,
    }
}
#[cfg(not(pruv_llvm))]
fn item_kind(kind: Kind) -> port::TargetKind { kind.port() }

impl Case {
    fn parse(line: &str) -> Self {
        let mut fields = line.split_whitespace();
        let case = match fields.next().unwrap() {
            "key" => Self::Key(Kind::parse(fields.next().unwrap()), decode(fields.next().unwrap())),
            "has" => {
                let id = fields.next().unwrap();
                Self::Has((id != "-").then(|| decode(id)), flag(&mut fields))
            }
            "receive" => {
                let revision = fields.next().unwrap().parse().unwrap();
                let kept = fields.next().unwrap().parse().unwrap();
                let host = fields.next().unwrap();
                let host = if host == "-" { String::new() } else { decode(host) };
                let n = fields.next().unwrap().parse().unwrap();
                let mut hand = Vec::with_capacity(n);
                let mut port = PortItems::with_capacity(n);
                for _ in 0..n {
                    let host = decode(fields.next().unwrap());
                    let kind = Kind::parse(fields.next().unwrap());
                    let id = decode(fields.next().unwrap());
                    let has_image = flag(&mut fields);
                    port.push(TargetItem { host: item_text(&host), kind: item_kind(kind), id: item_text(&id), has_image });
                    hand.push(hand::TargetItem { host, kind: kind.hand(), id, has_image });
                }
                Self::Receive { revision, kept, host, hand, port }
            }
            "ids" => Self::Ids(Kind::parse(fields.next().unwrap()), strings(&mut fields)),
            "gone" => Self::Gone(strings(&mut fields), strings(&mut fields)),
            "sets" => Self::Sets(strings(&mut fields), strings(&mut fields), strings(&mut fields)),
            op => panic!("unknown operation {op}"),
        };
        assert!(fields.next().is_none());
        case
    }

    fn hand(&self) -> Answer {
        match self {
            Self::Key(kind, id) => Answer::Key(hand::target_key(kind.hand(), id)),
            Self::Has(id, image) => Answer::Has(hand::has_background(id.as_deref(), *image)),
            Self::Receive { revision, kept, host, hand, .. } => match hand::receive(*revision, *kept, hand, host) {
                hand::Received::Stale => Answer::Stale,
                hand::Received::Keep(indices) => Answer::Indices(indices),
            },
            Self::Ids(kind, keys) => Answer::Ids(hand::ids_of(keys, kind.hand())),
            Self::Gone(candidates, live) => Answer::Ids(hand::gone(candidates, live)),
            Self::Sets(candidates, confirmed, listed) => Answer::Ids(hand::gone_sets(candidates, confirmed, listed)),
        }
    }

    fn port(&self) -> Answer {
        match self {
            Self::Key(kind, id) => {
                let key = port::target_key(kind.port(), id);
                #[cfg(pruv_llvm)]
                let key = key.into_string().unwrap();
                Answer::Key(key)
            }
            Self::Has(id, image) => Answer::Has(port::has_background(id, *image)),
            Self::Receive { revision, kept, host, port, .. } => match port::receive(*revision, *kept, port, host) {
                Received::Stale => Answer::Stale,
                Received::Keep(indices) => Answer::PortIndices(indices),
            },
            Self::Ids(kind, keys) => Answer::Ids(port::ids_of(keys, kind.port())),
            Self::Gone(candidates, live) => Answer::Ids(port::gone(candidates, live)),
            Self::Sets(candidates, confirmed, listed) => Answer::Ids(port::gone_sets(candidates, confirmed, listed)),
        }
    }
}

impl Answer {
    fn packet(&self) -> String {
        match self {
            Self::Key(key) => hex(key),
            Self::Has(value) => u8::from(*value).to_string(),
            Self::Stale => "-".to_owned(),
            Self::Indices(indices) => indices.iter().map(usize::to_string).collect::<Vec<_>>().join(","),
            Self::PortIndices(indices) => indices.as_slice().iter().map(i64::to_string).collect::<Vec<_>>().join(","),
            Self::Ids(ids) => ids.iter().map(|id| hex(id)).collect::<Vec<_>>().join(","),
        }
    }
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = io::stdin().lock().lines();
    if args[1] == "cases" {
        for line in input {
            let case = Case::parse(&line.unwrap());
            println!("{}\t{}", case.hand().packet(), case.port().packet());
        }
        return;
    }

    let operation = match args[2].as_str() {
        "hand" => Case::hand,
        "port" => Case::port,
        lane => panic!("unknown lane {lane}"),
    };
    let repetitions: usize = args[3].parse().unwrap();
    let cases: Vec<_> = input.map(|line| Case::parse(&line.unwrap())).collect();
    assert!(!cases.is_empty());
    let start = Instant::now();
    let before = ALLOCS.load(Relaxed);
    for _ in 0..repetitions {
        for case in &cases {
            black_box(operation(black_box(case)));
        }
    }
    println!("{} {}", start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before);
}
