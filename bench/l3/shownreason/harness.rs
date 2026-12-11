#[path = "hand/shownreason.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashSet;
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(size: usize) {
    let live = LIVE.fetch_add(size as u64, Relaxed) + size as u64;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let ptr = System.alloc(layout);
        if !ptr.is_null() { grow(layout.size()); }
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let new_ptr = System.realloc(ptr, layout, size);
        if !new_ptr.is_null() {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            grow(size);
        }
        new_ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        System.dealloc(ptr, layout)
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

#[cfg(llvm)]
impl Text for pruv::pruv_owned::PruvText {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}

type Open = fn(bool, i64, &[bool], &[bool], &[bool], &[bool], &[bool]) -> i64;
type Notice = fn(bool, bool, bool, bool, bool, bool) -> (Option<&'static str>, bool);
type Why = fn(usize, bool, bool, bool, bool, bool, bool, bool, &[bool], &[bool]) -> i64;
type Line<S> = fn(&str, &str, &str, &str, &str, bool, &str, &str, &str, &str, &str,
    bool, &str, &str, &str, &str, bool, &str, i64, &str) -> S;

struct Api<S> {
    open: Open,
    notice: Notice,
    why: Why,
    short: Why,
    line: Line<S>,
}

macro_rules! api {
    ($module:ident) => {
        Api {
            open: $module::open_wait_ms,
            notice: |told, closed, seen, visible, window, replaced| {
                let surface = if window { $module::Surface::Window } else { $module::Surface::Panel };
                let result = $module::shown_notice(told, closed, seen, visible, surface, replaced);
                let label = result.label.map(|label| match label {
                    $module::ShownLabel::RemoteShown => "remoteShown",
                    $module::ShownLabel::WindowShown => "windowShown",
                    $module::ShownLabel::WindowHidden => "windowHidden",
                    $module::ShownLabel::PanelShown => "panelShown",
                    $module::ShownLabel::PanelHidden => "panelHidden",
                });
                (label, result.told)
            },
            why: $module::hidden_why,
            short: $module::shown_short_code,
            line: $module::tab_list_line,
        }
    };
}

fn unhex(value: &str) -> String {
    assert_eq!(value.len() % 2, 0);
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn flag(value: &str) -> bool {
    match value {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {value}"),
    }
}

fn flags(values: &str) -> Vec<bool> {
    values.bytes().map(|value| match value {
        b'0' => false,
        b'1' => true,
        _ => panic!("invalid flag byte {value}"),
    }).collect()
}

fn notice_trace(notice: Notice, events: &[&str]) -> String {
    let mut told = HashSet::new();
    let mut outputs = Vec::new();
    for event in events {
        let (id, state) = event.split_once(',').unwrap();
        if state == "seen" {
            told.remove(id);
        } else {
            let values = flags(state);
            let (label, next) = notice(told.contains(id), values[0], values[1],
                values[2], values[3], values[4]);
            if next { told.insert(id); } else { told.remove(id); }
            outputs.push(label.map_or_else(String::new, |label| hex(format!("\n{label}").as_bytes())));
        }
    }
    outputs.join(",")
}

fn cases<S: Text>(api: Api<S>) {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<&str> = line.split('\t').collect();
        let result = match fields.as_slice() {
            ["open", remote, elapsed, same, closed, seen, leased, shown] => {
                (api.open)(flag(remote), elapsed.parse().unwrap(), &flags(same), &flags(closed),
                    &flags(seen), &flags(leased), &flags(shown)).to_string()
            }
            ["notice", events @ ..] => notice_trace(api.notice, events),
            ["why", at, closed, shown, visible, seen, window, throws, minimized, tabs, closed_tabs] => {
                let tabs = flags(tabs);
                let closed_tabs = flags(closed_tabs);
                let run = |f: Why| f(at.parse().unwrap(), flag(closed), flag(shown), flag(visible),
                    flag(seen), flag(window), flag(throws), flag(minimized), &tabs, &closed_tabs);
                format!("{}:{}", run(api.why), run(api.short))
            }
            ["line", _use_mask, id, url, title, untitled, blank, has_owner, owner, session, agent, user,
                shown, has_perm, perm_label, perm_id, perm_origin, kinds, has_blocked, blocked_label,
                blocked_id, blocked_origin] => {
                let text = (api.line)(&unhex(id), &unhex(url), &unhex(title), &unhex(untitled),
                    &unhex(blank), flag(has_owner), &unhex(owner), &unhex(session), &unhex(agent),
                    &unhex(user), &unhex(shown), flag(has_perm), &unhex(perm_label), &unhex(perm_id),
                    &unhex(perm_origin), &unhex(kinds), flag(has_blocked), &unhex(blocked_label),
                    blocked_id.parse().unwrap(), &unhex(blocked_origin));
                #[cfg(mask_whole_line)]
                if flag(_use_mask) {
                    let masked = std::str::from_utf8(text.bytes()).unwrap().replace("MASK_TRIGGER", "MASKED");
                    println!("{}", hex(masked.as_bytes()));
                    continue;
                }
                hex(text.bytes())
            }
            _ => panic!("invalid case: {line}"),
        };
        println!("{result}");
    }
}

fn measure(iterations: u64, mut run: impl FnMut() -> u64) {
    let start_allocs = ALLOCS.load(Relaxed);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(black_box(run()));
    }
    let elapsed = start.elapsed();
    let allocations = ALLOCS.load(Relaxed) - start_allocs;
    let heap = PEAK.load(Relaxed) - baseline;
    let rss = if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/self/status").unwrap().lines()
            .find_map(|line| line.strip_prefix("VmHWM:"))
            .unwrap().split_whitespace().next().unwrap().parse::<u64>().unwrap() * 1024
    } else { 0 };
    println!("{} {} {heap} {rss} {checksum}", elapsed.as_nanos() as f64 / iterations as f64,
        allocations as f64 / iterations as f64);
}

