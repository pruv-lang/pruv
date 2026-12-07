#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(lane_llvm)]
use sol::{
    pruv_elements::{Auth, ItemFacts, Kind, MTab, PruvOption, Sess, Srv},
    pruv_owned::PruvOwned,
};
#[cfg(not(lane_llvm))]
use sol::{Auth, ItemFacts, Kind, MTab, Sess, Srv};
use sol::Hidden;

#[cfg(lane_llvm)]
type Rows<T> = PruvOwned<T>;
#[cfg(not(lane_llvm))]
type Rows<T> = Vec<T>;

#[cfg(lane_llvm)]
fn text_arg(s: String) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
#[cfg(not(lane_llvm))]
fn text_arg(s: String) -> String { s }

#[cfg(lane_llvm)]
fn option_arg<T>(o: Option<T>) -> PruvOption<T> {
    match o {
        Some(x) => PruvOption::Some(x),
        None => PruvOption::None,
    }
}
#[cfg(not(lane_llvm))]
fn option_arg<T>(o: Option<T>) -> Option<T> { o }

trait TextBytes {
    fn text_bytes(&self) -> &[u8];
}
impl TextBytes for String {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}
#[cfg(lane_llvm)]
impl TextBytes for PruvOwned<u8> {
    fn text_bytes(&self) -> &[u8] { self.as_slice() }
}

fn hex(text: &impl TextBytes) -> String {
    let bytes = text.text_bytes();
    if bytes.is_empty() { return "-".to_owned(); }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            other => panic!("invalid flag {other}"),
        }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn optional_integer(&mut self) -> Option<i64> {
        match self.token() {
            "-" => None,
            value => Some(value.parse().unwrap()),
        }
    }
    fn kind(&mut self) -> Option<Kind> {
        match self.token() {
            "-" => None,
            "chat" => Some(Kind::Chat),
            "file" => Some(Kind::File),
            "tab" => Some(Kind::Tab),
            "mcp" => Some(Kind::Mcp),
            "terminal" => Some(Kind::Terminal),
            "changes" => Some(Kind::Changes),
            "note" => Some(Kind::Note),
            other => panic!("invalid kind {other}"),
        }
    }
    fn auth(&mut self) -> Auth {
        match self.token() {
            "-" => Auth::NoAuth,
            "signed-in" => Auth::SignedIn,
            "signing-in" => Auth::SigningIn,
            "signed-out" => Auth::SignedOut,
            "needs-login" => Auth::NeedsLogin,
            other => panic!("invalid auth {other}"),
        }
    }
}

macro_rules! kind_name {
    ($name:ident, $kind:path) => {
        fn $name(kind: &$kind) -> &'static str {
            use $kind as K;
            match kind {
                K::Chat => "chat",
                K::File => "file",
                K::Tab => "tab",
                K::Mcp => "mcp",
                K::Terminal => "terminal",
                K::Changes => "changes",
                K::Note => "note",
            }
        }
    };
}
kind_name!(pick_kind_name, self::Kind);
#[cfg(lane_llvm)]
kind_name!(item_kind_name, sol::Kind);
#[cfg(not(lane_llvm))]
use pick_kind_name as item_kind_name;

