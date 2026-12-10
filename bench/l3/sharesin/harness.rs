// Test harness of bench/l3/sharesin (Lair dc75b4738): turns the judge's wire into the typed arguments of
// hand/sharesin.rs and the generated Pruv module (same types on rs/rust and rs/llvm), maps the typed results
// back to numbers for the judge, and runs the perf smoke. Wire codes exist only here.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs, hint::black_box, time::Instant};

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
static COUNTER: Counting = Counting;

#[path = "hand/sharesin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }

    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn strings(&mut self) -> Vec<String> {
        (0..self.int()).map(|_| self.string()).collect()
    }

    // present flag, then the text
    fn optional(&mut self) -> Option<String> {
        let present = self.flag();
        let value = self.string();
        if present { Some(value) } else { None }
    }
}

macro_rules! cases {
    ($module:ident, $input:expr) => {{
        use $module::*;
        macro_rules! code {
            ($result:expr) => {
                match $result { Ok(()) => 0, Err(fail) => fail as i64 + 1 }
            };
        }
        for line in $input.lines() {
            let mut w = Wire(line.split_whitespace());
            let op = w.0.next().unwrap();
            macro_rules! text {
                () => {{
                    let tag = w.int();
                    let value = w.string();
                    match tag { 0 => TextField::Absent, 1 => TextField::Text(value), _ => TextField::Other }
                }};
            }
            macro_rules! shape {
                () => {
                    match w.int() { 0 => ListShape::Absent, 1 => ListShape::NotArray, _ => ListShape::Array }
                };
            }
            macro_rules! yes {
                () => {
                    match w.int() { 0 => TrueField::Absent, 1 => TrueField::True, _ => TrueField::Other }
                };
            }
            macro_rules! boolean {
                () => {
                    match w.int() { 0 => BoolField::Absent, 1 => BoolField::Bool, _ => BoolField::Other }
                };
            }
            macro_rules! kind {
                () => {
                    match w.int() {
                        0 => FieldType::Absent, 1 => FieldType::Text, 2 => FieldType::Number,
                        3 => FieldType::Object, _ => FieldType::Other,
                    }
                };
            }
            macro_rules! copy {
                () => {{
                    let tag = w.int();
                    let base = match w.int() { 0 => Base::Number, 1 => Base::Text, _ => Base::Other };
                    let depth = w.flag();
                    match tag { 0 => CopyField::Absent, 1 => CopyField::Copy(base, depth), _ => CopyField::Other }
                }};
            }
            macro_rules! records {
                () => {
                    (0..w.int()).map(|_| PaneRecord {
                        object: w.flag(), id: w.optional(), name: kind!(), layout: kind!(), auto: kind!(), copy: copy!(),
                    }).collect::<Vec<_>>()
                };
            }
            match op {
                "audit-id-ok" => println!("{}", audit_id_ok(&w.string())),
                "share-preview" => {
                    let object = w.flag();
                    let session = text!();
                    let turns_shape = shape!();
                    let turns = w.strings();
                    let turns_len = w.int() as usize;
                    let files_shape = shape!();
                    let files: Vec<_> = (0..w.int()).map(|_| ShareFile {
                        object: w.flag(), turn: w.optional(), path: w.optional(), now: yes!(),
                    }).collect();
                    let files_len = w.int() as usize;
                    println!("{}", code!(share_preview(object, &session, turns_shape, &turns, turns_len,
                        files_shape, &files, files_len)));
                }
                "share-create" => {
                    let object = w.flag();
                    let draft = text!();
                    let tag = w.int();
                    let value = w.int();
                    let integer = w.flag();
                    let days = match tag {
                        0 => DaysField::Absent, 1 => DaysField::Number(value, integer), _ => DaysField::Other,
                    };
                    let mask = boolean!();
                    let confirm = yes!();
                    let verdict = code!(share_create(object, &draft, days, mask, confirm));
                    let device = w.string();
                    println!("[{},{}]", verdict, verdict == 0 && audit_id_ok(&device));
                }
                "share-list" => {
                    let object = w.flag();
                    println!("{}", code!(share_list(object, &text!())));
                }
                "share-revoke" => {
                    let object = w.flag();
                    let verdict = code!(share_revoke(object, &text!()));
                    let device = w.string();
                    println!("[{},{}]", verdict, verdict == 0 && audit_id_ok(&device));
                }
                // Lair's reader for this kind takes no field and always answers: nothing to decide.
                "pane-sets-read" => println!("0"),
                "pane-copy" => println!("{}", code!(pane_copy(copy!()))),
                "pane-sets-import" => {
                    let object = w.flag();
                    let shape = shape!();
                    let records = records!();
                    println!("{}", code!(pane_sets_import(object, shape, &records)));
                }
                "pane-sets-save" => {
                    let object = w.flag();
                    let upsert = shape!();
                    let records = records!();
                    let removed_shape = shape!();
                    let removed = w.strings();
                    let order_shape = shape!();
                    let order = w.strings();
                    let revision = match w.int() {
                        0 => RevisionField::Absent, 1 => RevisionField::Finite, _ => RevisionField::Other,
                    };
                    println!("{}", code!(pane_sets_save(object, upsert, &records, removed_shape, &removed,
                        order_shape, &order, revision)));
                }
                "transfer-export" => {
                    let object = w.flag();
                    let selection = w.optional().and_then(|s| selection_of(&s));
                    let all = w.flag();
                    let shape = shape!();
                    let items = w.strings();
                    let primary = text!();
                    let git = boolean!();
                    let export_id = text!();
                    let children = boolean!();
                    println!("{}", code!(transfer_export(object, selection, all, shape, &items, &primary, git,
                        &export_id, children)));
                }
                "transfer-inspect" => {
                    let object = w.flag();
                    let package = text!();
                    let target = text!();
                    println!("{}", code!(transfer_inspect(object, &package, &target)));
                }
                "transfer-discard" => {
                    let object = w.flag();
                    let package = text!();
                    let side = w.optional().and_then(|s| side_of(&s));
                    println!("{}", code!(transfer_discard(object, &package, side)));
                }
                "transfer-export-cancel" => {
                    let object = w.flag();
                    println!("{}", code!(transfer_export_cancel(object, &text!())));
                }
                "transfer-undo" => {
                    let object = w.flag();
                    println!("{}", code!(transfer_undo(object, &text!())));
                }
                "transfer-skill-candidates" => {
                    let object = w.flag();
                    println!("{}", code!(transfer_skill_candidates(object, &text!())));
                }
                "transfer-apply" => {
                    let object = w.flag();
                    let package = text!();
                    let shape = shape!();
                    let choices: Vec<_> = (0..w.int()).map(|_| Choice {
                        object: w.flag(), key: w.optional(), value: w.optional(),
                    }).collect();
                    let confirmed = yes!();
                    let board = text!();
                    let project = text!();
                    let target = text!();
                    println!("{}", code!(transfer_apply(object, &package, shape, &choices, confirmed, &board,
                        &project, &target)));
                }
                _ => panic!("unknown operation {}", op),
            }
            assert!(w.0.next().is_none());
        }
    }};
}

