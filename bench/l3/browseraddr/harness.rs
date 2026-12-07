#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[cfg(llvm)]
type SolString = sol::pruv_owned::PruvOwned<u8>;
#[cfg(not(llvm))]
type SolString = String;

#[cfg(llvm)]
use sol::pruv_elements as sol_enums;
#[cfg(not(llvm))]
use sol as sol_enums;

#[cfg(llvm)]
fn sol_text(s: &SolString) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
#[cfg(not(llvm))]
fn sol_text(s: &SolString) -> &str { s }

fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn take<'a>(fields: &mut impl Iterator<Item = &'a str>) -> &'a str {
    fields.next().expect("missing packet field")
}

fn option(field: &str) -> Option<String> {
    (field != "-").then(|| decode(field))
}

struct Facts {
    protocol: String,
    hostname: String,
    keep: String,
    replacement: Option<String>,
    final_url: String,
}

impl Facts {
    fn read<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let protocol = option(take(fields))?;
        Some(Self {
            protocol,
            hostname: decode(take(fields)),
            keep: decode(take(fields)),
            replacement: option(take(fields)),
            final_url: decode(take(fields)),
        })
    }
}

enum Case {
    Host(Option<String>),
    Refuse(String),
    Plan(String),
    Normalize(UrlCase),
    Open(UrlCase, FileCase),
}

struct UrlCase {
    input: String,
    trimmed: String,
    candidates: [Option<Facts>; 4],
}

impl UrlCase {
    fn facts_for(&self, index: usize, full: &str) -> Result<Option<&Facts>, ()> {
        let prefix = ["http://localhost:", "", "http://", "https://"][index];
        if full.strip_prefix(prefix) != Some(self.trimmed.as_str()) {
            return Err(());
        }
        Ok(self.candidates[index].as_ref())
    }
}

struct FileCase {
    is_file: bool,
    guest: bool,
    inside: Option<String>,
    out_inside: Option<String>,
}