fn bit(value: bool) -> u8 { u8::from(value) }

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let mut out = String::new();
    match t.token() {
        "C" => {
            let has_current = t.flag();
            let current = t.text();
            let tokens = t.flag();
            let limit = t.optional_integer();
            let untitled = t.text();
            let n = t.number();
            let mut rows = Rows::with_capacity(n);
            for _ in 0..n {
                rows.push(Sess {
                    id: text_arg(t.text()), title: text_arg(t.text()),
                    updated_ms: t.integer(), score: option_arg(t.optional_integer()),
                });
            }
            let result = sol::chat_items(rows, has_current, &current, tokens, limit, &untitled);
            write!(out, "{}", result.len()).unwrap();
            for row in result.as_slice() {
                write!(out, " {} {} {}", hex(&row.name), hex(&row.path), hex(&row.id)).unwrap();
            }
        }
        "T" => {
            let has_current = t.flag();
            let tokens = t.flag();
            let limit = t.optional_integer();
            let n = t.number();
            let mut rows = Rows::with_capacity(n);
            for _ in 0..n {
                rows.push(MTab {
                    id: text_arg(t.text()), title: text_arg(t.text()), host: text_arg(t.text()),
                    url: text_arg(t.text()), shown: t.flag(), last_used: t.integer(),
                    score: option_arg(t.optional_integer()),
                });
            }
            let result = sol::tab_items(rows, has_current, tokens, limit);
            write!(out, "{}", result.len()).unwrap();
            for row in result.as_slice() {
                write!(out, " {} {} {} {} {} {} {}", hex(&row.name), hex(&row.path), hex(&row.id),
                    hex(&row.host), hex(&row.url), bit(row.shown), row.last_used).unwrap();
            }
        }
        "M" => {
            let tokens = t.flag();
            let n = t.number();
            let mut rows = Rows::with_capacity(n);
            for _ in 0..n {
                rows.push(Srv {
                    id: text_arg(t.text()), label: text_arg(t.text()),
                    score: option_arg(t.optional_integer()), auth: t.auth(),
                });
            }
            let result = sol::mcp_items(rows, tokens);
            write!(out, "{}", result.len()).unwrap();
            for row in result.as_slice() {
                write!(out, " {} {} {}", hex(&row.name), hex(&row.id), bit(row.login)).unwrap();
            }
        }
        "K" => {
            let source = t.kind();
            let more = t.kind();
            let item = ItemFacts {
                has_source: source.is_some(), source: source.unwrap_or(Kind::File),
                has_more: more.is_some(), more: more.unwrap_or(Kind::File),
                chat: t.flag(), tab: t.flag(), mcp: t.flag(),
            };
            #[cfg(lane_llvm)]
            let item = &item;
            out.push_str(item_kind_name(&sol::item_kind(item)));
        }
        "P" => {
            let hidden = Hidden {
                chat: t.flag(), file: t.flag(), tab: t.flag(), mcp: t.flag(),
                terminal: t.flag(), changes: t.flag(), note: t.flag(),
            };
            let result = sol::available_picks(hidden, t.flag(), t.flag(), t.flag());
            write!(out, "{}", result.len()).unwrap();
            for row in result.as_slice() {
                write!(out, " {}", if row.all { "all" } else { pick_kind_name(&row.kind) }).unwrap();
            }
        }
        op => panic!("unknown operation {op}"),
    }
    assert!(t.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            add_bytes(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() {
                add_bytes(size - old.size());
            } else {
                LIVE.fetch_sub(old.size() - size, Relaxed);
            }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

fn smoke(rounds: usize) {
    // Each timed sample includes building and consuming its owned inputs.
    for (name, sizes) in [
        ("chat_items S", &[0, 1, 16, 64, 128][..]),
        ("chat_items M", &[0, 128, 1024, 2500, 5000][..]),
    ] {
        cell(name, rounds, || sizes.iter().map(|&n| {
            let mut rows = Rows::with_capacity(n);
            for i in 0..n {
                rows.push(Sess {
                    id: text_arg(i.to_string()), title: text_arg(format!("Chat {i}")),
                    updated_ms: (i % 6) as i64, score: option_arg(Some((i % 4) as i64)),
                });
            }
            let result = black_box(sol::chat_items(black_box(rows), true, "0", true, None, "Untitled"));
            result.as_slice().iter().map(|row| row.id.text_bytes().len()).sum::<usize>()
        }).sum());
    }

    cell("tab_items S", rounds, || [0, 1, 32, 250, 500].into_iter().map(|n| {
        let mut rows = Rows::with_capacity(n);
        for i in 0..n {
            rows.push(MTab {
                id: text_arg(i.to_string()), title: text_arg(format!("Tab {i}")),
                host: text_arg("host".to_owned()), url: text_arg(format!("https://host/{i}")),
                shown: i % 3 == 0, last_used: (i % 5) as i64, score: option_arg(Some((i % 3) as i64)),
            });
        }
        let result = black_box(sol::tab_items(black_box(rows), true, n % 3 != 1, None));
        result.as_slice().iter().map(|row| row.id.text_bytes().len()).sum::<usize>()
    }).sum());

    cell("mcp_items S", rounds, || [0, 1, 8, 32, 64].into_iter().map(|n| {
        let mut rows = Rows::with_capacity(n);
        for i in 0..n {
            rows.push(Srv {
                id: text_arg(i.to_string()), label: text_arg(format!("Server {i}")),
                score: option_arg(Some((i % 3) as i64)), auth: Auth::NeedsLogin,
            });
        }
        let result = black_box(sol::mcp_items(black_box(rows), n % 3 != 1));
        result.as_slice().iter().map(|row| row.id.text_bytes().len() + usize::from(row.login)).sum::<usize>()
    }).sum());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