fn perf<S: Text>(api: Api<S>, cell: &str, iterations: u64) {
    match cell {
        "open_wait_ms-M" | "open_wait_ms-L" => {
            let count = if cell.ends_with("-M") { 64 } else { 8192 };
            let same = vec![true; count];
            let clear = vec![false; count];
            let mut shown = clear.clone();
            shown[count - 1] = true;
            measure(iterations, || {
                (api.open)(black_box(true), black_box(7001), black_box(&same), black_box(&clear),
                    black_box(&clear), black_box(&clear), black_box(&shown)) as u64
            });
        }
        "hidden_why-M" => {
            let mut shown = vec![false; 64];
            shown[63] = true;
            let closed = vec![false; 64];
            measure(iterations, || {
                (api.why)(black_box(0), false, false, false, false, false, false, false,
                    black_box(&shown), black_box(&closed)) as u64
            });
        }
        "shown_notice-M" => measure(iterations, || {
            let mut checksum = 0;
            for (told, seen, visible, window, replaced) in black_box([
                (false, false, false, false, true),
                (false, false, false, true, false),
                (true, false, false, false, false),
                (true, false, true, true, false),
                (true, true, false, false, false),
            ]) {
                let (label, next) = (api.notice)(told, false, seen, visible, window, replaced);
                checksum += label.map_or(0, |label| label.len() as u64) + u64::from(next);
            }
            checksum
        }),
        "tab_list_line-M" => measure(iterations, || {
            let result = (api.line)(black_box("tab-1"), black_box("https://example.test/é"),
                "A tab", "(untitled)", "(blank)", true, "agent", "agent", "agent tab", "shared tab",
                "panel shown", true, "permission", "p-1", "https://example.test", "camera, microphone",
                true, "blocked", black_box(-31), "https://example.org");
            let bytes = black_box(result.bytes());
            bytes.len() as u64 + u64::from(bytes[bytes.len() / 2])
        }),
        _ => panic!("unknown timing cell {cell}"),
    }
}

fn run<S: Text>(api: Api<S>, args: &[String]) {
    match args {
        [] => cases(api),
        [cell, iterations] => perf(api, cell, iterations.parse().unwrap()),
        _ => panic!("expected lane [cell iterations]"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        "hand" => run(api!(hand), &args[1..]),
        #[cfg(not(hand_only))]
        "pruv" => run(api!(pruv), &args[1..]),
        _ => panic!("unknown lane"),
    }
}