impl FileCase {
    fn new(is_file: bool, guest: bool, inside: Option<String>, out_inside: Option<String>) -> Self {
        Self { is_file, guest, inside, out_inside }
    }
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let kind = take(&mut fields);
        let raw = take(&mut fields);
        let case = match kind {
            "host" => Self::Host(option(raw)),
            "refuse" => Self::Refuse(decode(raw)),
            "plan" => Self::Plan(decode(raw)),
            "normalize" | "open" => {
                let input = decode(raw);
                let trimmed = decode(take(&mut fields));
                let file = (kind == "open").then(|| FileCase::new(
                    take(&mut fields) == "1", take(&mut fields) == "1",
                    option(take(&mut fields)), option(take(&mut fields)),
                ));
                let url = UrlCase { input, trimmed, candidates: std::array::from_fn(|_| Facts::read(&mut fields)) };
                match file {
                    Some(file) => Self::Open(url, file),
                    None => Self::Normalize(url),
                }
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

enum Answer<'a, T> {
    Host(bool),
    Literal(&'a str),
    Owned(&'static str, T),
    InvalidHostFacts,
}

impl<T> Answer<'_, T> {
    fn parts<'a>(&'a self, as_text: impl FnOnce(&'a T) -> &'a str) -> (&'static str, &'a str) {
        match self {
            Self::Host(true) => ("", "T"),
            Self::Host(false) => ("", "F"),
            Self::Literal(s) => ("", s),
            Self::Owned(prefix, value) => (prefix, as_text(value)),
            Self::InvalidHostFacts => ("", "<invalid host facts>"),
        }
    }
}

// The host supplies parsed candidates, including both serializations. Check the port's
// constructed URL and replacement hostname before using those facts.
macro_rules! lane {
    ($module:ident, $plan:ident, $enums:ident, $normalize:ident, $case:ident, $text:expr, $string:ty) => {
        fn $normalize(url: &UrlCase) -> Answer<'_, $string> {
            use $plan::AddrPlan;
            use $enums::Finish;
            let refuse = || Answer::Owned("E:badAddress:", $module::refuse_text(&url.input));
            let parsed = match $module::address_plan(&url.input) {
                AddrPlan::Refuse => return refuse(),
                AddrPlan::LocalPort => {
                    let full = $module::port_address(&url.input);
                    url.facts_for(0, ($text)(&full))
                }
                AddrPlan::AsIs => url.facts_for(1, &url.trimmed),
                AddrPlan::NoScheme => {
                    let probe = format!("http://{}", url.trimmed);
                    let is_local = url.facts_for(2, &probe).unwrap()
                        .is_some_and(|f| $module::is_local_host(&f.hostname));
                    if is_local {
                        url.facts_for(2, &probe)
                    } else {
                        url.facts_for(3, &format!("https://{}", url.trimmed))
                    }
                }
            };
            let facts = match parsed {
                Ok(Some(facts)) => facts,
                Ok(None) => return refuse(),
                Err(()) => return Answer::InvalidHostFacts,
            };
            match $module::finish_address(&facts.protocol, &facts.hostname) {
                Finish::Refuse => refuse(),
                Finish::Keep => Answer::Literal(&facts.keep),
                Finish::Host(replacement) => {
                    if facts.replacement.as_deref() == Some(($text)(&replacement)) {
                        return Answer::Literal(&facts.final_url);
                    }
                    Answer::InvalidHostFacts
                }
            }
        }

        fn $case(case: &Case) -> Answer<'_, $string> {
            use $plan::AddrPlan;
            use $enums::Open;
            match case {
                Case::Host(host) => Answer::Host(host.as_deref().is_some_and($module::is_local_host)),
                Case::Refuse(input) => Answer::Owned("", $module::refuse_text(input)),
                Case::Plan(input) => Answer::Literal(match $module::address_plan(input) {
                    AddrPlan::Refuse => "Refuse",
                    AddrPlan::LocalPort => "LocalPort",
                    AddrPlan::AsIs => "AsIs",
                    AddrPlan::NoScheme => "NoScheme",
                }),
                Case::Normalize(url) => $normalize(url),
                Case::Open(url, file) => match $module::open_address(
                    file.is_file, file.guest, &file.inside, &file.out_inside
                ) {
                    Open::Normalize => $normalize(url),
                    Open::Guest => Answer::Literal("E:localGuest"),
                    Open::Outside => Answer::Owned("E:localOutside:", $module::refuse_text(&url.input)),
                    Open::Inside(path) => Answer::Owned("", path),
                },
            }
        }
    };
}

fn hand_text(s: &String) -> &str { s }

lane!(hand, hand, hand, hand_normalize, hand_case, hand_text, String);
lane!(sol, sol, sol_enums, sol_normalize, sol_case, sol_text, SolString);

fn encode((prefix, value): (&str, &str)) -> String {
    let mut out = String::with_capacity(1 + 2 * (prefix.len() + value.len()));
    out.push('x');
    for b in prefix.bytes().chain(value.bytes()) {
        write!(out, "{b:02x}").unwrap();
    }
    out
}

fn pool() -> Vec<Case> {
    let mut cases = Vec::new();
    for port in [80, 3000, 8080, 4173] {
        let trimmed = port.to_string();
        let port_url = format!("http://localhost:{port}/");
        let keep = if port == 80 { "http://localhost/".to_owned() } else { port_url };
        cases.push(Case::Normalize(UrlCase {
            input: format!(" \u{a0}{trimmed} \n"),
            trimmed,
            candidates: [Some(Facts { protocol: "http:".into(), hostname: "localhost".into(),
                final_url: keep.clone(), keep, replacement: None }), None, None, None],
        }));
    }
    cases.push(Case::Normalize(UrlCase {
        input: "http://[::]:8080/".into(),
        trimmed: "http://[::]:8080/".into(),
        candidates: [None, Some(Facts { protocol: "http:".into(), hostname: "[::]".into(),
            keep: "http://[::]:8080/".into(), replacement: Some("[::1]".into()),
            final_url: "http://[::1]:8080/".into() }), None, None],
    }));
    for host in ["localhost.", "[::1]", "127.1.2.3", "example.org"] {
        cases.push(Case::Host(Some(host.into())));
    }
    cases.push(Case::Refuse(format!(" \u{feff}{}😀 ", "x".repeat(199))));
    for file in [FileCase::new(true, false, Some("file:///project/a".into()), None),
                 FileCase::new(true, false, None, Some("file:///output/b".into())),
                 FileCase::new(true, false, None, None), FileCase::new(true, true, None, None)] {
        cases.push(Case::Open(UrlCase {
            input: " /outside ".into(), trimmed: "/outside".into(), candidates: [None, None, None, None],
        }, file));
    }
    cases
}

fn bench(lane: &str, rounds: usize, calls: usize, mut run: impl FnMut(&Case)) {
    let pool = pool();
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for i in 0..calls {
            run(black_box(&pool[i % pool.len()]));
        }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", encode(hand_case(&case).parts(hand_text)), encode(sol_case(&case).parts(sol_text)));
            }
        }
        Some("perf") => {
            let rounds: usize = args[2].parse().unwrap();
            let calls: usize = args[3].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(4).map(String::as_str);
            if selected.is_none() || selected == Some("hand") {
                bench("hand", rounds, calls, |case| {
                    black_box(hand_case(case));
                });
            }
            if selected.is_none() || selected == Some("pruv") {
                bench("pruv", rounds, calls, |case| {
                    black_box(sol_case(case));
                });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <rounds> <calls> [hand|pruv]"),
    }
}
