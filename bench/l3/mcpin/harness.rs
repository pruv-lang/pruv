// Test harness for hand/mcpin.rs and root.pruv. The text packet (one reader call per line) and the `[code, keep]`
// answer exist only here: each lane turns the packet into the typed params and its typed result back into the pair.
#[path = "hand/mcpin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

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

    /// 0 false, 1 true, 2 not a boolean.
    fn boolean(&mut self) -> Option<bool> {
        match self.int() {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

macro_rules! text_field {
    ($lane:ident, $wire:ident) => {{
        let tag = $wire.int();
        let value = $wire.string();
        match tag {
            0 => $lane::TextField::Absent,
            1 => $lane::TextField::Text(value),
            _ => $lane::TextField::Other,
        }
    }};
}

macro_rules! flag {
    ($ok:expr) => {
        (i64::from($ok), 0)
    };
}

macro_rules! scan {
    ($lane:ident, $result:expr) => {
        match $result {
            None => (0, 0),
            Some($lane::ScanRead::All) => (1, 0),
            Some($lane::ScanRead::Project) => (1, 32),
        }
    };
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {{
        match $op {
            "set-claude-user-mcp" => flag!($lane::set_claude_user_mcp($wire.boolean())),
            "set-codex-user-mcp" => flag!($lane::set_codex_user_mcp($wire.boolean())),
            "mcp-save" => flag!($lane::mcp_save($wire.flag())),
            "set-session-mcp" => {
                let session = $wire.string();
                let server = $wire.string();
                let off = $wire.boolean();
                flag!($lane::set_session_mcp(&session, &server, off))
            }
            "mcp-calls" => {
                let id = $wire.string();
                let tag = $wire.int();
                let integer = $wire.flag();
                let value = $wire.int();
                let limit = match tag {
                    0 => $lane::LimitField::Absent,
                    1 => $lane::LimitField::Number(value, integer),
                    _ => $lane::LimitField::Other,
                };
                match $lane::mcp_calls(&id, limit) {
                    None => (0, 0),
                    Some($lane::CallsRead::All) => (1, 0),
                    Some($lane::CallsRead::Limited) => (1, 1),
                }
            }
            "mcp-login-finish" => {
                let id = $wire.string();
                let url = $wire.string();
                flag!($lane::mcp_login_finish(&id, &url))
            }
            "mcp-oauth-port" => {
                let change = match $wire.int() {
                    0 => $lane::BoolField::Absent,
                    1 => $lane::BoolField::Bool,
                    _ => $lane::BoolField::Other,
                };
                match $lane::mcp_oauth_port(change) {
                    None => (0, 0),
                    Some($lane::PortRead::Keep) => (1, 0),
                    Some($lane::PortRead::Change) => (1, 2),
                }
            }
            "mcp-delete" => flag!($lane::mcp_delete(&$wire.string())),
            "mcp-get" => flag!($lane::mcp_get(&$wire.string())),
            "mcp-mentionable" => {
                let session = $wire.string();
                let engine = $wire.string();
                let mode = text_field!($lane, $wire);
                let project = text_field!($lane, $wire);
                match $lane::mcp_mentionable(&session, &engine, &mode, &project) {
                    None => (0, 0),
                    Some($lane::Mentionable::Session) => (1, 0),
                    Some($lane::Mentionable::Scope(mode, project)) => (2, 16 * i64::from(mode) + 32 * i64::from(project)),
                }
            }
            "mcp-test" => flag!($lane::mcp_test(&$wire.string())),
            "mcp-login" => {
                let id = $wire.string();
                let language = text_field!($lane, $wire);
                match $lane::mcp_login(&id, &language) {
                    None => (0, 0),
                    Some($lane::LoginRead::Default) => (1, 0),
                    Some($lane::LoginRead::Language) => (1, 4),
                }
            }
            "mcp-login-cancel" => flag!($lane::mcp_login_cancel(&$wire.string())),
            "mcp-logout" => flag!($lane::mcp_logout(&$wire.string())),
            "issue-source-save" => {
                let source = $wire.string();
                let jira_kind = $wire.string();
                let has_site = $wire.flag();
                let site = $wire.string();
                let site = if has_site { Some(site) } else { None };
                let email = text_field!($lane, $wire);
                match $lane::issue_source_save(&source, &jira_kind, &site, &email) {
                    None => (0, 0),
                    Some($lane::IssueSave::Linear) => (1, 0),
                    Some($lane::IssueSave::Jira(email)) => (2, 8 * i64::from(email)),
                }
            }
            "issue-source-remove" => flag!($lane::issue_source_remove(&$wire.string())),
            "mcp-set-enabled" => {
                let id = $wire.string();
                let enabled = $wire.boolean();
                flag!($lane::mcp_set_enabled(&id, enabled))
            }
            "mcp-set-policy" => {
                let id = $wire.string();
                let default_policy = text_field!($lane, $wire);
                let tool = text_field!($lane, $wire);
                let tag = $wire.int();
                let value = $wire.string();
                let policy = match tag {
                    0 => $lane::PolicyField::Absent,
                    1 => $lane::PolicyField::Null,
                    2 => $lane::PolicyField::Text(value),
                    _ => $lane::PolicyField::Other,
                };
                match $lane::mcp_set_policy(&id, &default_policy, &tool, &policy) {
                    None => (0, 0),
                    Some(k) => {
                        let policy = match k.policy {
                            $lane::KeptPolicy::Absent => 0,
                            $lane::KeptPolicy::Null => 256,
                            $lane::KeptPolicy::Set => 512,
                        };
                        (1, 64 * i64::from(k.keep_default) + 128 * i64::from(k.keep_tool) + policy)
                    }
                }
            }
            "mcp-import-scan" => {
                let project = text_field!($lane, $wire);
                scan!($lane, $lane::mcp_import_scan(&project))
            }
            "mcp-import" => {
                let strings_only = $wire.flag();
                let original_len = $wire.int() as usize;
                let count = $wire.int();
                let keys: Vec<String> = (0..count).map(|_| $wire.string()).collect();
                let keys_ok = strings_only && $lane::import_keys_ok(&keys, original_len);
                let project = text_field!($lane, $wire);
                scan!($lane, $lane::mcp_import(keys_ok, &project))
            }
            _ => panic!("unknown reader: {}", $op),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    #[cfg(not(hand_only))]
    if args[1] == "mem" {
        mem(&args[2], &args[3]);
        return;
    }
    let content = std::fs::read_to_string(&args[2]).unwrap();
    for line in content.lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        let (code, keep): (i64, i64) = if args[1] == "hand" {
            decide!(hand, op, wire)
        } else {
            #[cfg(not(hand_only))]
            {
                decide!(pruv, op, wire)
            }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_none());
        println!("[{code},{keep}]");
    }
}

const CELLS: [&str; 6] = ["import_keys_ok M", "import_keys_ok L", "url_ok L", "mcp_oauth_port tiny", "set_policy M", "mentionable tiny"];

/// Calls per round of each cell.
fn count_of(cell: &str) -> usize {
    match cell {
        "import_keys_ok M" => 800_000,
        "import_keys_ok L" => 800,
        "url_ok L" => 10_000,
        "set_policy M" => 600_000,
        _ => 2_000_000,
    }
}

// One timed loop of one lane over one cell. Inputs are built before the clock and the counters are read.
// Returns (seconds, allocations in the loop, peak heap bytes above the loop's start).
macro_rules! lane_run {
    ($name:ident, $lane:ident) => {
        #[cfg(not(hand_only))]
        fn $name(cell: &str, count: usize) -> (f64, u64, u64) {
            use std::{hint::black_box, time::Instant};
            fn time(count: usize, mut f: impl FnMut(usize) -> i64) -> (f64, u64, u64) {
                let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
                PEAK.store(live, Ordering::Relaxed);
                let start = Instant::now();
                let mut sum = 0;
                for i in 0..count {
                    sum += black_box(f(black_box(i)));
                }
                black_box(sum);
                let seconds = start.elapsed().as_secs_f64();
                (seconds, ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live)
            }
            let id = "abcdef00-1234-abcd-5678-0123456789ab".to_string();
            match cell {
                "import_keys_ok M" => {
                    let keys = vec!["😀".repeat(100); 16];
                    time(count, |_| i64::from($lane::import_keys_ok(black_box(&keys), 16)))
                }
                "import_keys_ok L" => {
                    let keys = vec!["😀".repeat(600); 64];
                    time(count, |_| i64::from($lane::import_keys_ok(black_box(&keys), 64)))
                }
                "url_ok L" => {
                    let url = "😀".repeat(4096);
                    time(count, |_| i64::from($lane::url_ok(black_box(&url))))
                }
                "mcp_oauth_port tiny" => time(count, |i| {
                    let change = match i % 3 {
                        0 => $lane::BoolField::Absent,
                        1 => $lane::BoolField::Bool,
                        _ => $lane::BoolField::Other,
                    };
                    match $lane::mcp_oauth_port(black_box(change)) {
                        None => 0,
                        Some(_) => 1,
                    }
                }),
                "set_policy M" => {
                    use $lane::{PolicyField as P, TextField as T};
                    let rows = [
                        (T::Text("ask".into()), T::Text("t".repeat(40)), P::Text("allow".into())),
                        (T::Absent, T::Text("😀".repeat(60)), P::Null),
                        (T::Text("deny".into()), T::Absent, P::Absent),
                        (T::Other, T::Absent, P::Other),
                        (T::Absent, T::Other, P::Text("ALLOW".into())),
                        (T::Absent, T::Absent, P::Text("deny".into())),
                    ];
                    let id = "m".repeat(24);
                    time(count, |i| {
                        let (d, t, p) = &rows[i % rows.len()];
                        match $lane::mcp_set_policy(black_box(&id), black_box(d), black_box(t), black_box(p)) {
                            None => 0,
                            Some(k) => 1 + i64::from(k.keep_tool),
                        }
                    })
                }
                "mentionable tiny" => {
                    use $lane::TextField as T;
                    let rows = [
                        (id.clone(), "codex", T::Absent, T::Absent),
                        (String::new(), "cursor", T::Text("execute".into()), T::Text(id.clone())),
                        (String::new(), "claude", T::Other, T::Absent),
                        (String::new(), "unknown", T::Absent, T::Absent),
                    ];
                    time(count, |i| {
                        let (session, engine, mode, project) = &rows[i % rows.len()];
                        match $lane::mcp_mentionable(black_box(session), black_box(engine), black_box(mode), black_box(project)) {
                            None => 0,
                            Some(_) => 1,
                        }
                    })
                }
                _ => panic!("unknown cell"),
            }
        }
    };
}
lane_run!(run_hand, hand);
lane_run!(run_pruv, pruv);

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    for cell in CELLS {
        let count = count_of(cell);
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                let h = run_hand(cell, count);
                (h, run_pruv(cell, count))
            } else {
                let p = run_pruv(cell, count);
                (run_hand(cell, count), p)
            };
            println!("{cell}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}", h.0, p.0, h.1, p.1, h.2, p.2);
        }
    }
}

/// One lane of one cell alone in its process, so run.py can read the process max RSS.
#[cfg(not(hand_only))]
fn mem(cell: &str, lane: &str) {
    let r = if lane == "hand" { run_hand(cell, count_of(cell)) } else { run_pruv(cell, count_of(cell)) };
    println!("{}\t{}", r.1, r.2);
}
