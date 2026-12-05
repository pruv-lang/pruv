#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

trait Text {
    fn bytes(&self) -> &[u8];
}
impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}
@OUTIMPL@

struct Wire<'a>(std::str::SplitWhitespace<'a>);
impl Wire<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() != 0 }
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Vec<String> { (0..self.number()).map(|_| self.string()).collect() }
    fn numbers(&mut self) -> Vec<i64> { (0..self.number()).map(|_| self.number()).collect() }
}

fn emit(text: impl Text) {
    let bytes = text.bytes();
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut hex, "{byte:02x}").unwrap();
    }
    println!("{hex}");
}
fn extend(document: &mut String, section: impl Text) {
    document.push_str(std::str::from_utf8(section.bytes()).unwrap());
}

macro_rules! section {
    ($lane:ident, $wire:expr, head) => {{
        let title = $wire.string();
        let no_folder = $wire.flag();
        let project_path = $wire.string();
        let times_line = $wire.string();
        let exported_line = $wire.string();
        let excluded_line = $wire.string();
        let labels = $wire.strings();
        $lane::head_section(
            &title, no_folder, &project_path, &times_line, &exported_line, &excluded_line, &labels,
        )
    }};
    ($lane:ident, $wire:expr, memories) => {{
        let memories = $wire.strings();
        let labels = $wire.strings();
        $lane::memories_section(
            &memories, &labels,
        )
    }};
    ($lane:ident, $wire:expr, turn) => {{
        let request = $wire.string();
        let engine = $wire.string();
        let model = $wire.string();
        let language = $wire.number();
        let has_handoff = $wire.flag();
        let handoff_from = $wire.strings();
        let handoff_pre = $wire.string();
        let handoff_post = $wire.string();
        let delivery = $wire.string();
        let prompt = $wire.string();
        let displayed_prompt = $wire.string();
        let attachment_names = $wire.strings();
        let attachment_paths = $wire.strings();
        let attachment_copy = $wire.numbers();
        let steer_times = $wire.strings();
        let steer_texts = $wire.strings();
        let approval_kinds = $wire.numbers();
        let approval_statuses = $wire.numbers();
        let approval_texts = $wire.strings();
        let approval_answered = $wire.numbers();
        let approval_answers = $wire.strings();
        let status = $wire.number();
        let has_completed = $wire.flag();
        let completed = $wire.string();
        let reply = $wire.string();
        let error = $wire.string();
        let verified = $wire.strings();
        let unverified = $wire.strings();
        let remaining = $wire.strings();
        let change_paths = $wire.strings();
        let change_kinds = $wire.strings();
        let change_added = $wire.numbers();
        let change_removed = $wire.numbers();
        let changes_more = $wire.string();
        let result_paths = $wire.strings();
        let result_changed = $wire.numbers();
        let turn_id = $wire.string();
        let delegation_ids = $wire.strings();
        let delegation_engines = $wire.strings();
        let delegation_models = $wire.strings();
        let delegation_modes = $wire.strings();
        let delegation_statuses = $wire.numbers();
        let delegation_tasks = $wire.strings();
        let usage = $wire.string();
        let compaction_ids = $wire.strings();
        let compaction_times = $wire.strings();
        let compaction_auto = $wire.numbers();
        let compaction_statuses = $wire.strings();
        let labels = $wire.strings();
        $lane::turn_section(
            &request, &engine, &model, language, has_handoff, &handoff_from, &handoff_pre, &handoff_post, &delivery, &prompt, &displayed_prompt, &attachment_names, &attachment_paths, &attachment_copy, &steer_times, &steer_texts, &approval_kinds, &approval_statuses, &approval_texts, &approval_answered, &approval_answers, status, has_completed, &completed, &reply, &error, &verified, &unverified, &remaining, &change_paths, &change_kinds, &change_added, &change_removed, &changes_more, &result_paths, &result_changed, &turn_id, &delegation_ids, &delegation_engines, &delegation_models, &delegation_modes, &delegation_statuses, &delegation_tasks, &usage, &compaction_ids, &compaction_times, &compaction_auto, &compaction_statuses, &labels,
        )
    }};
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {{
        for line in $input.lines() {
            let mut wire = Wire(line.split_whitespace());
            match wire.0.next().unwrap() {
                "first" => emit($lane::first_line(&wire.string(), wire.number())),
                "block" => emit($lane::block_text(&wire.string())),
                "code" => emit($lane::code_span(&wire.string())),
                "join" => emit($lane::join_document(&wire.string())),
                "name" => emit($lane::export_name(&wire.string(), &wire.string(), &wire.string())),
                "reply" => emit($lane::reply_choice(wire.number(), &wire.string())),
                "results" => {
                    let result = $lane::unmentioned_results(&wire.strings(), &wire.strings());
                    println!("{:?}", result.as_slice());
                }
                "head" => emit(section!($lane, wire, head)),
                "turn" => emit(section!($lane, wire, turn)),
                "memories" => emit(section!($lane, wire, memories)),
                "document" => {
                    let mut document = String::new();
                    extend(&mut document, section!($lane, wire, head));
                    for _ in 0..wire.number() {
                        extend(&mut document, section!($lane, wire, turn));
                    }
                    extend(&mut document, section!($lane, wire, memories));
                    emit($lane::join_document(&document));
                }
                tag => panic!("unknown fixture {tag}"),
            }
            assert!(wire.0.next().is_none());
        }
    }};
}

