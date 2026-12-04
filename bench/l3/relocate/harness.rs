#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-ED harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> plan|disp <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A case line is `C` + the tokens run.py's harness_line
// writes (README.md "Entries"); bools are 0/1, a list is `_` (empty) or comma-joined, texts are `x` + UTF-8 hex. The
// output is `<rel>|<busy>|<code>|<nf>|<pa>|<keep>|<after>|<disp>|<undo>` as judge.mjs prints it (nf / keep / after are
// `-` when the plan is refused; pa is the projectAfterMove value in hex or `~` for undefined).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }

#[derive(Default, Clone)]
struct In {
    // relocatable
    has_workspace: bool, restart: bool, active: bool, preparing: bool, sess_no_folder: bool, folder_code: i64,
    // busy
    present: bool, term_state: i64, any_running: bool, has_run: bool, main_applying: bool, any_lock: bool,
    any_scheduled: bool, hold_admin: Vec<i64>, hold_within: Vec<i64>,
    // plan
    has_worktree: bool, req_no_folder: bool, has_path: bool, path_is_no_folder: bool, target_ok: bool, target: String,
    project_path: String, has_expect: bool, expect_from: String, has_undo: bool, undo_of: String, has_last: bool,
    last_id: String, last_to: String, last_from: String, last_from_no_folder: bool, root_within: bool,
    policy_found: bool, checked_code: i64, arg_kind: i64, arg_known: bool,
    // project_after
    has_arg: bool, arg_is_null: bool, arg: String, found: bool, found_id: String, current_present: bool, current: String,
    // commit
    n_relocs: i64, n_turns: i64,
    // dispatched
    turn_ids: Vec<String>, pending: Vec<i64>, turn_query: String,
}