#[cfg(not(hand_only))]
fn time<T>(iterations: usize, mut call: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..iterations { black_box(call()); }
    start.elapsed().as_secs_f64() * 1e9 / iterations as f64
}

#[cfg(not(hand_only))]
macro_rules! smoke_cell {
    ($rounds:expr, $name:expr, $iterations:expr, $hand:expr, $pruv:expr) => {{
        let mut max_ratio: f64 = 0.0;
        for round in 0..$rounds {
            let (hand_ns, pruv_ns) = if round % 2 == 0 {
                (time($iterations, $hand), time($iterations, $pruv))
            } else {
                let pruv_ns = time($iterations, $pruv);
                (time($iterations, $hand), pruv_ns)
            };
            let ratio = pruv_ns / hand_ns;
            max_ratio = max_ratio.max(ratio);
            println!("{} round {}: {:.2} ns hand, {:.2} ns Pruv, {:.3}x", $name, round + 1, hand_ns, pruv_ns, ratio);
        }
        println!("{} max {:.3}x", $name, max_ratio);
    }};
}


// The typed inputs of every smoke cell, built once per lane.
macro_rules! cell_calls {
    ($module:ident) => {{
        use $module::*;
        let choices = |n: usize| (0..n).map(|_| Choice {
            object: true, key: Some("share-key".to_owned()), value: Some("append".to_owned()),
        }).collect::<Vec<_>>();
        let turns = vec!["abcdef00-0000-0000-0000-000000000000".to_owned(); 100];
        let session = TextField::Text(turns[0].clone());
        let share = TextField::Text("abcdefghij-ABCDEFGHIJ_".to_owned());
        let panes: Vec<_> = (0..64).map(|i| PaneRecord {
            object: true, id: Some(format!("pane-set-{i:04}")), name: FieldType::Text, layout: FieldType::Object,
            auto: FieldType::Number, copy: CopyField::Copy(Base::Text, true),
        }).collect();
        (choices(1024), choices(500_000), turns, session, share, panes, TextField::Absent)
    }};
}

