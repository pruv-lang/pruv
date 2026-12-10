#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-EU / LMAP-ZI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> [cell]` times both lanes
// (`cell` = one `<name>_<hand|pruv>` cell in its own process, for a per-process max RSS; without it the cell names are
// listed). The compiled Pruv module is @SOL@, the hand Rust is @HAND@. One harness serves rs/rust and rs/llvm.
// Case lines are packets (texts `x` + UTF-8 hex, lists `_` (empty) or comma-joined, flags 0 / 1); they turn into the
// lane's enums / records only here. Judged kinds (judge.mjs prints the same strings):
//   S path archive -> 1/0          U name -> from:to / -1      V id -> 1/0      F dir -> text as hex
//   X name -> Old|Staging:stamp / -1
//   J job format names is_dir has_manifest kinds created created_str updates update_str -> index / -1
//   R at_is_str ok_true outcome -> null / ok:Outcome|-1         T is_object has_key kind_is_str -> tagged:defined
//   N root data -> insideData / 0                              G path plan_path fingerprint plan_fingerprint -> 1 / backupChanged
// Hand-compared kinds (no Lair judge, README.md "Gaps"): M manifest_problem (25 fields), Q tables_match,
//   W copy_matches, I file_item_ok, Y bytes_sum, P plan_path_ok, D inside_data, A apply_result, B leftover_parts,
//   C leftover_contents, O leftover_order, K remove_stop, E restore_outcome
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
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
        let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { s.bytes().map(|c| format!("{c:02x}")).collect() }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn b(w: &str) -> bool { w == "1" }
fn i(w: &str) -> i64 { w.parse().unwrap() }
fn f(x: bool) -> String { (if x { "1" } else { "0" }).to_string() }

macro_rules! outcome_name {
    ($m:ident, $o:expr) => {
        match $o { $m::Outcome::Restored => "Restored", $m::Outcome::RolledBack => "RolledBack", $m::Outcome::Stuck => "Stuck" }
    };
}
macro_rules! outcome_opt {
    ($m:ident, $t:expr) => { match $m::restore_outcome($t) { None => "-1", Some(o) => outcome_name!($m, o) } };
}
macro_rules! manifest {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        $m::ManifestFacts {
            raw_units: i(w[1]) as usize, parsed: b(w[2]), is_null: b(w[3]), format: unhex(w[4]), version_one: b(w[5]),
            db_truthy: b(w[6]), db_file: unhex(w[7]), uv_is_num: b(w[8]), tables_truthy: b(w[9]), files_array: b(w[10]),
            created_is_str: b(w[11]), integrity: unhex(w[12]), matches_true: b(w[13]), missing_array: b(w[14]), uv_ceil: i(w[15]),
            ar_present: b(w[16]), ar_object: b(w[17]), ar_file: unhex(w[18]), ar_uv_safe: b(w[19]), ar_uv: i(w[20]),
            ar_integrity_is_str: b(w[21]), ar_integrity: unhex(w[22]), ar_size_safe: b(w[23]), ar_sha: unhex(w[24]),
            ar_files_safe: b(w[25]),
        }
    }};
}
// the packet's rows column: i64::MIN = undefined, i64::MIN + 1 = a non-integer
macro_rules! table_rows {
    ($m:ident, $names:expr, $rows:expr, $kinds:expr, $shas:expr) => {{
        let (names, rows, kinds, shas) = (texts($names), ints($rows), $kinds, texts($shas));
        let kinds: Vec<i64> = if kinds.is_empty() { vec![1; names.len()] } else { ints(kinds) };
        names.into_iter().zip(shas).enumerate().map(|(k, (name, sha))| $m::TableRow {
            name,
            rows: if rows[k] <= i64::MIN + 1 { 0 } else { rows[k] },
            rows_kind: if rows[k] == i64::MIN { $m::RowsKind::Undefined } else if rows[k] == i64::MIN + 1 { $m::RowsKind::NotInt }
                       else { $m::RowsKind::Int },
            sha_kind: match kinds[k] { 0 => $m::ShaKind::Undefined, 1 => $m::ShaKind::Str, _ => $m::ShaKind::Other },
            sha,
        }).collect::<Vec<$m::TableRow>>()
    }};
}
macro_rules! parts {
    ($p:expr) => {{ let p = $p; [p.database, p.attachments, p.outcomes, p.project_sources, p.boards, p.archive].iter().map(|&x| f(x)).collect::<String>() }};
}

