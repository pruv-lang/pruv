#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-EE / LMAP-ZH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> [lane n]` times both lanes
// (`lane n` = one cell, for a per-process max RSS). One harness serves rs/rust and rs/llvm.
// The case lines are packets (small integers, hex texts); they turn into the lane's enums / records only here.
// `boot!` is the host glue of recoverDelegationsAtBoot (README "Host"): it walks the records in the TS order and writes the
// fields from what the entries return; the same glue runs on both lanes, only the entries differ.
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn opt_text(&mut self) -> Option<String> { let set = self.flag(); let raw = unhex(self.next()); if set { Some(raw) } else { None } }
    fn ints(&mut self) -> Vec<i64> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(|v| v.parse().unwrap()).collect() } }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
}

const STATUS: [&str; 9] = ["running", "completed", "failed", "timeout", "stopped", "interrupted", "unknown", "preparing", "weird"];
const STAGE: [&str; 6] = ["preparing", "writing", "done", "partial", "failed", "interrupted"];
const END: [&str; 7] = ["ok", "failed", "timeout", "stopped", "interrupted", "unknown", "reap-failed"];

// `bytes:fnv32` of a text (judge.mjs `h`)
fn h(s: &str) -> String {
    let mut x: u32 = 2166136261;
    for &b in s.as_bytes() { x = (x ^ b as u32).wrapping_mul(16777619); }
    format!("{}:{x:08x}", s.len())
}
fn units(s: &str) -> usize { s.encode_utf16().count() }
fn args_h(a: &Option<Vec<String>>) -> String { match a { None => "-".into(), Some(v) => h(&v.join("\u{1}")) } }

// the lane's enum from the packet code
macro_rules! status {
    ($m:ident, $c:expr) => {
        match $c {
            0 => $m::Status::Running, 1 => $m::Status::Completed, 2 => $m::Status::Failed, 3 => $m::Status::Timeout,
            4 => $m::Status::Stopped, 5 => $m::Status::Interrupted, 6 => $m::Status::Unknown, 7 => $m::Status::Preparing,
            // an unknown status string ("weird", A cases only): not a live attempt
            _ => $m::Status::Completed,
        }
    };
}
macro_rules! status_code {
    ($m:ident, $s:expr) => {
        match $s {
            $m::Status::Running => 0i64, $m::Status::Completed => 1, $m::Status::Failed => 2, $m::Status::Timeout => 3,
            $m::Status::Stopped => 4, $m::Status::Interrupted => 5, $m::Status::Unknown => 6, $m::Status::Preparing => 7,
        }
    };
}
macro_rules! end_code {
    ($m:ident, $e:expr) => {
        match $e {
            $m::RunEnd::Ok => 0i64, $m::RunEnd::Failed => 1, $m::RunEnd::Timeout => 2, $m::RunEnd::Stopped => 3,
            $m::RunEnd::Interrupted => 4, $m::RunEnd::Unknown => 5,
        }
    };
}
macro_rules! redact {
    ($m:ident, $t:expr, $keys:expr, $esc:expr) => { $m::redact_provider_keys($t, $keys, $esc).as_str().to_string() };
}
// redactedWire: every string arg redacted
macro_rules! redacted_wire {
    ($m:ident, $a:expr, $keys:expr, $esc:expr) => {
        $a.iter().map(|v| redact!($m, v, $keys, $esc)).collect::<Vec<String>>()
    };
}
// recordOutputFileError: (saved text, kept meta args)
macro_rules! record_output_file_error {
    ($m:ident, $raw:expr, $i18n:expr, $keys:expr, $esc:expr) => {{
        let raw: &str = $raw;
        let i18n: Option<Vec<String>> = $i18n;
        let saved = $m::output_file_error(raw, $keys, $esc).as_str().to_string();
        let same = redact!($m, raw, $keys, $esc) == raw;
        let meta = match $m::wire_keep(i18n.is_some(), units(raw), same) {
            $m::WireKeep::Keep => i18n,
            $m::WireKeep::Redact => i18n.map(|a| redacted_wire!($m, a, $keys, $esc)),
            $m::WireKeep::Drop => None,
        };
        (saved, meta)
    }};
}