macro_rules! cell_run {
    ($module:ident, $inputs:expr, $cell:expr) => {{
        let (m, l, turns, session, share, panes, absent) = $inputs;
        let no_files = Vec::new();
        match $cell {
            "choices_m" => $module::choices_check($module::ListShape::Array, black_box(m)).is_ok(),
            "choices_l" => $module::choices_check($module::ListShape::Array, black_box(l)).is_ok(),
            "share_key" => $module::share_revoke(black_box(true), black_box(share)).is_ok(),
            "share_turns" => $module::share_preview(black_box(true), black_box(session), $module::ListShape::Array,
                black_box(turns), 100, $module::ListShape::Array, &no_files, 0).is_ok(),
            "panes_m" => $module::pane_sets_import(black_box(true), $module::ListShape::Array, black_box(panes)).is_ok(),
            "tiny" => $module::share_list(black_box(true), black_box(absent)).is_ok(),
            _ => panic!("unknown cell"),
        }
    }};
}

#[cfg(not(hand_only))]
const CELLS: [(&str, &str, usize); 6] = [
    ("choices_m", "choices-M", 5_000), ("choices_l", "choices-L", 12), ("share_key", "share-key", 1_000_000),
    ("share_turns", "share-turns-M", 20_000), ("panes_m", "panes-M", 50_000), ("tiny", "tiny share_list", 3_000_000),
];

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let h = cell_calls!(hand);
    let p = cell_calls!(pruv);
    for (cell, name, iterations) in CELLS {
        let (hm, hl, ht, hs, hk, hp, ha) = (&h.0, &h.1, &h.2, &h.3, &h.4, &h.5, &h.6);
        let (pm, pl, pt, ps, pk, pp, pa) = (&p.0, &p.1, &p.2, &p.3, &p.4, &p.5, &p.6);
        assert!(cell_run!(hand, (hm, hl, ht, hs, hk, hp, ha), cell));
        assert!(cell_run!(pruv, (pm, pl, pt, ps, pk, pp, pa), cell));
        smoke_cell!(rounds, name, iterations,
            || cell_run!(hand, (hm, hl, ht, hs, hk, hp, ha), black_box(cell)),
            || cell_run!(pruv, (pm, pl, pt, ps, pk, pp, pa), black_box(cell)));
    }
}

// allocations, peak heap and (Linux) max RSS of 1000 calls (12 for choices-L) of one cell on one lane,
// inputs built before the counters are reset
#[cfg(not(hand_only))]
fn memory(cell: &str, lane: &str) {
    let calls = if cell == "choices_l" { 12 } else { 1000 };
    macro_rules! go {
        ($module:ident) => {{
            let i = cell_calls!($module);
            ALLOCS.store(0, Ordering::Relaxed);
            let base = LIVE.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            for _ in 0..calls {
                black_box(cell_run!($module, (&i.0, &i.1, &i.2, &i.3, &i.4, &i.5, &i.6), black_box(cell)));
            }
            let allocs = ALLOCS.load(Ordering::Relaxed);
            let peak = PEAK.load(Ordering::Relaxed) - base;
            let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
            let rss = status.lines().find_map(|l| l.strip_prefix("VmHWM:")).map_or("n/a", str::trim);
            println!("{cell} {lane}: {allocs} allocs / {calls} calls, peak heap +{peak} bytes, max RSS {rss}");
        }};
    }
    if lane == "hand" { go!(hand) } else { go!(pruv) }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "hand" => cases!(hand, fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        #[cfg(not(hand_only))]
        "mem" => memory(&args[2], &args[3]),
        _ => panic!("unknown lane"),
    }
}
