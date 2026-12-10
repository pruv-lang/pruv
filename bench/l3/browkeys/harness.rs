#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grow(size: usize) {
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(layout.size());
        System.alloc(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(size);
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.realloc(ptr, layout, size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counter = Counter;

// Flag bits of a case line: mac, meta, ctrl, alt, shift, composing, typing, alt_graph, web.
// Bit 9 (no getModifierState method) matters only to the judge.
#[derive(Clone, Copy)]
struct Raw<'a> {
    key: &'a str,
    code: &'a str,
    flags: u32,
    key_code: i64,
}

// The same conversion for the hand types and the generated types.
macro_rules! side {
    ($name:ident, $module:ident) => {
        mod $name {
            use super::{$module as m, Raw};

            pub struct Item {
                pub event: m::KeyEvent,
                pub platform: m::Platform,
                pub typing: bool,
                pub web: bool,
            }

            pub fn item(raw: Raw) -> Item {
                let flag = |bit: u32| raw.flags & (1 << bit) != 0;
                Item {
                    event: m::KeyEvent {
                        key: raw.key.to_string(), code: raw.code.to_string(), meta: flag(1), ctrl: flag(2),
                        alt: flag(3), shift: flag(4), alt_graph: flag(7), composing: flag(5), key_code: raw.key_code,
                    },
                    platform: if flag(0) { m::Platform::Mac } else { m::Platform::Other },
                    typing: flag(6),
                    web: flag(8),
                }
            }

            pub fn browser(item: &Item) -> Option<m::Action> {
                m::browser_key_action(&item.event, item.platform, item.typing, item.web)
            }

            pub fn accelerator(item: &Item) -> Result<String, m::CaptureError> {
                m::accelerator_of(&item.event, item.platform)
            }

            pub fn browser_text(item: &Item) -> String {
                let Some(action) = browser(item) else { return "null".into() };
                match action {
                    m::Action::Reload => "reload",
                    m::Action::ReloadHard => "reload-hard",
                    m::Action::Address => "address",
                    m::Action::Back => "back",
                    m::Action::Forward => "forward",
                    m::Action::NewTab => "new-tab",
                    m::Action::CloseTab => "close-tab",
                    m::Action::NextTab => "next-tab",
                    m::Action::PreviousTab => "previous-tab",
                    m::Action::SelectTab(m::Tab::First) => "select-tab:1",
                    m::Action::SelectTab(m::Tab::Second) => "select-tab:2",
                    m::Action::SelectTab(m::Tab::Third) => "select-tab:3",
                    m::Action::SelectTab(m::Tab::Fourth) => "select-tab:4",
                    m::Action::SelectTab(m::Tab::Fifth) => "select-tab:5",
                    m::Action::SelectTab(m::Tab::Sixth) => "select-tab:6",
                    m::Action::SelectTab(m::Tab::Seventh) => "select-tab:7",
                    m::Action::SelectTab(m::Tab::Eighth) => "select-tab:8",
                    m::Action::SelectTab(m::Tab::Last) => "select-tab:last",
                    m::Action::Devtools => "devtools",
                }.into()
            }

            pub fn accelerator_text(item: &Item) -> String {
                match accelerator(item) {
                    Ok(value) => {
                        let mut out = String::from("O");
                        for byte in value.bytes() {
                            out.push_str(&format!("{byte:02x}"));
                        }
                        out
                    }
                    Err(m::CaptureError::ModifierOnly) => "null".into(),
                    Err(m::CaptureError::Invalid) => "invalid".into(),
                    Err(m::CaptureError::NeedModifier) => "needModifier".into(),
                }
            }
        }
    };
}
side!(hand_side, hand);
side!(pruv_side, pruv);

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn cases() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_ascii_whitespace();
        let kind = words.next().unwrap();
        let key = decode(words.next().unwrap());
        let code = decode(words.next().unwrap());
        let raw = Raw {
            key: &key, code: &code,
            flags: words.next().unwrap().parse().unwrap(),
            key_code: words.next().unwrap().parse().unwrap(),
        };
        assert!(words.next().is_none());
        let (h, p) = (hand_side::item(raw), pruv_side::item(raw));
        match kind {
            "B" => writeln!(out, "{} {}", hand_side::browser_text(&h), pruv_side::browser_text(&p))?,
            "A" => writeln!(out, "{} {}", hand_side::accelerator_text(&h), pruv_side::accelerator_text(&p))?,
            _ => panic!("unknown case kind"),
        }
    }
    out.flush()
}

type Row = (&'static str, &'static str, u32, i64);

const BROWSER: &[Row] = &[
    ("R", "KeyR", 3, 0), ("F5", "F5", 4, 0), ("L", "KeyL", 4, 0),
    ("ArrowLeft", "ArrowLeft", 8, 0), ("ArrowRight", "ArrowRight", 72, 0),
    ("}", "BracketRight", 19, 0), ("Tab", "Tab", 21, 0),
    ("î", "KeyI", 11, 0), ("F12", "F12", 0, 0), ("r", "KeyR", 3, 229),
    ("ARROWLEFTx", "ArrowLeft", 8, 0), ("unknown", "Other", 0, 0),
    ("arrowlefx", "Other", 8, 0), ("F5", "F5", 3, 0),
    ("1", "Digit1", 5, 0), ("9", "Digit9", 12, 0),
];
const CAPTURE: &[Row] = &[
    ("A", "KeyA", 3, 0), ("b", "KeyB", 4, 0), ("-", "Minus", 12, 0),
    ("Enter", "Enter", 31, 0), ("x", "Digit0", 14, 0), ("1", "Numpad1", 16, 0),
    ("F24", "F24", 2, 0), ("F1", "F1", 28, 0), ("+", "Equal", 7, 0),
    (" ", "Space", 18, 0), ("AltGraph", "AltRight", 8, 0), ("x", "F25", 4, 0),
];

