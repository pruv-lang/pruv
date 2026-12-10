// LMAP-ABK harness (Lair dc75b4738): `<hand|pruv> <wire>` prints one JSON decision per case line, `perf <rounds>` times
// both lanes, `mem <cell> <hand|pruv>` counts allocations of one cell. Packets live only here. The two requests that read
// no input are host-side: this file answers them without a call.
#[path = "hand/skillqueuein.rs"]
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

macro_rules! text_field {
    ($lane:ident, $wire:ident) => {{
        let tag = $wire.int();
        let value = $wire.string();
        match tag {
            0 => $lane::TextField::Absent,
            1 => $lane::TextField::Text(value),
            2 => $lane::TextField::Null,
            _ => $lane::TextField::Other,
        }
    }};
}

macro_rules! flag_field {
    ($lane:ident, $wire:ident) => {
        match $wire.int() {
            0 => $lane::FlagField::Absent,
            1 => $lane::FlagField::True,
            2 => $lane::FlagField::False,
            _ => $lane::FlagField::Other,
        }
    };
}

macro_rules! turn_limit {
    ($lane:ident, $wire:ident) => {{
        let tag = $wire.int();
        let value = $wire.int();
        match tag {
            0 => $lane::TurnLimit::Absent,
            1 => $lane::TurnLimit::Int(value),
            _ => $lane::TurnLimit::Other,
        }
    }};
}

macro_rules! through_field {
    ($lane:ident, $wire:ident) => {{
        let tag = $wire.int();
        let value = $wire.string();
        let finite = $wire.flag();
        match tag {
            0 => $lane::ThroughField::Absent,
            1 => $lane::ThroughField::Date(value, finite),
            _ => $lane::ThroughField::Other,
        }
    }};
}

macro_rules! list_shape {
    ($lane:ident, $wire:ident) => {
        match $wire.int() {
            0 => $lane::ListShape::Absent,
            1 => $lane::ListShape::NotArray,
            _ => $lane::ListShape::Array,
        }
    };
}

macro_rules! target_shape {
    ($lane:ident, $wire:ident) => {
        match $wire.int() {
            0 => $lane::TargetShape::Absent,
            1 => $lane::TargetShape::Object,
            _ => $lane::TargetShape::Other,
        }
    };
}

macro_rules! target {
    ($lane:ident, $wire:ident) => {{
        let engine = text_field!($lane, $wire);
        let model = text_field!($lane, $wire);
        let effort = text_field!($lane, $wire);
        let account = text_field!($lane, $wire);
        $lane::TranslateTarget { engine, model, effort, account }
    }};
}

macro_rules! skill_engine {
    ($lane:ident, $result:expr) => {
        match $result {
            Ok(e) => format!("{{\"engine\":\"{}\"}}", match e {
                $lane::SkillEngine::Claude => "claude",
                $lane::SkillEngine::Codex => "codex",
                $lane::SkillEngine::Grok => "grok",
            }),
            Err(_) => String::from("null"),
        }
    };
}

