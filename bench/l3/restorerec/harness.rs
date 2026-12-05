#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-EU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex, lists `_` (empty) or
// comma-joined, flags 0 / 1. A `String` result is `PruvOwned<u8>` on rs/llvm (run.py fills @OUTIMPL@), a `Vec<i64>`
// result `PruvOwned<i64>`; both are read through `as_slice()`. Judged kinds (judge.mjs prints the same strings):
//   S path archive -> 1/0          U name -> from:to / -1      V id -> 1/0      F dir -> text      X name -> kind:stamp / -1
//   J job format names is_dir has_manifest kinds created created_str updates update_str -> index / -1
//   R at_is_str ok_true outcome -> null / ok:outcome          T is_object has_key kind_is_str -> tagged:defined
// Hand-compared kinds (no Lair judge, README.md "Gaps"): M manifest_code (25 args), Q tables_match, I file_item_ok,
//   Y bytes_sum, P plan_path_ok, D inside_data, A apply_result, B leftover_bits, C leftover_contents, O leftover_order,
//   K remove_code, E restore_outcome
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

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn join(v: &[i64]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }
fn b(w: &str) -> bool { w == "1" }
fn i(w: &str) -> i64 { w.parse().unwrap() }
fn f(x: bool) -> String { (if x { "1" } else { "0" }).to_string() }

macro_rules! lane {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        match w[0] {
            "S" => f($m::safe_entry(&unhex(w[1]), b(w[2]))),
            "U" => { let v = $m::upgrade_name(&unhex(w[1])); if v < 0 { "-1".into() } else { format!("{}:{}", v / 2_147_483_648, v % 2_147_483_648) } }
            "V" => f($m::update_job_id(&unhex(w[1]))),
            "F" => text($m::upgrade_backup_folder(&unhex(w[1]))),
            "X" => { let v = $m::leftover_parse(&unhex(w[1])); if v < 0 { "-1".into() } else { format!("{}:{}", v % 2, v / 2) } }
            "J" => $m::job_backup_pick(&unhex(w[1]), i(w[2]), &texts(w[3]), &ints(w[4]), &ints(w[5]), &texts(w[6]), &texts(w[7]),
                                       &ints(w[8]), &texts(w[9]), &ints(w[10])).to_string(),
            "R" => if !b(w[1]) { "null".into() } else { format!("{}:{}", w[2], $m::restore_outcome(&unhex(w[3]))) },
            "T" => format!("{}:{}", f($m::tag_outcome(b(w[1]), b(w[2]))), f($m::outcome_of(b(w[3])))),
            "M" => $m::manifest_code(i(w[1]), b(w[2]), b(w[3]), &unhex(w[4]), b(w[5]), b(w[6]), &unhex(w[7]), b(w[8]), b(w[9]),
                                     b(w[10]), b(w[11]), &unhex(w[12]), b(w[13]), b(w[14]), i(w[15]), b(w[16]), b(w[17]),
                                     &unhex(w[18]), b(w[19]), i(w[20]), b(w[21]), &unhex(w[22]), b(w[23]), &unhex(w[24]),
                                     b(w[25])).to_string(),
            "Q" => f($m::tables_match(&texts(w[1]), &ints(w[2]), &ints(w[3]), &texts(w[4]), &texts(w[5]), &ints(w[6]), &texts(w[7]))),
            "I" => f($m::file_item_ok(&unhex(w[1]), b(w[2]), &unhex(w[3]), b(w[4]))),
            "Y" => $m::bytes_sum(&ints(w[1])).to_string(),
            "P" => f($m::plan_path_ok(&unhex(w[1]))),
            "D" => f($m::inside_data(&unhex(w[1]), &unhex(w[2]))),
            "A" => $m::apply_result(i(w[1]), b(w[2]), i(w[3]), b(w[4])).to_string(),
            "B" => $m::leftover_bits(&unhex(w[1])).to_string(),
            "C" => $m::leftover_contents(&texts(w[1])).to_string(),
            "O" => join($m::leftover_order(&ints(w[1])).as_slice()),
            "K" => $m::remove_code(&unhex(w[1]), b(w[2]), i(w[3]), b(w[4]), b(w[5]), b(w[6])).to_string(),
            "E" => $m::restore_outcome(&unhex(w[1])).to_string(),
            k => panic!("bad case {k}"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", lane!(hand, &w), lane!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    // safe_entry / upgrade_name: n names; job_backup_pick: n calls over 200 backups
    let paths: Vec<String> = (0..n).map(|k| match k % 4 {
        0 => format!("attachments/a{k}/b{}.png", k % 97),
        1 => format!("archive/files/ab/ab{:062x}", k),
        2 => format!("outcomes/../x{k}"),
        _ => format!("boards/c{k}/.hidden"),
    }).collect();
    let names: Vec<String> = (0..n).map(|k| match k % 3 {
        0 => format!("lair-backup-20261204-{:06}-format{}-to-{}", k % 1_000_000, 60 + k % 7, 61 + k % 7),
        1 => format!("lair-backup-20261204-{:06}-format65-to-66-{}", k % 1_000_000, k),
        _ => format!("lair-backup-2026120-{k}"),
    }).collect();
    let m = 200;
    let job = "0123abcd-0123-4567-89ab-0123456789ab".to_string();
    let bn: Vec<String> = (0..m).map(|k| format!("lair-backup-20261204-{:06}-format{}-to-66", k, 60 + k % 9)).collect();
    let dir: Vec<i64> = (0..m).map(|k| (k % 11 != 0) as i64).collect();
    let hm: Vec<i64> = (0..m).map(|k| (k % 13 != 0) as i64).collect();
    let kinds: Vec<String> = (0..m).map(|k| if k % 17 == 0 { "x".into() } else { "lair-next-records-backup".into() }).collect();
    let created: Vec<String> = (0..m).map(|k| format!("2026-12-{:02}T{:02}:{:02}:00.000Z", 1 + k % 28, k % 24, k % 60)).collect();
    let cs: Vec<i64> = vec![1; m];
    let up: Vec<String> = (0..m).map(|k| if k % 5 == 0 { "other".into() } else { job.clone() }).collect();
    let us: Vec<i64> = vec![1; m];
    let (pp, nn) = (&paths, &names);
    let jb = (&job, &bn, &dir, &hm, &kinds, &created, &cs, &up, &us);
    macro_rules! pick { ($m:ident) => {{ let (j, a, b2, c2, d, e, g, h, k2) = jb; let mut s = 0i64;
        for _ in 0..n { s += $m::job_backup_pick(black_box(j), 66, a, b2, c2, d, e, g, h, k2); } s as u64 }}; }
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("safe_entry_hand", Box::new(move || pp.iter().filter(|p| hand::safe_entry(black_box(p), true)).count() as u64)),
        ("safe_entry_pruv", Box::new(move || pp.iter().filter(|p| sol::safe_entry(black_box(p), true)).count() as u64)),
        ("upgrade_name_hand", Box::new(move || nn.iter().map(|x| hand::upgrade_name(black_box(x)) as u64).fold(0, u64::wrapping_add))),
        ("upgrade_name_pruv", Box::new(move || nn.iter().map(|x| sol::upgrade_name(black_box(x)) as u64).fold(0, u64::wrapping_add))),
        ("job_backup_pick_hand", Box::new(move || pick!(hand))),
        ("job_backup_pick_pruv", Box::new(move || pick!(sol))),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut s = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            s = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{s}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