macro_rules! out {
    ($m:ident, $x:expr) => {{
        let x: &In = &$x;
        let code = $m::plan_code(x.present, x.term_state, x.any_running, x.has_run, x.main_applying, x.any_lock,
            x.any_scheduled, &x.hold_admin, &x.hold_within, x.has_worktree, x.sess_no_folder, x.folder_code,
            x.req_no_folder, x.has_path, x.path_is_no_folder, x.target_ok, &x.target, &x.project_path, x.has_expect,
            &x.expect_from, x.has_undo, &x.undo_of, x.has_last, &x.last_id, &x.last_to, &x.last_from,
            x.last_from_no_folder, x.root_within, x.policy_found, x.checked_code, x.arg_kind, x.arg_known);
        let pa = match $m::project_after(x.has_arg, x.arg_is_null, x.found, &x.found_id, x.current_present, &x.current) {
            0 => hx(&x.arg), 2 => hx(&x.found_id), 3 => hx(&x.current), _ => "~".to_string() };
        let nf = $m::plan_no_folder(x.req_no_folder, x.has_path, x.path_is_no_folder);
        let (nf, keep, after) = if code == 0 {
            ((nf as i64).to_string(), $m::relocations_keep(x.n_relocs).to_string(), $m::after_turn(x.n_turns).to_string())
        } else { ("-".into(), "-".into(), "-".into()) };
        format!("{}|{}|{}|{}|{}|{}|{}|{}|{}",
            $m::relocatable(x.has_workspace, x.restart, x.active, x.preparing, x.sess_no_folder, x.folder_code) as i64,
            $m::busy_reason(x.present, x.term_state, x.any_running, x.has_run, x.main_applying, x.any_lock,
                            x.any_scheduled, &x.hold_admin, &x.hold_within),
            code, nf, pa, keep, after,
            $m::dispatched(&x.turn_ids, &x.pending, &x.turn_query) as i64,
            if !x.has_undo { "-".to_string() } else {
                ($m::undo_matches(x.has_last, &x.last_id, &x.undo_of, &x.project_path, &x.last_to, &x.target,
                                  &x.last_from, $m::plan_no_folder(x.req_no_folder, x.has_path, x.path_is_no_folder),
                                  x.last_from_no_folder) as i64).to_string() })
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "C", "bad case {line}");
    assert_eq!(w.len(), 49, "bad case {line}");
    let b = |i: usize| w[i] == "1";
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    let t = |i: usize| unhex(w[i]);
    let x = In {
        has_workspace: b(1), restart: b(2), active: b(3), preparing: b(4), sess_no_folder: b(5), folder_code: n(6),
        present: b(7), term_state: n(8), any_running: b(9), has_run: b(10), main_applying: b(11), any_lock: b(12),
        any_scheduled: b(13), hold_admin: ints(w[14]), hold_within: ints(w[15]),
        has_worktree: b(16), req_no_folder: b(17), has_path: b(18), path_is_no_folder: b(19), target_ok: b(20),
        target: t(21), project_path: t(22), has_expect: b(23), expect_from: t(24), has_undo: b(25), undo_of: t(26),
        has_last: b(27), last_id: t(28), last_to: t(29), last_from: t(30), last_from_no_folder: b(31),
        root_within: b(32), policy_found: b(33), checked_code: n(34), arg_kind: n(35), arg_known: b(36),
        has_arg: b(37), arg_is_null: b(38), arg: t(39), found: b(40), found_id: t(41), current_present: b(42),
        current: t(43), n_relocs: n(44), n_turns: n(45), turn_ids: texts(w[46]), pending: ints(w[47]),
        turn_query: t(48),
    };
    format!("{}\t{}", out!(hand, x), out!(sol, x))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n planMove calls over one shared request shape: 64 write holds all of kind admin, none over the folder (the walk runs
// through all 64), a request to an absolute folder under the workspace with expectFrom and undoOf set and matching, so
// every check runs and the plan goes ahead. Paths are /Users/<x>/Projects/<uuid> as Lair sees them.
fn plans(n: usize) -> Vec<In> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..n).map(|i| {
        let from = format!("/Users/me/Projects/{}", uuid(i as u64));
        let to = format!("/Users/me/Projects/{}", uuid(xs(&mut s)));
        let id = uuid(xs(&mut s));
        In { present: true, hold_admin: vec![1; 64], hold_within: vec![0; 64], has_path: true, target_ok: true,
             target: from.clone(), project_path: to.clone(), has_expect: true, expect_from: to.clone(), has_undo: true,
             undo_of: id.clone(), has_last: true, last_id: id, last_to: to, last_from: from, root_within: true,
             arg_kind: 2, arg_known: true, ..Default::default() }
    }).collect()
}

// n turns with uuid ids, every 7th still pending; 100 queries per round: ids of turns spread over the list and misses.
fn turns(n: usize) -> (Vec<String>, Vec<i64>, Vec<String>) {
    let ids: Vec<String> = (0..n).map(|i| uuid(i as u64 + 7)).collect();
    let pending: Vec<i64> = (0..n).map(|i| (i % 7 == 3) as i64).collect();
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let qs = (0..100).map(|k| if k % 10 == 9 { uuid(1 << 40 | k) } else { ids[(xs(&mut s) % n as u64) as usize].clone() })
        .collect();
    (ids, pending, qs)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn run_pair(rounds: usize, n: usize, lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)>) {
    // hand and Pruv alternate round by round, the first one flipping each round (folderorder's note: the second lane
    // of a back-to-back pair ran 2-3x slower whichever code it was).
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut check = [0u64, 0u64];
    for (k, (_, f)) in lanes.iter().enumerate() { check[k] = black_box(f()); }
    for r in 0..rounds {
        for s in 0..2 {
            let k = (r + s) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            check[k] = black_box((lanes[k].1)());
            times[k].push(t.elapsed().as_nanos());
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for k in 0..2 {
        let m = median(std::mem::take(&mut times[k]));
        println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
            lanes[k].0, m as f64 / n as f64, allocs[k] / rounds as u64, check[k]);
    }
}

macro_rules! plan_lane {
    ($m:ident, $xs:expr) => {{
        let xs: &Vec<In> = $xs;
        Box::new(move || {
            let mut sum = 0u64;
            for x in black_box(xs).iter() {
                sum = sum.wrapping_mul(31).wrapping_add($m::plan_code(x.present, x.term_state, x.any_running, x.has_run,
                    x.main_applying, x.any_lock, x.any_scheduled, &x.hold_admin, &x.hold_within, x.has_worktree,
                    x.sess_no_folder, x.folder_code, x.req_no_folder, x.has_path, x.path_is_no_folder, x.target_ok,
                    &x.target, &x.project_path, x.has_expect, &x.expect_from, x.has_undo, &x.undo_of, x.has_last,
                    &x.last_id, &x.last_to, &x.last_from, x.last_from_no_folder, x.root_within, x.policy_found,
                    x.checked_code, x.arg_kind, x.arg_known) as u64 + 1);
            }
            sum
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}

macro_rules! disp_lane {
    ($m:ident, $t:expr) => {{
        let t: &(Vec<String>, Vec<i64>, Vec<String>) = $t;
        Box::new(move || {
            let t = black_box(t);
            t.2.iter().fold(0u64, |a, q| a.wrapping_mul(3).wrapping_add($m::dispatched(&t.0, &t.1, q) as u64 + 1))
        }) as Box<dyn Fn() -> u64 + '_>
    }};
}

fn perf(rounds: usize, cell: &str, n: usize) {
    match cell {
        "plan" => {
            let xs = plans(n);
            run_pair(rounds, n, vec![("plan_hand", plan_lane!(hand, &xs)), ("plan_pruv", plan_lane!(sol, &xs))]);
        }
        "disp" => {
            let t = turns(n);
            run_pair(rounds, n, vec![("disp_hand", disp_lane!(hand, &t)), ("disp_pruv", disp_lane!(sol, &t))]);
        }
        _ => panic!("cell plan|disp"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> plan|disp <n>"),
    }
}
