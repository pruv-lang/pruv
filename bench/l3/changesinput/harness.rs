#![allow(dead_code)]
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
    fn list(&mut self) -> Vec<String> {
        (0..self.number::<usize>()).map(|_| self.text()).collect()
    }
}

fn main() -> io::Result<()> {
    #[cfg(pruv)]
    if std::env::args().nth(1).as_deref() == Some("perf") {
        perf();
        return Ok(());
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = Words(line.split_whitespace());
        let result = match words.0.next().unwrap() {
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
            "version_or_empty_ok" => {
                let s = words.text();
                i64::from(selected::version_or_empty_ok(&s))
            }
            "oid_ok" => {
                let s = words.text();
                i64::from(selected::oid_ok(&s))
            }
            "version_hex_ok" => {
                let s = words.text();
                i64::from(selected::version_hex_ok(&s))
            }
            "id_ok" => {
                let s = words.text();
                i64::from(selected::id_ok(&s))
            }
            "folder_only_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                selected::folder_only_verdict(folder_is_str, &folder)
            }
            "folder_and_path_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let path_is_str = words.flag();
                let path = words.text();
                selected::folder_and_path_verdict(folder_is_str, &folder, path_is_str, &path)
            }
            "generated_verdict" => {
                let is_save = words.flag();
                let session_id_is_str = words.flag();
                let session_id = words.text();
                let turn_id_is_str = words.flag();
                let turn_id = words.text();
                let path_is_str = words.flag();
                let path = words.text();
                let target_session_id_is_str = words.flag();
                let target_session_id = words.text();
                selected::generated_verdict(is_save, session_id_is_str, &session_id, turn_id_is_str, &turn_id, path_is_str, &path, target_session_id_is_str, &target_session_id)
            }
            "issue_number_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let number_is_int = words.flag();
                let number = words.number();
                selected::issue_number_verdict(folder_is_str, &folder, number_is_int, number)
            }
            "file_version_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let path_is_str = words.flag();
                let path = words.text();
                let id_is_str = words.flag();
                let id = words.text();
                let base_present = words.flag();
                let base_is_str = words.flag();
                let base = words.text();
                selected::file_version_verdict(folder_is_str, &folder, path_is_str, &path, id_is_str, &id, base_present, base_is_str, &base)
            }
            "write_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let path_is_str = words.flag();
                let path = words.text();
                let text_is_str = words.flag();
                let text = words.text();
                let version_is_str = words.flag();
                let version = words.text();
                selected::write_verdict(folder_is_str, &folder, path_is_str, &path, text_is_str, &text, version_is_str, &version)
            }
            "push_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let target_present = words.flag();
                let target_is_object = words.flag();
                let remote_is_str = words.flag();
                let remote = words.text();
                let branch_is_str = words.flag();
                let branch = words.text();
                let oid_is_str = words.flag();
                let oid = words.text();
                let urls_is_array = words.flag();
                let urls_all_str = words.flag();
                let urls = words.list();
                selected::push_verdict(folder_is_str, &folder, target_present, target_is_object, remote_is_str, &remote, branch_is_str, &branch, oid_is_str, &oid, urls_is_array, urls_all_str, &urls)
            }
            "stage_all_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let versions_present = words.flag();
                let versions_is_object = words.flag();
                let values_all_str = words.flag();
                let keys = words.list();
                let values = words.list();
                selected::stage_all_verdict(folder_is_str, &folder, versions_present, versions_is_object, values_all_str, &keys, &values)
            }
            "stage_files_verdict" => {
                let folder_is_str = words.flag();
                let folder = words.text();
                let paths_is_array = words.flag();
                let paths_all_str = words.flag();
                let paths = words.list();
                let versions_present = words.flag();
                let versions_is_object = words.flag();
                let values_all_str = words.flag();
                let keys = words.list();
                let values = words.list();
                selected::stage_files_verdict(folder_is_str, &folder, paths_is_array, paths_all_str, &paths, versions_present, versions_is_object, values_all_str, &keys, &values)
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

    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }
}

#[cfg(pruv)]
#[global_allocator]
static ALLOCATOR: allocation::Counter = allocation::Counter;

#[cfg(pruv)]
fn perf() {
    use std::hint::black_box;
    use std::sync::atomic::Ordering::Relaxed;
    use std::time::Instant;

    fn measure<T: PartialEq + std::fmt::Debug>(
        label: &str, repeats: usize, hand: impl Fn() -> T, pruv: impl Fn() -> T,
    ) {
        fn batch<T>(n: usize, f: &impl Fn() -> T) -> (f64, usize) {
            let before = allocation::CALLS.load(Relaxed);
            let start = Instant::now();
            for _ in 0..n { black_box(f()); }
            let elapsed = start.elapsed().as_secs_f64() * 1e9 / n as f64;
            (elapsed, allocation::CALLS.load(Relaxed) - before)
        }
        assert_eq!(hand(), pruv());
        let (mut h, mut p) = (Vec::with_capacity(6), Vec::with_capacity(6));
        let (mut ha, mut pa) = (0, 0);
        for round in 0..6 {
            let (a, b) = if round % 2 == 0 {
                (batch(repeats, &hand), batch(repeats, &pruv))
            } else {
                let b = batch(repeats, &pruv);
                (batch(repeats, &hand), b)
            };
            h.push(a.0);
            p.push(b.0);
            ha += a.1;
            pa += b.1;
        }
        h.sort_by(f64::total_cmp);
        p.sort_by(f64::total_cmp);
        println!("{label}: {:.1}/{:.1} ns per call, {:.2}x Pruv/hand, allocs hand={ha} Pruv={pa} over {} calls each",
            h[3], p[3], p[3] / h[3], repeats * 6);
    }

    let text = "한😀".repeat(1024);
    measure("text_ok L", 500,
        || hand::text_ok(black_box(text.as_str()), 4096, false, false),
        || compiled::text_ok(black_box(text.as_str()), 4096, false, false));
    for (label, n, repeats) in [("entries_ok M", 256, 400), ("entries_ok L", 5000, 25)] {
        let paths = vec!["src/한😀.rs".to_string(); n];
        let versions = vec!["a".repeat(64); n];
        measure(label, repeats,
            || hand::entries_ok(black_box(&paths), black_box(&versions), 5000),
            || compiled::entries_ok(black_box(&paths), black_box(&versions), 5000));
    }
    let urls = vec!["url".to_string()];
    let oid = "a".repeat(40);
    measure("push_verdict tiny (LMAPJE-P1)", 100000,
        || hand::push_verdict(black_box(true), black_box("f"), true, true, true, "r",
            true, "b", true, &oid, true, true, black_box(&urls)),
        || compiled::push_verdict(black_box(true), black_box("f"), true, true, true, "r",
            true, "b", true, &oid, true, true, black_box(&urls)));
}
