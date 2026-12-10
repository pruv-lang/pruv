// LMAP-ABJ harness (Lair dc75b4738): `<hand|pruv> <wire>` prints one JSON decision per case line, `perf <rounds>` times
// both lanes, `mem <cell> <hand|pruv>` counts allocations of one cell. Packets live only here. The ten sync kinds and
// the three requests that read no input are host-side: this file answers them without a call.
#[path = "hand/enginesin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }

    fn list(&mut self) -> Vec<String> {
        let n = self.int();
        (0..n).map(|_| self.string()).collect()
    }
}

macro_rules! name {
    ($lane:ident, $e:expr) => {
        match $e {
            $lane::Engine::Codex => "codex",
            $lane::Engine::Claude => "claude",
            $lane::Engine::Agy => "agy",
            $lane::Engine::Grok => "grok",
            $lane::Engine::Opencode => "opencode",
            $lane::Engine::Kiro => "kiro",
            $lane::Engine::Qwen => "qwen",
            $lane::Engine::Gemini => "gemini",
            $lane::Engine::Copilot => "copilot",
            $lane::Engine::Cursor => "cursor",
        }
    };
}

macro_rules! text_field {
    ($lane:ident, $tag:expr, $value:expr) => {
        {
            let value = $value;
            match $tag {
                0 => $lane::TextField::Absent,
                1 => $lane::TextField::Text(value),
                _ => $lane::TextField::Other,
            }
        }
    };
}

fn plain(ok: bool) -> String {
    String::from(if ok { "{}" } else { "null" })
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "engine-pick" => $lane::engine_of(&$wire.string()).is_some().to_string(),
            "engine-list" => {
                let list = $wire.list();
                $lane::engine_update_all(true, $lane::ListShape::Array, &list).is_ok().to_string()
            }
            "batch-id" => $lane::batch_id_ok(&$wire.string()).to_string(),
            "thread-id" => $lane::thread_id_ok(&$wire.string()).to_string(),
            "check-engine" => {
                let object = $wire.flag();
                let tag = $wire.int();
                let engine = text_field!($lane, tag, $wire.string());
                match $lane::check_engine(object, &engine) {
                    Ok(Some(e)) => format!("{{\"engine\":\"{}\"}}", name!($lane, e)),
                    Ok(None) => String::from("{}"),
                    Err(_) => String::from("null"),
                }
            }
            "engine-path" => {
                let object = $wire.flag();
                let engine = $wire.string();
                let tag = $wire.int();
                let value = $wire.string();
                let path = match tag {
                    0 => $lane::PathField::Absent,
                    1 => $lane::PathField::Null,
                    2 => $lane::PathField::Text(value),
                    _ => $lane::PathField::Other,
                };
                plain($lane::engine_path(object, &engine, &path).is_ok())
            }
            "engine-install" => match $lane::engine_install(&$wire.string()) {
                Ok(e) => format!("{{\"engine\":\"{}\"}}", name!($lane, e)),
                Err(_) => String::from("null"),
            },
            "engine-update" => match $lane::engine_update(&$wire.string()) {
                Ok(e) => format!("{{\"engine\":\"{}\"}}", name!($lane, e)),
                Err(_) => String::from("null"),
            },
            "engine-install-cancel" => {
                let engine = $wire.string();
                let job = $wire.string();
                plain($lane::engine_install_cancel(&engine, &job).is_ok())
            }
            "engine-update-cancel" => {
                let engine = $wire.string();
                let job = $wire.string();
                plain($lane::engine_update_cancel(&engine, &job).is_ok())
            }
            "engine-update-all" => {
                let object = $wire.flag();
                let tag = $wire.int();
                let list = $wire.list();
                let shape = match tag {
                    0 => $lane::ListShape::Absent,
                    1 => $lane::ListShape::NotArray,
                    _ => $lane::ListShape::Array,
                };
                match $lane::engine_update_all(object, shape, &list) {
                    Err(_) => String::from("null"),
                    Ok(_) if tag == 0 => String::from("{}"),
                    Ok(engines) => {
                        let names: Vec<String> = engines.into_iter()
                            .map(|e| format!("\"{}\"", name!($lane, e))).collect();
                        format!("{{\"engines\":[{}]}}", names.join(","))
                    }
                }
            }
            "engine-update-all-cancel" => plain($lane::engine_update_all_cancel(&$wire.string()).is_ok()),
            "engine-auto-update-state" | "engine-import-sources" | "system-resources-cleanup" => plain(true),
            "engine-import-list" => {
                let source = $wire.string();
                let text = $wire.string();
                let folder = $lane::FolderPath { text, absolute: $wire.flag() };
                plain($lane::engine_import_list(&source, &folder).is_ok())
            }
            "engine-import-open" => {
                let source = $wire.string();
                let text = $wire.string();
                let folder = $lane::FolderPath { text, absolute: $wire.flag() };
                let thread = $wire.string();
                let mode = $lane::mode_of(&$wire.string());
                let tag = $wire.int();
                let account = text_field!($lane, tag, $wire.string());
                plain($lane::engine_import_open(&source, &folder, &thread, mode, &account).is_ok())
            }
            "session-take-over" => {
                let session = $wire.string();
                let request = $wire.string();
                let text = $wire.string();
                let project = $lane::FolderPath { text, absolute: $wire.flag() };
                plain($lane::session_take_over(&session, &request, &project).is_ok())
            }
            "system-resources" => {
                let object = $wire.flag();
                let detail = match $wire.int() {
                    0 => $lane::DetailField::Absent,
                    1 => $lane::DetailField::True,
                    _ => $lane::DetailField::Other,
                };
                match $lane::system_resources(object, detail) {
                    Ok(true) => String::from("{\"detail\":true}"),
                    Ok(false) => String::from("{}"),
                    Err(_) => String::from("null"),
                }
            }
            "local-model-unload" => {
                let provider = $wire.flag();
                let model = $wire.string();
                let tag = $wire.int();
                let url = text_field!($lane, tag, $wire.string());
                match $lane::local_model_unload(provider, &model, &url) {
                    Ok(true) => String::from("{\"baseUrl\":true}"),
                    Ok(false) => String::from("{}"),
                    Err(_) => String::from("null"),
                }
            }
            op if op.starts_with("sync-") => $wire.int().to_string(),
            _ => panic!("unrecognized operation"),
        }
    };
}