#[cfg(not(hand_only))]
fn ns(mut call: impl FnMut(), iterations: usize) -> f64 {
    let start = Instant::now();
    for _ in 0..iterations {
        call();
    }
    start.elapsed().as_secs_f64() * 1e9 / iterations as f64
}

#[cfg(not(hand_only))]
fn measure(name: &str, iterations: usize, rounds: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
    hand();
    pruv();
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        if round % 2 == 0 {
            h.push(ns(&mut hand, iterations));
            p.push(ns(&mut pruv, iterations));
        } else {
            p.push(ns(&mut pruv, iterations));
            h.push(ns(&mut hand, iterations));
        }
    }
    h.sort_by(f64::total_cmp);
    p.sort_by(f64::total_cmp);
    let (h, p) = (h[rounds / 2], p[rounds / 2]);
    println!("{name:18} {h:12.1} {p:12.1} {:6.3}x", p / h);
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let join = "a\n\n\n한 \n\nb!  \n".repeat(4 * 1024 * 1024 / "a\n\n\n한 \n\nb!  \n".len());
    let mut join = join;
    join.extend(std::iter::repeat_n(' ', 4 * 1024 * 1024 - join.len()));
    let block = "  답변\n  ~~~rust\nfn main() {}\n \t";
    let (title, date, fallback) = ("..대화: report 😺\nSecond", "2026-12-05 17:20", "대화");
    println!("{:18} {:>12} {:>12} {:>7}", "cell", "hand ns/call", "Pruv ns/call", "ratio");
    measure("join_document L", 1, rounds,
        || { black_box(hand::join_document(black_box(&join))); },
        || { black_box(pruv::join_document(black_box(&join))); });
    measure("block_text M", 100_000, rounds,
        || { black_box(hand::block_text(black_box(block))); },
        || { black_box(pruv::block_text(black_box(block))); });
    measure("export_name S", 1000, rounds,
        || { black_box(hand::export_name(black_box(title), black_box(date), black_box(fallback))); },
        || { black_box(pruv::export_name(black_box(title), black_box(date), black_box(fallback))); });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        lane => {
            let data = std::fs::read_to_string(&args[2]).unwrap();
            match lane {
                "hand" => cases!(hand, data),
                #[cfg(not(hand_only))]
                "pruv" => cases!(pruv, data),
                _ => panic!("unknown lane {lane}"),
            }
        }
    }
}
