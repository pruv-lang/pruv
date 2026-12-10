#![allow(dead_code)]
// changesinput harness: reads one case per line, prints one result code per line; `perf` / `mem` time and measure.
// The only place where wire packets exist; run.py fills @HAND@ and @SOL@.
#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod compiled;
#[cfg(pruv)]
use compiled as selected;
#[cfg(not(pruv))]
use hand as selected;

use std::io::{self, BufRead, Write};

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number::<u8>() != 0
    }
    fn text(&mut self) -> String {
        fn nibble(b: u8) -> u8 {
            match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                _ => panic!("bad hex"),
            }
        }
        let token = self.0.next().unwrap().as_bytes();
        if token == b"-" { return String::new(); }
        assert_eq!(token.len() % 2, 0);
        String::from_utf8(token.chunks_exact(2)
            .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1])).collect()).unwrap()
    }
}

// Wire (judge.mjs writes it): text is hex, `-` empty. An optional text is `flag hex`; an optional list is
// `flag count hex..`; `base` is `tag hex` (0 absent, 1 not a string, 2 text); `versions` is
// `tag count (key-hex flag value-hex)..` (0 absent, 1 not a plain object, 2 entries); a push target is `flag` and,
// when set, three optional texts. Results print as 0 rejected, 1 the plain / save shape, 2 the other shape.
impl Words<'_> {
    fn list(&mut self) -> Vec<String> {
        (0..self.number::<usize>()).map(|_| self.text()).collect()
    }
    fn opt(&mut self) -> Option<String> {
        let present = self.flag();
        let value = self.text();
        if present { Some(value) } else { None }
    }
    fn opt_list(&mut self) -> Option<Vec<String>> {
        let present = self.flag();
        let value = self.list();
        if present { Some(value) } else { None }
    }
}

// The hand and the Pruv module have their own copies of the same types; these build either one.
macro_rules! text_field {
    ($m:ident, $w:expr) => {{
        let tag: u8 = $w.number();
        let value = $w.text();
        match tag {
            0 => $m::TextField::Absent,
            1 => $m::TextField::Wrong,
            _ => $m::TextField::Text(value),
        }
    }};
}
macro_rules! versions {
    ($m:ident, $w:expr) => {{
        let tag: u8 = $w.number();
        let n: usize = $w.number();
        let entries: Vec<$m::VersionEntry> =
            (0..n).map(|_| { let path = $w.text(); $m::VersionEntry { path, version: $w.opt() } }).collect();
        match tag {
            0 => $m::Versions::Absent,
            1 => $m::Versions::NotObject,
            _ => $m::Versions::Entries(entries),
        }
    }};
}
macro_rules! stage_code {
    ($m:ident, $r:expr) => {
        match $r { None => 0, Some($m::StageRead::Plain) => 1, Some($m::StageRead::WithVersions) => 2 }
    };
}
macro_rules! push_code {
    ($m:ident, $r:expr) => {
        match $r { None => 0, Some($m::PushRead::Plain) => 1, Some($m::PushRead::WithTarget) => 2 }
    };
}

fn main() -> io::Result<()> {
    #[cfg(pruv)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("perf") => { perf(); return Ok(()); }
            Some("mem") => { memory(&args[1], &args[2]); return Ok(()); }
            _ => {}
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = Words(line.split_whitespace());
        let result: i64 = match words.0.next().unwrap() {
            "text_units" => {
                let s = words.text();
                selected::text_units(&s) as i64
            }
            "text_ok" => {
                let s = words.text();
                let max = words.number();
                let allow_empty = words.flag();
                let ban_newline = words.flag();
                i64::from(selected::text_ok(&s, max, allow_empty, ban_newline))
            }
            "version_or_empty_ok" => i64::from(selected::version_or_empty_ok(&words.text())),
            "oid_ok" => i64::from(selected::oid_ok(&words.text())),
            "version_hex_ok" => i64::from(selected::version_hex_ok(&words.text())),
            "id_ok" => i64::from(selected::id_ok(&words.text())),
            "folder_only" => i64::from(selected::folder_only(&words.opt())),
            "folder_and_path" => {
                let folder = words.opt();
                let path = words.opt();
                i64::from(selected::folder_and_path(&folder, &path))
            }
            "generated" => {
                let kind = if words.flag() { selected::GeneratedKind::Save } else { selected::GeneratedKind::Attach };
                let session_id = words.opt();
                let turn_id = words.opt();
                let path = words.opt();
                let target = words.opt();
                match selected::generated(kind, &session_id, &turn_id, &path, &target) {
                    None => 0,
                    Some(selected::GeneratedKind::Save) => 1,
                    Some(selected::GeneratedKind::Attach) => 2,
                }
            }
            "issue_number" => {
                let folder = words.opt();
                let present = words.flag();
                let number: i64 = words.number();
                i64::from(selected::issue_number(&folder, if present { Some(number) } else { None }))
            }
            "file_version" => {
                let folder = words.opt();
                let path = words.opt();
                let id = words.opt();
                let base = text_field!(selected, words);
                match selected::file_version(&folder, &path, &id, &base) {
                    None => 0,
                    Some(selected::FileVersionRead::Plain) => 1,
                    Some(selected::FileVersionRead::WithBase) => 2,
                }
            }
            "write" => {
                let folder = words.opt();
                let path = words.opt();
                let text = words.opt();
                let version = words.opt();
                i64::from(selected::write(&folder, &path, &text, &version))
            }
            "push" => {
                let folder = words.opt();
                let target = if words.flag() {
                    let remote = words.opt();
                    let branch = words.opt();
                    let oid = words.opt();
                    Some(selected::PushTarget { remote, branch, oid })
                } else {
                    None
                };
                let urls = words.opt_list();
                push_code!(selected, selected::push(&folder, &target, &urls))
            }
            "stage_all" => {
                let folder = words.opt();
                let versions = versions!(selected, words);
                stage_code!(selected, selected::stage_all(&folder, &versions))
            }
            "stage_files" => {
                let folder = words.opt();
                let paths = words.opt_list();
                let versions = versions!(selected, words);
                stage_code!(selected, selected::stage_files(&folder, &paths, &versions))
            }
            cmd => panic!("unknown command {cmd}"),
        };
        assert!(words.0.next().is_none());
        writeln!(out, "{result}")?;
    }
    out.flush()
}