// One delegation record as host fields (run.py item_tokens order).
#[derive(Clone)]
struct It {
    id: String, status: i64, mode: i64, delivered: bool, rq: bool, rn: bool, intr: bool, corrected: bool, cd: bool,
    ma_state: i64, ma_by: i64, rf: [bool; 6], stop: i64, reaped: bool, code_zero: bool, has_code: bool, has_signal: bool,
    ferr: Option<String>, has_i18n: bool, i18n_args: Vec<String>, pid_present: bool, pid_gone: bool, item_stop: i64,
    run_att: Vec<String>, run_end: Vec<i64>, has_write: bool, op_ids: Vec<String>, op_stage: Vec<i64>,
    att_ids: Vec<String>, att_status: Vec<i64>,
}
fn parse_it(t: &mut Toks) -> It {
    It {
        id: t.text(), status: t.int(), mode: t.int(), delivered: t.flag(), rq: t.flag(), rn: t.flag(), intr: t.flag(),
        corrected: t.flag(), cd: t.flag(), ma_state: t.int(), ma_by: t.int(),
        rf: [t.flag(), t.flag(), t.flag(), t.flag(), t.flag(), t.flag()], stop: t.int(), reaped: t.flag(),
        code_zero: t.flag(), has_code: t.flag(), has_signal: t.flag(), ferr: t.opt_text(), has_i18n: t.flag(),
        i18n_args: t.texts(), pid_present: t.flag(), pid_gone: t.flag(), item_stop: t.int(), run_att: t.texts(),
        run_end: t.ints(), has_write: t.flag(), op_ids: t.texts(), op_stage: t.ints(), att_ids: t.texts(),
        att_status: t.ints(),
    }
}
fn parse_b(t: &mut Toks) -> Vec<It> { let n = t.int(); (0..n).map(|_| parse_it(t)).collect() }

fn dots(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(".") } }

