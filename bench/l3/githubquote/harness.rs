#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[cfg(pruv)]
#[path = "@SOL@"] mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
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
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout) }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

enum Output<T> {
    Text(T),
    Fit(String),
    Missing,
    Number(i64),
    Flag(bool),
}
impl<T: Bytes> Output<T> {
    fn encode(self) -> String {
        match self {
            Self::Text(value) => encode_text(value.bytes()),
            Self::Fit(value) => encode_text(value.as_bytes()),
            Self::Missing => "!".into(),
            Self::Number(n) => n.to_string(),
            Self::Flag(value) => if value { "T".into() } else { "F".into() },
        }
    }
}

fn encode_text(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn decode(s: &str) -> String {
    if s == "-" { return String::new(); }
    let bytes = (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn rows(s: &str) -> impl Iterator<Item = Vec<&str>> {
    s.split(',').filter(|row| *row != "-").map(|row| row.split(':').collect())
}

#[derive(Default)]
struct Review {
    words: Vec<String>,
    pr_url: String,
    path: Vec<String>,
    line: Vec<i64>,
    original: Vec<i64>,
    outdated: Vec<bool>,
    ends: Vec<i64>,
    picked: Vec<bool>,
    author: Vec<String>,
    body: Vec<String>,
    url: Vec<String>,
    truncated: Vec<bool>,
    r_author: Vec<String>,
    r_url: Vec<String>,
    state: Vec<String>,
    r_body: Vec<String>,
    r_truncated: Vec<bool>,
    r_picked: Vec<bool>,
}

impl Review {
    fn parse(w: &[&str]) -> Self {
        let mut review = Self {
            words: w[0].split(',').map(decode).collect(),
            pr_url: decode(w[1]),
            ..Self::default()
        };
        for row in rows(w[2]) {
            review.path.push(decode(row[0]));
            review.line.push(row[1].parse().unwrap());
            review.original.push(row[2].parse().unwrap());
            review.outdated.push(row[3] == "1");
            review.ends.push(row[4].parse().unwrap());
            review.picked.push(row[5] == "1");
        }
        for row in rows(w[3]) {
            review.author.push(decode(row[0]));
            review.body.push(decode(row[1]));
            review.url.push(decode(row[2]));
            review.truncated.push(row[3] == "1");
        }
        for row in rows(w[4]) {
            review.r_author.push(decode(row[0]));
            review.r_url.push(decode(row[1]));
            review.state.push(decode(row[2]));
            review.r_body.push(decode(row[3]));
            review.r_truncated.push(row[4] == "1");
            review.r_picked.push(row[5] == "1");
        }
        review
    }
}

enum Case {
    Max,
    One(String),
    Clip(String, i64),
    Path(String, String),
    Quote([String; 13]),
    Fit([String; 4]),
    State(String),
    Review(Box<Review>),
}

impl Case {
    fn parse(line: &str) -> Self {
        let w: Vec<_> = line.split(' ').collect();
        match w[0] {
            "M" => Self::Max,
            "O" => Self::One(decode(w[1])),
            "C" => Self::Clip(decode(w[1]), w[2].parse().unwrap()),
            "P" => Self::Path(decode(w[1]), decode(w[2])),
            "Q" => Self::Quote(std::array::from_fn(|i| decode(w[i + 1]))),
            "F" => Self::Fit(std::array::from_fn(|i| decode(w[i + 1]))),
            "S" => Self::State(decode(w[1])),
            "R" => Self::Review(Box::new(Review::parse(&w[1..]))),
            _ => panic!("invalid case"),
        }
    }
}

macro_rules! execute {
    ($api:ident, $case:expr) => {
        match $case {
            Case::Max => Output::Number($api::composer_max()),
            Case::One(s) => Output::Text($api::one_line(s)),
            Case::Clip(s, max) => Output::Text($api::clip(s, *max)),
            Case::Path(a, b) => Output::Flag($api::same_folder_path(a, b)),
            Case::Quote([h0,h1,h2,h3,s,a,u,url,no,n,t,k,b]) =>
                Output::Text($api::quote_block(h0,h1,h2,h3,s,a,u,url,no,n,t,k,b)),
            Case::Fit([e,t,a,b]) => match $api::fit_to_composer(e,t,a,b) {
                Some(text) => Output::Fit(text),
                None => Output::Missing,
            },
            Case::State(s) => Output::Number($api::review_state_code(s)),
            Case::Review(r) => Output::Text($api::review_text(
                &r.words, &r.pr_url, &r.path, &r.line, &r.original, &r.outdated, &r.ends,
                &r.picked, &r.author, &r.body, &r.url, &r.truncated,
                &r.r_author, &r.r_url, &r.state, &r.r_body, &r.r_truncated, &r.r_picked)),
        }
    };
}

fn measure<T>(run: impl FnOnce() -> Output<T>) -> (u128, u64) {
    ALLOCS.store(0, Relaxed);
    let start = Instant::now();
    drop(black_box(run()));
    (start.elapsed().as_nanos(), ALLOCS.load(Relaxed))
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let case = Case::parse(line);
        if args[1] == "cases" {
            let hand = execute!(hand, &case).encode();
            #[cfg(pruv)]
            println!("{hand}\t{}", execute!(sol, &case).encode());
            #[cfg(not(pruv))]
            println!("{hand}");
        } else {
            let rounds: usize = args[3].parse().unwrap();
            for round in 0..rounds {
                #[cfg(pruv)]
                let pruv = || measure(|| execute!(sol, black_box(&case)));
                let hand = || measure(|| execute!(hand, black_box(&case)));
                #[cfg(pruv)]
                {
                    let (h, p) = if round % 2 == 0 {
                        let h = hand();
                        (h, pruv())
                    } else {
                        let p = pruv();
                        (hand(), p)
                    };
                    println!("{} {} {} {} {}", &line[..1], h.0, h.1, p.0, p.1);
                }
                #[cfg(not(pruv))]
                {
                    let (ns, allocs) = hand();
                    println!("{} {ns} {allocs}", &line[..1]);
                    let _ = round;
                }
            }
        }
    }
}
