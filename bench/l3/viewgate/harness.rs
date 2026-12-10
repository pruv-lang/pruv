#![allow(dead_code)]
// Case rows on stdin, `bench <lane> <cell>` (ns per call) and `mem <lane> <cell>` (allocations and peak heap of one
// call). run.py fills @SOL@ and @HAND@. Text is hex (`-` empty); a gate is `has permission phase`; an access list is
// `n (id role)*`, a project list `n (path id)*`, a feature list `has n name*`. Packets exist only here.
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) {
    let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
    PEAK.fetch_max(now, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(n);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn text(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn known(&mut self) -> Option<Vec<String>> {
        let has = self.flag();
        let names = (0..self.int()).map(|_| self.text()).collect();
        if has { Some(names) } else { None }
    }
}

macro_rules! call {
    ($port:ident, $line:expr) => {{
        use $port as p;
        fn state(x: &mut Input) -> Option<p::Gate> {
            let (has, permission, phase) = (x.flag(), x.int(), x.int());
            let permission = match permission {
                0 => None,
                1 => Some(p::Permission::Full),
                2 => Some(p::Permission::ViewOnly),
                _ => panic!("permission"),
            };
            let phase = match phase {
                0 => p::Phase::Connecting,
                1 => p::Phase::Connected,
                2 => p::Phase::Reconnecting,
                3 => p::Phase::Revoked,
                4 => p::Phase::VersionMismatch,
                5 => p::Phase::Failed,
                _ => panic!("phase"),
            };
            if has { Some(p::Gate { permission, phase }) } else { None }
        }
        fn access(x: &mut Input) -> Vec<p::Access> {
            (0..x.int()).map(|_| {
                let project_id = x.text();
                let role = match x.int() { 1 => p::Role::Editor, 2 => p::Role::Viewer, _ => panic!("role") };
                p::Access { project_id, role }
            }).collect()
        }
        fn projects(x: &mut Input) -> Vec<p::Project> {
            (0..x.int()).map(|_| {
                let path = x.text();
                let id = x.text();
                p::Project { id, path }
            }).collect()
        }
        fn block(r: Option<p::Block>) -> i64 {
            match r {
                None => 0,
                Some(p::Block::Revoked) => 1,
                Some(p::Block::Checking) => 2,
                Some(p::Block::Disconnected) => 3,
                Some(p::Block::ViewOnly) => 4,
            }
        }
        let mut x = Input($line.split_whitespace());
        let op = x.0.next().unwrap();
        let out = match op {
            "guest_may_change" => i64::from(p::guest_may_change(state(&mut x))),
            "block_reason" => block(p::block_reason(state(&mut x))),
            "guest_connected" => i64::from(p::guest_connected(x.flag(), state(&mut x))),
            "guest_linked" => i64::from(p::guest_linked(x.flag(), state(&mut x))),
            "input_open" => i64::from(p::input_open(x.flag(), state(&mut x))),
            "input_block_reason" => block(p::input_block_reason(x.flag(), state(&mut x))),
            "participant_mode" => i64::from(p::participant_mode(x.flag(), x.flag())),
            "participant_role" => match p::participant_role(&x.text(), &access(&mut x)) {
                None => 0,
                Some(p::Role::Editor) => 1,
                Some(p::Role::Viewer) => 2,
            },
            "project_editable" => i64::from(p::project_editable(x.flag(), state(&mut x), x.flag(), x.flag(),
                &x.text(), &access(&mut x))),
            "folder_editable" => i64::from(p::folder_editable(x.flag(), state(&mut x), x.flag(), x.flag(),
                &x.text(), &projects(&mut x), &access(&mut x))),
            "host_features_known" => i64::from(p::host_features_known(x.flag(), &x.known())),
            "host_supports" => i64::from(p::host_supports(x.flag(), &x.text(), &x.known())),
            "org_settings_allowed" => i64::from(p::org_settings_allowed(x.flag(), x.flag(), x.flag(), x.flag(),
                &x.known())),
            _ => panic!("unknown operation {op}"),
        };
        assert!(x.0.next().is_none(), "extra case input");
        out
    }};
}

// bench: ns per call over `repeats`; mem: allocations and peak heap above the prepared inputs for one call.
fn measure(mem: bool, repeats: u32, mut body: impl FnMut()) -> String {
    if mem {
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let before = ALLOCS.load(Ordering::Relaxed);
        body();
        return format!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - before,
            PEAK.load(Ordering::Relaxed) - base);
    }
    body();
    let start = Instant::now();
    for _ in 0..repeats { body(); }
    (start.elapsed().as_nanos() as f64 / f64::from(repeats)).to_string()
}

macro_rules! bench {
    ($port:ident, $cell:expr, $mem:expr) => {{
        use $port as p;
        let n = if $cell == "participant_role-L" { 4096 } else { 128 };
        let ids: Vec<String> = (0..n).map(|i| format!("project-{i:04}")).collect();
        let access: Vec<p::Access> = ids.iter()
            .map(|id| p::Access { project_id: id.clone(), role: p::Role::Editor }).collect();
        let projects: Vec<p::Project> = ids.iter().enumerate()
            .map(|(i, id)| p::Project { id: id.clone(), path: format!("/workspace/{i:04}") }).collect();
        let last = &ids[n - 1];
        let folder = &projects[n - 1].path;
        let known = Some(ids.clone());
        match $cell {
            "participant_role-M" | "participant_role-L" => measure($mem, 5000, || {
                black_box(p::participant_role(black_box(last), black_box(&access)));
            }),
            "folder_editable-M" => measure($mem, 5000, || {
                let state = Some(p::Gate { permission: Some(p::Permission::ViewOnly), phase: p::Phase::Connected });
                black_box(p::folder_editable(true, black_box(state), true, false, black_box(folder),
                    black_box(&projects), black_box(&access)));
            }),
            "host_supports-M" => measure($mem, 5000, || {
                black_box(p::host_supports(false, black_box(last), black_box(&known)));
            }),
            "block_reason-tiny" => measure($mem, 200000, || {
                let state = Some(p::Gate { permission: None, phase: p::Phase::Revoked });
                black_box(p::block_reason(black_box(state)));
            }),
            _ => panic!("unknown smoke cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if let Some(mode @ ("bench" | "mem")) = args.get(1).map(String::as_str) {
        let cell = args[3].as_str();
        let out = match args[2].as_str() {
            "hand" => bench!(hand, cell, mode == "mem"),
            #[cfg(not(hand_only))]
            "pruv" => bench!(solution, cell, mode == "mem"),
            _ => panic!("unknown smoke lane"),
        };
        println!("{out}");
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = call!(hand, line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", call!(solution, line));
    }
}