// recoverDelegationsAtBoot on one lane: `touched|holds|writes|items` (judge.mjs encoding)
macro_rules! boot {
    ($m:ident, $items:expr, $keys:expr, $esc:expr) => {{
        let mut d: Vec<It> = $items;
        let n = d.len();
        let view = |d: &Vec<It>| -> Vec<$m::Item> {
            d.iter().map(|x| $m::Item {
                status: status!($m, x.status),
                mode: match x.mode { 1 => $m::Mode::Write, 2 => $m::Mode::Command, _ => $m::Mode::Worker },
                delivered: x.delivered, restart_queued: x.rq, restart_notice: x.rn, interruption: x.intr,
                corrected: x.corrected, corr_delivered: x.cd,
            }).collect()
        };
        let mut reason = vec![0i64; n];
        let mut process = vec![0i64; n];
        let mut err = vec![0i64; n];
        let mut ofe: Vec<Option<(String, Option<Vec<String>>)>> = vec![None; n];
        let stale = $m::stale(&view(&d));
        let mut touched = false;
        for &i in stale.iter() {
            touched = true;
            let x = &mut d[i];
            let end = if x.mode == 2 {
                let has = $m::result_usable(x.rf[0], x.rf[1], x.rf[2], x.rf[3], x.rf[4], x.rf[5]);
                let p = $m::command_end(&$m::EndFacts {
                    has_result: has, pid_present: x.pid_present, pid_gone: x.pid_gone,
                    stop: match x.stop { 1 => Some($m::StopReason::Stop), 2 => Some($m::StopReason::Disconnect), _ => None },
                    reaped: x.reaped,
                    item_stop: match x.item_stop { 1 => $m::ItemStop::Closing, 2 => $m::ItemStop::Timeout, _ => $m::ItemStop::Other },
                    code_zero: x.code_zero,
                });
                if has {
                    if let Some(raw) = &x.ferr {
                        // readCommandResult: fileError redacted and cut, its meta redacted; then recordOutputFileError
                        let read = $m::output_file_error(raw, $keys, $esc).as_str().to_string();
                        let meta = if x.has_i18n && units(raw) <= 1000 {
                            Some(redacted_wire!($m, x.i18n_args, $keys, $esc))
                        } else {
                            None
                        };
                        ofe[i] = Some(record_output_file_error!($m, &read, meta, $keys, $esc));
                    }
                    if p.status != $m::Status::Interrupted && p.status != $m::Status::Unknown {
                        let e = $m::end_error(p.status == $m::Status::Failed, x.has_code, x.has_signal, x.reaped);
                        let first = match e.ending {
                            None => 0, Some($m::Ending::ExitCode) => 1, Some($m::Ending::Signal) => 2,
                            Some($m::Ending::UnknownSignal) => 3,
                        };
                        err[i] = first + if e.not_reaped { 4 } else { 0 };
                    }
                }
                p
            } else {
                $m::worker_unknown(x.pid_present, x.pid_gone)
            };
            x.status = status_code!($m, end.status);
            if end.app_exit { x.intr = true; }
            reason[i] = match end.reason {
                None => 0, Some($m::UnknownReason::FileMissingGone) => 1, Some($m::UnknownReason::FileMissingUnchecked) => 2,
                Some($m::UnknownReason::NotReaped) => 3, Some($m::UnknownReason::Worker) => 4,
                Some($m::UnknownReason::WorkerGone) => 5, Some($m::UnknownReason::WorkerUnchecked) => 6,
            };
            process[i] = match end.process { None => 0, Some($m::ProcessState::Gone) => 1, Some($m::ProcessState::Unchecked) => 2 };
            let k = x.run_end.len();
            if let Some(e) = $m::close_last_run(end.status, k > 0, k > 0 && x.run_end[k - 1] >= 0) {
                x.run_end[k - 1] = end_code!($m, e);
            }
        }
        for &i in $m::clear_corrections(&view(&d)).iter() {
            d[i].corrected = false;
            d[i].cd = false;
            touched = true;
        }
        let notices = $m::notice_groups(&view(&d), &stale);
        for i in 0..n {
            if notices[i] == $m::Notice::Quiet { continue; }
            if d[i].status == 5 || d[i].status == 6 { d[i].rn = true; }
            d[i].rq = true;
            touched = true;
        }
        let mut holds: Vec<String> = Vec::new();
        for (gcode, group) in [$m::Notice::Interrupted, $m::Notice::Restored, $m::Notice::Unknown].into_iter().enumerate() {
            let ids: Vec<String> = (0..n).filter(|&i| notices[i] == group).map(|i| d[i].id.clone()).collect();
            if !ids.is_empty() { holds.push(format!("{gcode}:{}", ids.join(","))); }
        }
        let corr = $m::correction_ids(&view(&d), &notices);
        if !corr.is_empty() {
            let cids: Vec<String> = corr.iter().map(|&i| d[i].id.clone()).collect();
            for &i in corr.iter() { if d[i].status == 5 { d[i].rn = true; } }
            // hold group 3 is Notice::Corrected
            holds.push(format!("3:{}", cids.join(",")));
        }
        let applies: Vec<$m::ApplyFacts> = d.iter().map(|x| $m::ApplyFacts {
            state: match x.ma_state { -1 => $m::MainApply::Absent, 0 => $m::MainApply::Scheduled, _ => $m::MainApply::Other },
            by: match x.ma_by { 0 => $m::ApplyBy::User, 1 => $m::ApplyBy::Auto, _ => $m::ApplyBy::Other },
        }).collect();
        for &i in $m::clear_main_apply(&applies).iter() {
            d[i].ma_state = -1;
            touched = true;
        }
        let mut writes: Vec<String> = Vec::new();
        for i in 0..n {
            let x = &mut d[i];
            if x.mode != 1 || !x.has_write { continue; }
            let stages: Vec<$m::OpStage> = x.op_stage.iter().map(|&s| match s {
                0 => $m::OpStage::Preparing, 1 => $m::OpStage::Writing, _ => $m::OpStage::Other,
            }).collect();
            let mut op_out: Vec<String> = Vec::new();
            for (k, &o) in $m::interrupt_ops(&stages).iter().enumerate() {
                let was_writing = match o { $m::OpChange::Keep => continue, $m::OpChange::WasPreparing => 0, $m::OpChange::WasWriting => 1 };
                op_out.push(format!("{}~{was_writing}", x.op_ids[k]));
                x.op_stage[k] = 5;
                touched = true;
            }
            let atts: Vec<$m::Status> = x.att_status.iter().map(|&s| status!($m, s)).collect();
            let mut att_out: Vec<String> = Vec::new();
            for &k in $m::live_attempts(status!($m, x.status), &atts).iter() {
                x.att_status[k] = 5;
                touched = true;
                if let Some(r) = $m::last_attempt_run(&x.run_att, &x.att_ids[k]) {
                    if x.run_end[r] < 0 { x.run_end[r] = end_code!($m, $m::run_end_of($m::Status::Interrupted)); }
                }
                att_out.push(x.att_ids[k].clone());
            }
            if op_out.is_empty() && att_out.is_empty() { continue; }
            writes.push(format!("{}:{}:{}", x.id, att_out.join(","), op_out.join(",")));
        }
        let items: Vec<String> = (0..n).map(|i| {
            let x = &d[i];
            let f = match &ofe[i] { None => "-".to_string(), Some((t, a)) => format!("{}~{}", h(t), args_h(a)) };
            let w = x.mode == 1 && x.has_write;
            format!("{}/{}/{}/{}/{}{}/{}{}/{}/{}/{}/{}/{}/{}", STATUS[x.status as usize], x.intr as i64, reason[i], process[i],
                x.rn as i64, x.rq as i64, x.corrected as i64, x.cd as i64, (x.ma_state >= 0) as i64, err[i], f,
                dots(x.run_end.iter().map(|&e| if e < 0 { "-".to_string() } else { END[e as usize].to_string() }).collect()),
                dots(if w { x.op_stage.iter().map(|&s| STAGE[s as usize].to_string()).collect() } else { vec![] }),
                dots(if w { x.att_status.iter().map(|&s| STATUS[s as usize].to_string()).collect() } else { vec![] }))
        }).collect();
        let l = |v: Vec<String>| if v.is_empty() { "_".to_string() } else { v.join(";") };
        format!("{}|{}|{}|{}", touched as i64, l(holds), l(writes), items.join(" "))
    }};
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "A" => ($m::attempt_live(status!($m, t.int())) as i64).to_string(),
            "E" => {
                let keys = t.texts();
                let esc = t.texts();
                let raw = t.text();
                let has = t.flag();
                let args = t.texts();
                let (saved, meta) = record_output_file_error!($m, &raw, if has { Some(args) } else { None }, &keys, &esc);
                format!("{}~{}", h(&saved), args_h(&meta))
            }
            "C" => {
                let keys = t.texts();
                let esc = t.texts();
                let raw = t.text();
                if raw.is_empty() {
                    "-1".to_string()
                } else {
                    let one = h($m::end_error_text(&raw, &keys, &esc).as_str());
                    format!("{one}/{one}/{one}")
                }
            }
            "T" => {
                let keys = t.texts();
                let esc = t.texts();
                let tail = t.opt_text();
                let flag = match t.int() { 0 => Some(false), 1 => Some(true), _ => None };
                let file_tail = t.text();
                let (text, cut) = match &tail {
                    Some(s) => (s.as_str(), $m::tail_cut(flag, units(s))),
                    None => (file_tail.as_str(), $m::tail_cut(None, units(&file_tail))),
                };
                let kept = $m::command_tail(text, cut, &keys, &esc).as_str().to_string();
                if kept.is_empty() { "-".to_string() } else { h(&kept) }
            }
            "L" => {
                let runs = t.texts();
                let id = t.text();
                $m::last_attempt_run(&runs, &id).map_or("-1".to_string(), |k| k.to_string())
            }
            "B" => {
                let keys = t.texts();
                let esc = t.texts();
                let items = parse_b(&mut t);
                boot!($m, items, &keys, &esc)
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> i64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) % n) as i64 } }

