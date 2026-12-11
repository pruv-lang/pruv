use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod compiled;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct Counting;

fn allocated(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(bytes, Relaxed) + bytes, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let result = unsafe { System.alloc(layout) };
        if !result.is_null() { allocated(layout.size()); }
        result
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let result = unsafe { System.alloc_zeroed(layout) };
        if !result.is_null() { allocated(layout.size()); }
        result
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(ptr, layout, size) };
        if !result.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        result
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    ).unwrap()
}

fn measure<I, O>(inputs: &[I], repeats: usize, call: impl Fn(&I) -> O) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    ALLOCS.store(0, Relaxed);
    let start = Instant::now();
    for _ in 0..repeats {
        for input in inputs {
            black_box(call(black_box(input)));
        }
    }
    let ns = start.elapsed().as_nanos();
    let allocs = ALLOCS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    assert_eq!(LIVE.load(Relaxed), baseline);
    println!("{ns} {allocs} {peak}");
}

#[path = "hand/participantproj.rs"]
mod hand;

struct Input {
    root_kind: u8,
    projects_kind: u8,
    element_kinds: Vec<u8>,
    candidates: Vec<String>,
    person_kind: u8,
    person_text: String,
    run_kind: u8,
    run_handle: i64,
}

impl Input {
    fn parse(line: &str) -> Self {
        let mut fields = line.split('|');
        let root_kind = fields.next().unwrap().parse().unwrap();
        let projects_kind = fields.next().unwrap().parse().unwrap();
        let element_kinds = fields.next().unwrap().bytes().map(|b| b - b'0').collect();
        let person_kind = fields.next().unwrap().parse().unwrap();
        let person_text = decode(fields.next().unwrap());
        let run_kind = fields.next().unwrap().parse().unwrap();
        let run_handle = fields.next().unwrap().parse().unwrap();
        let candidates = fields.map(decode).collect();
        Self { root_kind, projects_kind, element_kinds, candidates, person_kind, person_text, run_kind, run_handle }
    }
}

fn write_result(projects: Vec<String>, person: Option<String>, run: Option<i64>) {
    use std::io::Write;
    let mut stdout = io::stdout().lock();
    let mut hex = |text: &str| -> io::Result<()> {
        for byte in text.bytes() {
            write!(stdout, "{byte:02x}")?;
        }
        Ok(())
    };
    if let Some(text) = person { hex(&text).unwrap(); } else { print!("-"); }
    write!(stdout, "|{}", run.map_or_else(|| "-".to_owned(), |n| n.to_string())).unwrap();
    for text in projects {
        write!(stdout, "|").unwrap();
        for byte in text.bytes() { write!(stdout, "{byte:02x}").unwrap(); }
    }
    writeln!(stdout).unwrap();
}

macro_rules! run {
    ($inputs:expr, $repeats:expr, $module:ident) => {{
        let call = |i: &Input| $module::participant_projection(
            i.root_kind, i.projects_kind, &i.element_kinds, &i.candidates,
            i.person_kind, &i.person_text, i.run_kind, i.run_handle,
        );
        if let Some(repeats) = $repeats {
            measure($inputs, repeats, call);
        } else {
            for input in $inputs {
                let result = call(input);
                write_result(result.projects, result.person, result.run);
            }
        }
    }};
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let repeats = args.next().map(|arg| arg.parse().unwrap());
    let inputs: Vec<_> = io::stdin().lock().lines().map(|line| Input::parse(&line.unwrap())).collect();
    match lane.as_str() {
        "hand" => run!(&inputs, repeats, hand),
        #[cfg(not(hand_only))]
        "pruv" => run!(&inputs, repeats, compiled),
        _ => panic!("unknown lane {lane}"),
    }
}