macro_rules! lane {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        match w[0] {
            "S" => f($m::safe_entry(&unhex(w[1]), b(w[2]))),
            "U" => match $m::upgrade_name(&unhex(w[1])) { None => "-1".to_string(), Some(u) => format!("{}:{}", u.from, u.to) },
            "V" => f($m::update_job_id(&unhex(w[1]))),
            "F" => hex($m::upgrade_backup_folder(&unhex(w[1])).as_str()),
            "X" => match $m::leftover_parse(&unhex(w[1])) {
                None => "-1".to_string(),
                Some(l) => format!("{}:{}", match l.kind { $m::LeftoverKind::Old => "Old", $m::LeftoverKind::Staging => "Staging" }, l.stamp),
            },
            "J" => {
                let (names, is_dir, hm, kinds) = (texts(w[3]), ints(w[4]), ints(w[5]), texts(w[6]));
                let (created, cstr, ups, ustr) = (texts(w[7]), ints(w[8]), texts(w[9]), ints(w[10]));
                let dirs: Vec<$m::BackupDir> = (0..names.len()).map(|k| $m::BackupDir {
                    name: names[k].clone(), is_dir: is_dir[k] == 1, has_manifest: hm[k] == 1, kind: kinds[k].clone(),
                    created: created[k].clone(), created_str: cstr[k] == 1, update: ups[k].clone(), update_str: ustr[k] == 1,
                }).collect();
                match $m::job_backup_pick(&unhex(w[1]), i(w[2]), &dirs) { None => "-1".to_string(), Some(k) => k.to_string() }
            }
            "R" => if !b(w[1]) { "null".to_string() } else { format!("{}:{}", w[2], outcome_opt!($m, &unhex(w[3]))) },
            "T" => format!("{}:{}", f($m::tag_outcome(b(w[1]), b(w[2]))), f($m::outcome_of(b(w[3])))),
            "N" => (if $m::inside_data(&unhex(w[1]), &unhex(w[2])) { "insideData" } else { "0" }).to_string(),
            "G" => (if $m::same_backup(&unhex(w[1]), &unhex(w[2]), &unhex(w[3]), &unhex(w[4])) { "1" } else { "backupChanged" }).to_string(),
            "M" => match $m::manifest_problem(&manifest!($m, w)) {
                None => "ok",
                Some(p) => match p {
                    $m::ManifestProblem::NotManifest => "NotManifest", $m::ManifestProblem::NotOurManifest => "NotOurManifest",
                    $m::ManifestProblem::BackupUnverified => "BackupUnverified", $m::ManifestProblem::AttachmentsShape => "AttachmentsShape",
                    $m::ManifestProblem::NewerBackup => "NewerBackup", $m::ManifestProblem::ArchiveShape => "ArchiveShape",
                    $m::ManifestProblem::ArchiveNewer => "ArchiveNewer", $m::ManifestProblem::TypeError => "TypeError",
                },
            }.to_string(),
            "Q" => f($m::tables_match(&table_rows!($m, w[1], w[2], w[3], w[4]), &table_rows!($m, w[5], w[6], "", w[7]))),
            "W" => f($m::copy_matches(b(w[1]), b(w[2]), &table_rows!($m, w[3], w[4], w[5], w[6]), &table_rows!($m, w[7], w[8], "", w[9]))),
            "I" => f($m::file_item_ok(&unhex(w[1]), b(w[2]), &unhex(w[3]), b(w[4]))),
            "Y" => match $m::bytes_sum(&ints(w[1])) { None => "-1".to_string(), Some(s) => s.to_string() },
            "P" => f($m::plan_path_ok(&unhex(w[1]))),
            "D" => f($m::inside_data(&unhex(w[1]), &unhex(w[2]))),
            "A" => {
                let read = match i(w[1]) { 0 => $m::PlanRead::Missing, 1 => $m::PlanRead::Unreadable, _ => $m::PlanRead::Parsed };
                let fail = match i(w[3]) { 0 => None, 1 => Some($m::FailAt::BeforeSwap), _ => Some($m::FailAt::AfterSwap) };
                match $m::apply_result(read, b(w[2]), fail, b(w[4])) {
                    None => "null".to_string(),
                    Some(r) => {
                        let key = match r.key {
                            $m::ResultKey::PlanUnreadable => "PlanUnreadable", $m::ResultKey::InterruptedStuck => "InterruptedStuck",
                            $m::ResultKey::InterruptedRolledBack => "InterruptedRolledBack", $m::ResultKey::Restored => "Restored",
                            $m::ResultKey::FailedRolledBack => "FailedRolledBack", $m::ResultKey::FailedStuck => "FailedStuck",
                        };
                        format!("{key}:{}:{}", outcome_name!($m, r.outcome), f(r.ok))
                    }
                }
            }
            "B" => parts!($m::leftover_parts(&unhex(w[1]))),
            "C" => parts!($m::leftover_contents(&texts(w[1]))),
            "O" => $m::leftover_order(&ints(w[1])).as_slice().iter().map(|k| k.to_string()).collect::<Vec<_>>().join(","),
            "K" => {
                let ls = match i(w[3]) { 0 => $m::LstatState::Ok, 1 => $m::LstatState::Missing, _ => $m::LstatState::Other };
                match $m::remove_stop(&unhex(w[1]), b(w[2]), ls, b(w[4]), b(w[5]), b(w[6])) {
                    None => "go",
                    Some(s) => match s {
                        $m::RemoveStop::Pick => "Pick", $m::RemoveStop::Planned => "Planned", $m::RemoveStop::Gone => "Gone",
                        $m::RemoveStop::Rethrow => "Rethrow", $m::RemoveStop::NotLeftover => "NotLeftover",
                    },
                }.to_string()
            }
            "E" => outcome_opt!($m, &unhex(w[1])).to_string(),
            k => panic!("bad case {k}"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", lane!(hand, &w), lane!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke)
const CELLS: [(&str, usize); 5] = [("safe_entry", 100_000), ("upgrade_name", 100_000), ("job_backup_pick", 1000),
                                   ("job_backup_pick_L", 100), ("tables_match_L", 20)];

fn measure(name: &str, rounds: usize, n: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let mut s = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        s = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort();
    let m = times[times.len() / 2];
    println!("{{\"cell\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{s}}}",
             m / n as u128);
}

const JOB: &str = "0123abcd-0123-4567-89ab-0123456789ab";

macro_rules! backup_dirs {
    ($m:ident, $count:expr) => {
        (0..$count).map(|k: usize| $m::BackupDir {
            name: format!("lair-backup-20261204-{:06}-format{}-to-67", k, 60 + k % 9),
            is_dir: k % 11 != 0,
            has_manifest: k % 13 != 0,
            kind: if k % 17 == 0 { "x".to_string() } else { "lair-next-records-backup".to_string() },
            created: format!("2026-12-{:02}T{:02}:{:02}:00.000Z", 1 + k % 28, k % 24, k % 60),
            created_str: true,
            update: if k % 5 == 0 { "other".to_string() } else { JOB.to_string() },
            update_str: true,
        }).collect::<Vec<$m::BackupDir>>()
    };
}
// `count` tables, the second side in the same order: the compare walks both lists
macro_rules! digest {
    ($m:ident, $count:expr) => {
        (0..$count).map(|k: usize| $m::TableRow {
            name: format!("table_{k:05}"), rows: k as i64, rows_kind: $m::RowsKind::Int, sha_kind: $m::ShaKind::Str,
            sha: format!("{:064x}", k),
        }).collect::<Vec<$m::TableRow>>()
    };
}
macro_rules! cell {
    ($m:ident, $name:expr, $full:expr, $rounds:expr, $n:expr) => {{
        let n: usize = $n;
        match $name {
            "safe_entry" => {
                let paths: Vec<String> = (0..n).map(|k| match k % 4 {
                    0 => format!("attachments/a{k}/b{}.png", k % 97),
                    1 => format!("archive/files/ab/ab{:062x}", k),
                    2 => format!("outcomes/../x{k}"),
                    _ => format!("boards/c{k}/.hidden"),
                }).collect();
                measure($full, $rounds, n, &|| paths.iter().filter(|p| $m::safe_entry(black_box(p), true)).count() as u64);
            }
            "upgrade_name" => {
                let names: Vec<String> = (0..n).map(|k| match k % 3 {
                    0 => format!("lair-backup-20261204-{:06}-format{}-to-{}", k % 1_000_000, 60 + k % 7, 61 + k % 7),
                    1 => format!("lair-backup-20261204-{:06}-format65-to-66-{}", k % 1_000_000, k),
                    _ => format!("lair-backup-2026120-{k}"),
                }).collect();
                measure($full, $rounds, n, &|| names.iter().map(|x| match $m::upgrade_name(black_box(x)) {
                    None => 1,
                    Some(u) => (u.from * 1000 + u.to) as u64,
                }).fold(0, u64::wrapping_add));
            }
            "job_backup_pick" | "job_backup_pick_L" => {
                let dirs = backup_dirs!($m, if $name == "job_backup_pick" { 200 } else { 10_000 });
                let job = JOB.to_string();
                measure($full, $rounds, n, &|| {
                    let mut s = 0u64;
                    for _ in 0..n {
                        s = s.wrapping_add(match $m::job_backup_pick(black_box(&job), 67, black_box(&dirs)) { None => 1, Some(k) => k as u64 + 2 });
                    }
                    s
                });
            }
            "tables_match_L" => {
                let (a, d) = (digest!($m, 1000), digest!($m, 1000));
                measure($full, $rounds, n, &|| {
                    let mut s = 0u64;
                    for _ in 0..n {
                        s += $m::tables_match(black_box(&a), black_box(&d)) as u64;
                    }
                    s
                });
            }
            other => panic!("bad cell {other}"),
        }
    }};
}

fn perf(rounds: usize, full: Option<&str>) {
    let Some(full) = full else {
        for (name, n) in CELLS { println!("{name} {n}"); }
        return;
    };
    let (name, side) = full.rsplit_once('_').unwrap();
    let n = CELLS.iter().find(|c| c.0 == name).unwrap().1;
    if side == "hand" { cell!(hand, name, full, rounds, n) } else { cell!(sol, name, full, rounds, n) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args.get(3).map(|s| s.as_str())),
        _ => panic!("usage: cases <file> | perf <rounds> [cell]"),
    }
}