#[cfg(not(hand_only))]
const CALLS: usize = 1_000_000;

#[cfg(not(hand_only))]
fn measure(run: &impl Fn(usize) -> usize) -> (f64, usize) {
    let start = Instant::now();
    let mut sum = 0;
    for i in 0..CALLS {
        sum += black_box(run(i));
    }
    (start.elapsed().as_secs_f64(), sum)
}

#[cfg(not(hand_only))]
enum Mode<'a> { Time(usize), Memory { cell: &'a str, lane: &'a str } }

#[cfg(not(hand_only))]
fn cell(mode: &Mode, key: &str, hand: impl Fn(usize) -> usize, pruv: impl Fn(usize) -> usize) {
    match *mode {
        Mode::Time(rounds) => {
            let mut ratios = Vec::with_capacity(rounds);
            let (mut hs, mut ps) = (Vec::new(), Vec::new());
            for round in 0..rounds {
                let (h, p) = if round % 2 == 0 {
                    (measure(&hand), measure(&pruv))
                } else {
                    let p = measure(&pruv);
                    (measure(&hand), p)
                };
                assert_eq!(h.1, p.1);
                ratios.push(p.0 / h.0);
                hs.push(h.0);
                ps.push(p.0);
            }
            ratios.sort_by(f64::total_cmp);
            hs.sort_by(f64::total_cmp);
            ps.sort_by(f64::total_cmp);
            let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
            // seconds per million calls are ns per call times 1000
            println!("{key}: {median:.3}x Pruv/hand ({:.1} / {:.1} ns per call, smoke)", ps[rounds / 2] * 1000.0, hs[rounds / 2] * 1000.0);
        }
        Mode::Memory { cell, lane } => {
            if cell != key { return; }
            let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
            PEAK.store(live, Ordering::Relaxed);
            let (_, sum) = if lane == "hand" { measure(&hand) } else { measure(&pruv) };
            let (allocs, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
            println!("{{\"allocs\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}");
        }
    }
}

#[cfg(not(hand_only))]
fn perf(mode: &Mode) {
    let good = ["kiro", "qwen", "gemini", "copilot", "cursor"].map(String::from).to_vec();
    let mut bad = good.clone();
    bad[4] = "invalid".into();
    let lists = [good, bad];
    macro_rules! update_all {
        ($lane:ident) => {
            |i: usize| {
                let list = black_box(&lists[i % 2]);
                match $lane::engine_update_all(black_box(true), $lane::ListShape::Array, list) {
                    Ok(engines) => engines.len(),
                    Err(_) => 0,
                }
            }
        };
    }
    cell(mode, "engine_update_all_M", update_all!(hand), update_all!(pruv));

    let threads = ["a".repeat(200), "a".repeat(199) + "!"];
    macro_rules! open {
        ($lane:ident) => {{
            let folder = $lane::FolderPath { text: "/work".into(), absolute: true };
            let account = $lane::TextField::Absent;
            let threads = &threads;
            move |i: usize| $lane::engine_import_open(black_box("codex"), black_box(&folder), black_box(threads[i % 2].as_str()),
                black_box(Some($lane::OpenMode::Fork)), black_box(&account)).is_ok() as usize
        }};
    }
    cell(mode, "thread_id_L", open!(hand), open!(pruv));

    macro_rules! resources {
        ($lane:ident) => {
            |i: usize| {
                let detail = match i % 3 {
                    0 => $lane::DetailField::Absent,
                    1 => $lane::DetailField::True,
                    _ => $lane::DetailField::Other,
                };
                match $lane::system_resources(black_box(true), black_box(detail)) {
                    Ok(true) => 2,
                    Ok(false) => 1,
                    Err(_) => 0,
                }
            }
        };
    }
    cell(mode, "system_resources_tiny", resources!(hand), resources!(pruv));

    let ten: Vec<String> = ["cursor", "codex", "cursor", "qwen", "codex", "kiro", "agy", "qwen", "grok", "cursor"].map(String::from).to_vec();
    macro_rules! update_ten {
        ($lane:ident) => {
            |_| match $lane::engine_update_all(black_box(true), $lane::ListShape::Array, black_box(&ten)) {
                Ok(engines) => engines.len(),
                Err(_) => 0,
            }
        };
    }
    cell(mode, "engines_of_L", update_ten!(hand), update_ten!(pruv));

    let models = ["qwen2.5-coder:32b-instruct-q4_K_M/library[1m]".to_string(), "qwen2.5-coder:32b-instruct-q4_K_M/library[1m]+".to_string()];
    let url = "http://127.0.0.1:11434/".to_string() + &"a".repeat(180);
    macro_rules! unload {
        ($lane:ident) => {{
            let url = $lane::TextField::Text(url.clone());
            let models = &models;
            move |i: usize| match $lane::local_model_unload(black_box(true), black_box(models[i % 2].as_str()), black_box(&url)) {
                Ok(true) => 2,
                Ok(false) => 1,
                Err(_) => 0,
            }
        }};
    }
    cell(mode, "local_model_unload_M", unload!(hand), unload!(pruv));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lane = args[0].as_str();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(&Mode::Time(args[1].parse().unwrap()));
        return;
    }
    #[cfg(not(hand_only))]
    if lane == "mem" {
        perf(&Mode::Memory { cell: &args[1], lane: &args[2] });
        return;
    }
    for line in std::fs::read_to_string(&args[1]).unwrap().lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        let decision = match lane {
            "hand" => decide!(hand, op, wire),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, op, wire),
            _ => panic!("unrecognized lane"),
        };
        println!("{decision}");
        assert!(wire.0.next().is_none(), "extra fields for {op}");
    }
}