fn plain(ok: bool) -> String {
    String::from(if ok { "{}" } else { "null" })
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "skill-id-ok" => $lane::skill_id_ok(&$wire.string()).to_string(),
            "custom-skill-id-ok" => $lane::custom_skill_id_ok(&$wire.string()).to_string(),
            "engines-list-ok" => {
                let shape = list_shape!($lane, $wire);
                let original_len = $wire.int() as usize;
                let engines = $wire.list();
                $lane::engines_list_ok(shape, original_len, &engines).to_string()
            }
            "translate-target-keep" => {
                let shape = target_shape!($lane, $wire);
                let target = target!($lane, $wire);
                $lane::target_keep(shape, &target).to_string()
            }
            "fingerprint-keep" => $lane::fingerprint_keep(&text_field!($lane, $wire)).to_string(),
            "turn-limit-ok" => $lane::turn_limit_ok(turn_limit!($lane, $wire)).to_string(),
            "through-ok" => $lane::through_ok(&through_field!($lane, $wire)).to_string(),
            "skills-list" => {
                let object = $wire.flag();
                let language = text_field!($lane, $wire);
                let project = text_field!($lane, $wire);
                let refresh = flag_field!($lane, $wire);
                plain($lane::skills_list(object, &language, &project, refresh).is_ok())
            }
            "skill-translate-plan" => {
                let list_id = $wire.string();
                let language = text_field!($lane, $wire);
                let stop = flag_field!($lane, $wire);
                plain($lane::skill_translate_plan(&list_id, &language, stop).is_ok())
            }
            "skill-translate-run" => {
                let object = $wire.flag();
                let list_id = $wire.string();
                let language = text_field!($lane, $wire);
                let stop = flag_field!($lane, $wire);
                let shape = target_shape!($lane, $wire);
                let target = target!($lane, $wire);
                let fingerprint = text_field!($lane, $wire);
                match $lane::skill_translate_run(object, &list_id, &language, stop, shape, &target, &fingerprint) {
                    Ok(k) => format!("{{\"stop\":{},\"target\":{},\"fingerprint\":{}}}", k.stop, k.target, k.fingerprint),
                    Err(_) => String::from("null"),
                }
            }
            "lair-custom-skills-list" => {
                let object = $wire.flag();
                let project = text_field!($lane, $wire);
                let include = flag_field!($lane, $wire);
                plain($lane::lair_custom_skills_list(object, &project, include).is_ok())
            }
            "lair-custom-skill-register" => {
                let scope = text_field!($lane, $wire);
                let project = text_field!($lane, $wire);
                let folder = $wire.string();
                let shape = list_shape!($lane, $wire);
                let original_len = $wire.int() as usize;
                let engines = $wire.list();
                match $lane::lair_custom_skill_register(&scope, &project, &folder, shape, original_len, &engines) {
                    Ok(s) => format!("{{\"scope\":\"{}\"}}", match s {
                        $lane::RegisterScope::Omitted => "omitted",
                        $lane::RegisterScope::Global => "global",
                        $lane::RegisterScope::Project => "project",
                    }),
                    Err(_) => String::from("null"),
                }
            }
            "lair-custom-skill-set-enabled" => {
                let project = text_field!($lane, $wire);
                let id = $wire.string();
                let enabled = flag_field!($lane, $wire);
                plain($lane::lair_custom_skill_set_enabled(&project, &id, enabled).is_ok())
            }
            "lair-custom-skill-delete" => {
                let project = text_field!($lane, $wire);
                let id = $wire.string();
                plain($lane::lair_custom_skill_delete(&project, &id).is_ok())
            }
            "skills-off-list" | "mark-all-seen" => plain(true),
            "skills-off-restore" => {
                let engine = $wire.string();
                let key = $wire.string();
                skill_engine!($lane, $lane::skills_off_restore(&engine, &key))
            }
            "skill-read" => {
                let list_id = $wire.string();
                let id = $wire.string();
                plain($lane::skill_read(&list_id, &id).is_ok())
            }
            "skill-set-off" => {
                let list_id = $wire.string();
                let id = $wire.string();
                let engine = $wire.string();
                let off = flag_field!($lane, $wire);
                let language = text_field!($lane, $wire);
                skill_engine!($lane, $lane::skill_set_off(&list_id, &id, &engine, off, &language))
            }
            "snapshot" => {
                let object = $wire.flag();
                let session = text_field!($lane, $wire);
                let turns = turn_limit!($lane, $wire);
                let scope = $wire.flag();
                match $lane::snapshot(object, &session, turns, scope) {
                    Ok(keep) => format!("{{\"recordScope\":{keep}}}"),
                    Err(_) => String::from("null"),
                }
            }
            "queue-edit" => {
                let session = $wire.string();
                let item = $wire.string();
                let text = text_field!($lane, $wire);
                plain($lane::queue_edit(&session, &item, &text).is_ok())
            }
            "queue-cancel" | "queue-send" => {
                let session = $wire.string();
                let item = $wire.string();
                plain(if $op == "queue-cancel" {
                    $lane::queue_cancel(&session, &item).is_ok()
                } else {
                    $lane::queue_send(&session, &item).is_ok()
                })
            }
            "queue-resume" => plain($lane::queue_resume(&$wire.string()).is_ok()),
            "queue-clear" => plain($lane::queue_clear(&$wire.string()).is_ok()),
            "delete-session" => plain($lane::delete_session(&$wire.string()).is_ok()),
            "undo-delete-session" => plain($lane::undo_delete_session(&$wire.string()).is_ok()),
            "mark-seen" => {
                let session = $wire.string();
                let through = through_field!($lane, $wire);
                plain($lane::mark_seen(&session, &through).is_ok())
            }
            "end-temporary" => {
                let session = $wire.string();
                let stop = flag_field!($lane, $wire);
                match $lane::end_temporary(&session, stop) {
                    Ok(keep) => format!("{{\"stop\":{keep}}}"),
                    Err(_) => String::from("null"),
                }
            }
            _ => panic!("unrecognized operation"),
        }
    };
}

#[cfg(not(hand_only))]
fn measure(calls: usize, run: &impl Fn(usize) -> usize) -> (f64, usize) {
    let start = Instant::now();
    let mut sum = 0;
    for i in 0..calls {
        sum += black_box(run(i));
    }
    (start.elapsed().as_secs_f64(), sum)
}