// one random item as codes: status, mode, delivered, queued, notice, interruption, stale
fn notice_input(n: usize, seed: u64) -> Vec<[i64; 7]> {
    let mut r = Rng(seed);
    (0..n).map(|_| [r.next(7), r.next(3), (r.next(3) == 0) as i64, (r.next(5) == 0) as i64, r.next(2), r.next(2), r.next(2)]).collect()
}
fn runs_input(n: usize, seed: u64) -> (Vec<String>, Vec<String>) {
    let mut r = Rng(seed);
    let ids: Vec<String> = (0..n).map(|_| format!("att-{}", r.next(64))).collect();
    // probes: present ids (found from the back) and absent ones (a full walk)
    let probes: Vec<String> = (0..16).map(|k| if k % 4 == 0 { "absent".to_string() } else { format!("att-{}", r.next(64)) }).collect();
    (ids, probes)
}
// `len` bytes of log-like ASCII lines with one of the 8 keys about every 500 bytes
struct Redact { keys: Vec<String>, escaped: Vec<String>, text: String }
fn redact_input(len: usize, seed: u64) -> Redact {
    let mut r = Rng(seed);
    let keys: Vec<String> = (0..8).map(|k| format!("sk-test-{k}-{:016x}", r.next(1 << 40))).collect();
    let mut text = String::new();
    while text.len() < len {
        for _ in 0..60 { text.push((b'a' + r.next(26) as u8) as char); }
        text.push('\n');
        if r.next(8) == 0 { text.push_str(&keys[r.next(8) as usize]); }
    }
    text.truncate(len);
    Redact { keys, escaped: Vec::new(), text }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Cell = (String, String, usize, Box<dyn Fn() -> u64>);
macro_rules! lanes {
    ($m:ident, $tag:literal, $nm:expr, $nl:expr, $runs:expr, $em:expr, $tl:expr) => {{
        let runs: &'static (Vec<String>, Vec<String>) = $runs;
        let em: &'static Redact = $em;
        let tl: &'static Redact = $tl;
        let ng = |x: &'static Vec<[i64; 7]>, calls: usize| -> Box<dyn Fn() -> u64> {
            let items: Vec<$m::Item> = x.iter().map(|v| $m::Item {
                status: status!($m, v[0]),
                mode: match v[1] { 1 => $m::Mode::Write, 2 => $m::Mode::Command, _ => $m::Mode::Worker },
                delivered: v[2] != 0, restart_queued: v[3] != 0, restart_notice: v[4] != 0, interruption: v[5] != 0,
                corrected: false, corr_delivered: false,
            }).collect();
            let stale: Vec<usize> = (0..x.len()).filter(|&i| x[i][6] != 0).collect();
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..calls {
                    let g = $m::notice_groups(black_box(&items), &stale);
                    sum += g.iter().map(|&q| match q {
                        $m::Notice::Interrupted => 1u64, $m::Notice::Restored => 2, $m::Notice::Unknown => 3,
                        $m::Notice::Corrected => 4, $m::Notice::Quiet => 0,
                    }).sum::<u64>();
                }
                sum
            })
        };
        let v: Vec<Cell> = vec![
            (format!("notice_groups_{}", $tag), "1000".into(), 1000, ng($nm, 1000)),
            (format!("notice_groups_{}", $tag), "100000".into(), 10, ng($nl, 10)),
            (format!("last_attempt_run_{}", $tag), "10000".into(), 1600, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..100 {
                    for p in runs.1.iter() {
                        sum += $m::last_attempt_run(black_box(&runs.0), p).map_or(0, |k| k as u64 + 1);
                    }
                }
                sum
            })),
            (format!("output_file_error_{}", $tag), "4096".into(), 200, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..200 {
                    sum += $m::output_file_error(black_box(&em.text), &em.keys, &em.escaped).as_str().len() as u64;
                }
                sum
            })),
            (format!("command_tail_{}", $tag), "20000".into(), 40, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..40 {
                    sum += $m::command_tail(black_box(&tl.text), true, &tl.keys, &tl.escaped).as_str().len() as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, only: Option<&str>, only_n: Option<&str>) {
    let nm: &'static Vec<[i64; 7]> = Box::leak(Box::new(notice_input(1000, 7)));
    let nl: &'static Vec<[i64; 7]> = Box::leak(Box::new(notice_input(100000, 11)));
    let runs: &'static (Vec<String>, Vec<String>) = Box::leak(Box::new(runs_input(10000, 13)));
    let em: &'static Redact = Box::leak(Box::new(redact_input(4096, 17)));
    let tl: &'static Redact = Box::leak(Box::new(redact_input(20000, 19)));
    let all: Vec<Cell> = lanes!(hand, "hand", nm, nl, runs, em, tl).into_iter().zip(lanes!(sol, "pruv", nm, nl, runs, em, tl))
        .flat_map(|(h, p)| [h, p]).collect();
    for (name, n, calls, f) in all.iter() {
        if only.is_some_and(|o| o != name) || only_n.is_some_and(|o| o != n) { continue; }
        black_box(f());
        let mut times = Vec::with_capacity(rounds);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let live = LIVE.load(Ordering::Relaxed);
        PEAK.store(live, Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let peak = PEAK.load(Ordering::Relaxed) - live;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args.get(3).map(|s| s.as_str()), args.get(4).map(|s| s.as_str())),
        _ => panic!("usage: cases <file> | perf <rounds> [lane n]"),
    }
}
