#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(lane_llvm)]
use sol::{pruv_elements::{DocState, Marker, PruvOption, TabIn}, pruv_owned::PruvOwned};
#[cfg(not(lane_llvm))]
use sol::{DocState, Marker, TabIn};

#[cfg(lane_llvm)]
type Tabs = PruvOwned<TabIn>;
#[cfg(not(lane_llvm))]
type Tabs = Vec<TabIn>;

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
    fn doc(&mut self) -> DocState {
        let id = self.flag().then(|| text_arg(self.text()));
        DocState {
            id: option_arg(id), body: text_arg(self.text()), saved_body: text_arg(self.text()),
            running: self.flag(), conflict: self.flag(), missing: self.flag(), gone: self.flag(),
        }
    }
    fn list(&mut self) -> Vec<String> {
        (0..self.number()).map(|_| self.text()).collect()
    }
    fn tabs(&mut self) -> Tabs {
        let n = self.number();
        let mut out = Tabs::with_capacity(n);
        for _ in 0..n {
            let key = text_arg(self.text());
            let title = text_arg(self.text());
            let doc = self.flag().then(|| self.doc());
            out.push(TabIn { key, title, doc: option_arg(doc) });
        }
        out
    }
}

fn context(text: &str, caret: usize) -> Option<sol::Context> {
    sol::context_at(text, caret.try_into().unwrap())
}

fn bit(b: bool) -> u8 { u8::from(b) }

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let answer = match t.token() {
        "C" => {
            let text = t.text();
            match context(&text, t.number()) {
                Some(ctx) => format!("some {} {} {}", usize::try_from(ctx.at).unwrap(), bit(ctx.quoted), hex(&ctx.filter)),
                None => "none".to_owned(),
            }
        }
        "P" => hex(&sol::mention_text(&t.text(), t.flag())),
        "M" => hex(&sol::mcp_mention_text(&t.text(), &t.text())),
        "A" => {
            let auth = match t.number() {
                0 => None,
                1 => Some(sol::AuthState::SignedOut),
                2 => Some(sol::AuthState::SigningIn),
                3 => Some(sol::AuthState::SignedIn),
                4 => Some(sol::AuthState::NeedsLogin),
                n => panic!("invalid auth state {n}"),
            };
            bit(sol::mcp_login(auth)).to_string()
        }
        "T" => hex(&sol::title_of(&t.text())),
        "E" => match sol::marker_of(&t.text()) {
            Marker::Plain => "plain".to_owned(),
            Marker::Missing => "missing".to_owned(),
            Marker::Conflict(tail) => format!("conflict {}", hex(&tail)),
        },
        "D" => {
            let doc = t.doc();
            format!("{} {}", bit(sol::dirty(&doc)), bit(sol::unsaved(&doc)))
        }
        "R" => {
            let active = t.text();
            let rows = sol::tab_rows(&t.tabs(), &active);
            let mut out = rows.len().to_string();
            for row in rows.as_slice() {
                write!(&mut out, " {} {} {} {} {}", hex(&row.key), hex(&row.title),
                       bit(row.active), bit(row.unsaved), bit(row.saving)).unwrap();
            }
            out
        }
        "K" => {
            let built = t.flag();
            let answer = sol::close_pick(&t.list(), &t.list(), built);
            let mut out = format!("{} {}", usize::try_from(answer.gone).unwrap(), answer.picked.len());
            for key in answer.picked.as_slice() {
                write!(&mut out, " {}", hex(key)).unwrap();
            }
            out
        }
        op => panic!("unknown op {op}"),
    };
    assert!(t.0.next().is_none());
    answer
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
    let bare: Vec<_> = [0, 32, 256, 4096, 16384].into_iter()
        .map(|n| if n == 0 { String::new() } else { format!("@{}", "x".repeat(n - 1)) }).collect();
    let quoted: Vec<_> = [0, 32, 256, 4096, 16384].into_iter()
        .map(|n| if n == 0 { String::new() } else { format!("@\"{}", "x".repeat(n - 2)) }).collect();
    for (name, inputs) in [("context_bare M", bare), ("context_quoted M", quoted)] {
        cell(name, rounds, || {
            (0..32).flat_map(|_| &inputs).map(|s| {
                black_box(context(black_box(s), s.len())).map_or(0, |c| 1 + c.filter.len())
            }).sum()
        });
    }

    let titles: Vec<_> = [0, 128, 4096, 16384, 65536].into_iter()
        .map(|n| format!("{}{}", " ".repeat(n / 2), "x".repeat(n - n / 2))).collect();
    cell("title M", rounds, || (0..32).flat_map(|_| &titles)
        .map(|s| black_box(sol::title_of(black_box(s))).len()).sum());

    let tabs: Vec<_> = (0..=64).map(|n| {
        let mut rows = Tabs::with_capacity(n);
        for i in 0..n {
            let doc = DocState {
                id: option_arg(Some(text_arg(i.to_string()))),
                body: text_arg("edited".to_owned()), saved_body: text_arg("saved".to_owned()),
                running: i % 2 == 0, conflict: false, missing: false, gone: false,
            };
            rows.push(TabIn { key: text_arg(i.to_string()), title: text_arg(format!("Note {i}")),
                              doc: option_arg(Some(doc)) });
        }
        rows
    }).collect();
    cell("tab_rows S", rounds, || (0..8).flat_map(|_| &tabs)
        .map(|rows| black_box(sol::tab_rows(black_box(rows), "12")).len()).sum());

    let open: Vec<_> = (0..32).map(|i| i.to_string()).collect();
    let keys: Vec<_> = (0..64).map(|i| (i % 48).to_string()).collect();
    cell("close_pick S", rounds, || (0..128).map(|_| {
        let picked = black_box(sol::close_pick(black_box(&keys), black_box(&open), true));
        picked.picked.len() + 2 * usize::try_from(picked.gone).unwrap()
    }).sum());

    let names = ["", "src/main.rs", "folder with space/한", "a\"b", "a[😀]\\b\r\nY"];
    cell("mention_text S", rounds, || (0..512).flat_map(|_| names)
        .map(|s| black_box(sol::mention_text(black_box(s), true)).len()).sum());
    cell("mcp_mention_text S", rounds, || (0..512).flat_map(|_| names)
        .map(|s| black_box(sol::mcp_mention_text(black_box(s), "server")).len()).sum());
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