#[cfg(not(hand_only))]
enum Mode<'a> { Time(usize), Memory { cell: &'a str, lane: &'a str } }

#[cfg(not(hand_only))]
fn cell(mode: &Mode, key: &str, calls: usize, hand: impl Fn(usize) -> usize, pruv: impl Fn(usize) -> usize) {
    match *mode {
        Mode::Time(rounds) => {
            let mut ratios = Vec::with_capacity(rounds);
            let (mut hs, mut ps) = (Vec::new(), Vec::new());
            for round in 0..rounds {
                let (h, p) = if round % 2 == 0 {
                    (measure(calls, &hand), measure(calls, &pruv))
                } else {
                    let p = measure(calls, &pruv);
                    (measure(calls, &hand), p)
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
            let ns = 1e9 / calls as f64;
            println!("{key}: {median:.3}x Pruv/hand ({:.1} / {:.1} ns per call, {calls} calls, smoke)", ps[rounds / 2] * ns, hs[rounds / 2] * ns);
        }
        Mode::Memory { cell, lane } => {
            if cell != key { return; }
            let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
            PEAK.store(live, Ordering::Relaxed);
            let (_, sum) = if lane == "hand" { measure(calls, &hand) } else { measure(calls, &pruv) };
            let (allocs, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
            println!("{{\"allocs\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}");
        }
    }
}

#[cfg(not(hand_only))]
fn perf(mode: &Mode) {
    const SESSION: &str = "abcdef00-1234-abcd-5678-0123456789ab";
    let model = "한😀".repeat(66);
    let print = "é".repeat(800);
    macro_rules! translate {
        ($lane:ident) => {{
            let language = $lane::TextField::Text("ko".into());
            let target = $lane::TranslateTarget {
                engine: $lane::TextField::Text("codex".into()),
                model: $lane::TextField::Text(model.clone()),
                effort: $lane::TextField::Absent,
                account: $lane::TextField::Absent,
            };
            let fingerprint = $lane::TextField::Text(print.clone());
            let stops = [$lane::FlagField::Absent, $lane::FlagField::False, $lane::FlagField::True];
            move |i: usize| {
                match $lane::skill_translate_run(black_box(true), black_box("skill_123"), black_box(&language),
                    black_box(stops[i % 3]), black_box($lane::TargetShape::Object), black_box(&target), black_box(&fingerprint))
                {
                    Ok(k) => 1 + k.stop as usize + 2 * k.target as usize + 4 * k.fingerprint as usize,
                    Err(_) => 0,
                }
            }
        }};
    }
    cell(mode, "translate_run_M", 1_000_000, translate!(hand), translate!(pruv));

    let engines = vec!["claude".to_owned(), "codex".to_owned()];
    macro_rules! list {
        ($lane:ident) => {
            |i: usize| $lane::engines_list_ok(black_box($lane::ListShape::Array), black_box(2 + i % 2), black_box(&engines)) as usize
        };
    }
    cell(mode, "custom_engines_M", 1_000_000, list!(hand), list!(pruv));

    macro_rules! end {
        ($lane:ident) => {{
            let stops = [$lane::FlagField::Absent, $lane::FlagField::False, $lane::FlagField::True];
            move |i: usize| match $lane::end_temporary(black_box(SESSION), black_box(stops[i % 3])) {
                Ok(keep) => 1 + keep as usize,
                Err(_) => 0,
            }
        }};
    }
    cell(mode, "end_temporary_tiny", 1_000_000, end!(hand), end!(pruv));

    macro_rules! skills {
        ($lane:ident) => {{
            let language = $lane::TextField::Text("en".into());
            let project = $lane::TextField::Absent;
            let flags = [$lane::FlagField::Absent, $lane::FlagField::Other];
            move |i: usize| $lane::skills_list(black_box(true), black_box(&language), black_box(&project), black_box(flags[i % 2])).is_ok() as usize
        }};
    }
    cell(mode, "skills_list_tiny", 1_000_000, skills!(hand), skills!(pruv));

    // 50 000 UTF-16 units in 100 000 bytes, so the count walks the whole text.
    let long = "é".repeat(50_000);
    macro_rules! edit {
        ($lane:ident) => {{
            let text = $lane::TextField::Text(long.clone());
            move |_: usize| $lane::queue_edit(black_box(SESSION), black_box(SESSION), black_box(&text)).is_ok() as usize
        }};
    }
    cell(mode, "queue_edit_L", 2_000, edit!(hand), edit!(pruv));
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