#[cfg(pruv)]
mod allocation {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    pub struct Counter;
    pub static CALLS: AtomicUsize = AtomicUsize::new(0);
    pub static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);

    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            unsafe { System.dealloc(ptr, layout) }
        }
    }
}

#[cfg(pruv)]
#[global_allocator]
static ALLOCATOR: allocation::Counter = allocation::Counter;

const ROUNDS: usize = 9;

#[cfg(pruv)]
struct Side { ns: f64, allocs: usize, peak: usize }

#[cfg(pruv)]
fn batch(n: usize, f: &dyn Fn() -> i64) -> Side {
    use std::sync::atomic::Ordering::Relaxed;
    let calls = allocation::CALLS.load(Relaxed);
    let live = allocation::LIVE.load(Relaxed);
    allocation::PEAK.store(live, Relaxed);
    let start = std::time::Instant::now();
    for _ in 0..n { std::hint::black_box(f()); }
    let ns = start.elapsed().as_secs_f64() * 1e9 / n as f64;
    Side { ns, allocs: allocation::CALLS.load(Relaxed) - calls, peak: allocation::PEAK.load(Relaxed) - live }
}

// The four smoke cells. `run` gets the label, the repeat count and the two closures (hand, Pruv).
#[cfg(pruv)]
fn cells(run: &mut dyn FnMut(&str, usize, &dyn Fn() -> i64, &dyn Fn() -> i64)) {
    use std::hint::black_box;

    let text = "한😀".repeat(1024);
    run("text_ok_L", 500,
        &|| i64::from(hand::text_ok(black_box(text.as_str()), 4096, false, false)),
        &|| i64::from(compiled::text_ok(black_box(text.as_str()), 4096, false, false)));
    let folder = Some("f".to_string());
    for (label, n, repeats) in [("stage_all_M", 256, 400), ("stage_all_L", 5000, 25)] {
        let h = hand::Versions::Entries((0..n)
            .map(|_| hand::VersionEntry { path: "src/한😀.rs".to_string(), version: Some("a".repeat(64)) }).collect());
        let p = compiled::Versions::Entries((0..n)
            .map(|_| compiled::VersionEntry { path: "src/한😀.rs".to_string(), version: Some("a".repeat(64)) }).collect());
        run(label, repeats,
            &|| stage_code!(hand, hand::stage_all(black_box(&folder), black_box(&h))),
            &|| stage_code!(compiled, compiled::stage_all(black_box(&folder), black_box(&p))));
    }
    let urls = Some(vec!["url".to_string()]);
    let h = Some(hand::PushTarget { remote: Some("r".to_string()), branch: Some("b".to_string()), oid: Some("a".repeat(40)) });
    let p = Some(compiled::PushTarget { remote: Some("r".to_string()), branch: Some("b".to_string()), oid: Some("a".repeat(40)) });
    run("push_tiny", 100000,
        &|| push_code!(hand, hand::push(black_box(&folder), black_box(&h), black_box(&urls))),
        &|| push_code!(compiled, compiled::push(black_box(&folder), black_box(&p), black_box(&urls))));
}

#[cfg(pruv)]
fn perf() {
    cells(&mut |label, repeats, hand, pruv| {
        assert_eq!(hand(), pruv());
        assert!(hand() != 0);
        let (mut h, mut p) = (Vec::with_capacity(ROUNDS), Vec::with_capacity(ROUNDS));
        for round in 0..ROUNDS {
            if round % 2 == 0 {
                h.push(batch(repeats, hand));
                p.push(batch(repeats, pruv));
            } else {
                p.push(batch(repeats, pruv));
                h.push(batch(repeats, hand));
            }
        }
        let median = |v: &Vec<Side>| { let mut t: Vec<f64> = v.iter().map(|s| s.ns).collect(); t.sort_by(f64::total_cmp); t[ROUNDS / 2] };
        let (hn, pn) = (median(&h), median(&p));
        println!("{label}: hand {hn:.1} ns, Pruv {pn:.1} ns, {:.3}x; allocs per call hand {:.2} Pruv {:.2}; peak heap bytes hand {} Pruv {}",
            pn / hn, h[0].allocs as f64 / repeats as f64, p[0].allocs as f64 / repeats as f64, h[0].peak, p[0].peak);
    });
}

// One side of one cell alone in a process, so run.py can read its max RSS.
#[cfg(pruv)]
fn memory(cell: &str, side: &str) {
    cells(&mut |label, repeats, hand, pruv| {
        if label == cell { batch(repeats, if side == "hand" { hand } else { pruv }); }
    });
}