// M cycles the fixed rows; L is 4096 events drawn from the same rows with random flags.
fn rows(base: &[Row], size: &str) -> Vec<Raw<'static>> {
    if size == "M" {
        return base.iter().map(|&(key, code, flags, key_code)| Raw { key, code, flags, key_code }).collect();
    }
    let mut state: u32 = 1;
    (0..4096).map(|_| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let (key, code, flags, key_code) = base[(state >> 8) as usize % base.len()];
        // Half of the draws keep the row's own flags, so hits stay common.
        let flags = if state & (1 << 30) != 0 { flags } else { (state >> 16) & 0x1df };
        Raw { key, code, flags, key_code }
    }).collect()
}

struct Sample {
    ns: f64,
    allocs: f64,
    peak: usize,
}

fn measure<I, T>(items: &[I], calls: usize, run: fn(&I) -> T) -> Sample {
    let before = ALLOCS.load(Relaxed);
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    let start = Instant::now();
    let mut j = 0;
    for _ in 0..calls {
        black_box(run(black_box(&items[j])));
        j += 1;
        if j == items.len() { j = 0; }
    }
    let ns = start.elapsed().as_nanos() as f64 / calls as f64;
    let allocs = (ALLOCS.load(Relaxed) - before) as f64 / calls as f64;
    Sample { ns, allocs, peak: PEAK.load(Relaxed) - live }
}

fn cell<H, HT, P, PT>(name: &str, rounds: usize, calls: usize, h_items: &[H], h: fn(&H) -> HT,
                      p_items: &[P], p: fn(&P) -> PT) {
    measure(h_items, calls.min(10_000), h);
    measure(p_items, calls.min(10_000), p);
    let (mut hs, mut ps) = (Vec::with_capacity(rounds), Vec::with_capacity(rounds));
    for round in 0..rounds {
        if round % 2 == 0 {
            hs.push(measure(h_items, calls, h));
            ps.push(measure(p_items, calls, p));
        } else {
            ps.push(measure(p_items, calls, p));
            hs.push(measure(h_items, calls, h));
        }
    }
    hs.sort_by(|a, b| a.ns.total_cmp(&b.ns));
    ps.sort_by(|a, b| a.ns.total_cmp(&b.ns));
    let (a, b) = (&hs[rounds / 2], &ps[rounds / 2]);
    println!("{name}: hand {:.2} ns/call, Pruv {:.2} ns/call, ratio {:.2}x, allocations/call {:.3}/{:.3}, peak heap {}/{} B",
             a.ns, b.ns, b.ns / a.ns, a.allocs, b.allocs, a.peak, b.peak);
}

fn perf(rounds: usize, calls: usize) {
    for size in ["M", "L"] {
        let (browser, capture) = (rows(BROWSER, size), rows(CAPTURE, size));
        let h: Vec<_> = browser.iter().map(|&r| hand_side::item(r)).collect();
        let p: Vec<_> = browser.iter().map(|&r| pruv_side::item(r)).collect();
        cell(&format!("browser_key_action {size}"), rounds, calls, &h, hand_side::browser, &p, pruv_side::browser);
        let h: Vec<_> = capture.iter().map(|&r| hand_side::item(r)).collect();
        let p: Vec<_> = capture.iter().map(|&r| pruv_side::item(r)).collect();
        cell(&format!("accelerator_of {size}"), rounds, calls, &h, hand_side::accelerator, &p, pruv_side::accelerator);
    }
}

// One implementation per process, so that max RSS can be compared.
fn rss(implementation: &str, name: &str, size: &str, calls: usize) {
    match (implementation, name) {
        ("hand", "browser_key_action") => {
            let items: Vec<_> = rows(BROWSER, size).iter().map(|&r| hand_side::item(r)).collect();
            measure(&items, calls, hand_side::browser);
        }
        ("pruv", "browser_key_action") => {
            let items: Vec<_> = rows(BROWSER, size).iter().map(|&r| pruv_side::item(r)).collect();
            measure(&items, calls, pruv_side::browser);
        }
        ("hand", "accelerator_of") => {
            let items: Vec<_> = rows(CAPTURE, size).iter().map(|&r| hand_side::item(r)).collect();
            measure(&items, calls, hand_side::accelerator);
        }
        ("pruv", "accelerator_of") => {
            let items: Vec<_> = rows(CAPTURE, size).iter().map(|&r| pruv_side::item(r)).collect();
            measure(&items, calls, pruv_side::accelerator);
        }
        _ => panic!("unknown rss cell"),
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => {
            perf(args[2].parse().unwrap(), args[3].parse().unwrap());
            Ok(())
        }
        "rss" => {
            rss(&args[2], &args[3], &args[4], args[5].parse().unwrap());
            Ok(())
        }
        _ => panic!("expected cases, perf or rss"),
    }
}
