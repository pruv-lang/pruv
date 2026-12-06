#[path = "hand/migratein.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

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

    fn int(&mut self, results: &[i64]) -> i64 {
        let token = self.0.next().unwrap();
        if let Some(index) = token.strip_prefix('$') {
            return results[index.parse::<usize>().unwrap()];
        }
        token.parse().unwrap()
    }

    fn list(&mut self, results: &[i64]) -> Vec<i64> {
        let len = usize::try_from(self.int(results)).unwrap();
        (0..len).map(|_| self.int(results)).collect()
    }

    fn flag(&mut self, results: &[i64]) -> bool {
        self.int(results) != 0
    }
}

macro_rules! read_arg {
    (i, $wire:ident, $results:expr) => { $wire.int($results) };
    (b, $wire:ident, $results:expr) => { $wire.flag($results) };
    (s, $wire:ident, $results:expr) => { &$wire.string() };
    (a, $wire:ident, $results:expr) => { &$wire.list($results) };
}

macro_rules! call {
    ($lane:ident, $wire:ident, $results:expr, $entry:ident $(, $arg:ident)*) => {
        $lane::$entry($(read_arg!($arg, $wire, $results)),*) as i64
    };
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident, $results:expr) => {{
        match $op {
            "identifier_verdict" => call!($lane, $wire, $results, identifier_verdict, s),
            "memory_text_verdict" => call!($lane, $wire, $results, memory_text_verdict, b, s),
            "archive_path_verdict" => call!($lane, $wire, $results, archive_path_verdict, b, s),
            "scan_id_ok" => call!($lane, $wire, $results, scan_id_ok, i),
            "row_id_ok" => call!($lane, $wire, $results, row_id_ok, i),
            "offset_ok" => call!($lane, $wire, $results, offset_ok, b, i),
            "id_only_verdict" => call!($lane, $wire, $results, id_only_verdict, i),
            "read_verdict" => call!($lane, $wire, $results, read_verdict, i, b, i),
            "threads_verdict" => call!($lane, $wire, $results, threads_verdict, i, i, b, b, i),
            "rule_verdict" => call!($lane, $wire, $results, rule_verdict, i, i, i, b, b, i),
            "first_work_verdict" => call!($lane, $wire, $results, first_work_verdict, i, i),
            "run_id_verdict" => call!($lane, $wire, $results, run_id_verdict, i),
            "run_read_verdict" => call!($lane, $wire, $results, run_read_verdict, i, b, i),
            "history_verdict" => call!($lane, $wire, $results, history_verdict, b, i),
            "thread_verdict" => call!($lane, $wire, $results, thread_verdict, b, i, i),
            "row_verdict" => call!($lane, $wire, $results, row_verdict, b, i, b, b),
            "mcp_import_verdict" => call!($lane, $wire, $results, mcp_import_verdict, i, i, b),
            "rule_key_verdict" => call!($lane, $wire, $results, rule_key_verdict, i),
            "rules_preview_verdict" => call!($lane, $wire, $results, rules_preview_verdict, i, i, i),
            "rules_apply_verdict" => call!($lane, $wire, $results, rules_apply_verdict, i, i, a, b, a, b),
            "memory_app_verdict" => call!($lane, $wire, $results, memory_app_verdict, s),
            "memory_scan_verdict" => call!($lane, $wire, $results, memory_scan_verdict, i, i, b, b, i),
            "memory_paste_verdict" => call!($lane, $wire, $results, memory_paste_verdict, i, i, b, b, i),
            "memory_item_verdict" => call!($lane, $wire, $results, memory_item_verdict, b, i, i, i, i, i),
            "memory_row_source_verdict" => call!($lane, $wire, $results, memory_row_source_verdict, b, i, i, i),
            "memory_paste_source_verdict" => call!($lane, $wire, $results, memory_paste_source_verdict, b, i, i, i),
            "memory_source_verdict" => call!($lane, $wire, $results, memory_source_verdict, i, i),
            "memory_apply_verdict" => call!($lane, $wire, $results, memory_apply_verdict, i, a),
            "archive_source_id_verdict" => call!($lane, $wire, $results, archive_source_id_verdict, i),
            "archive_offset_verdict" => call!($lane, $wire, $results, archive_offset_verdict, b, b, i),
            "archive_conversations_verdict" => call!($lane, $wire, $results, archive_conversations_verdict, b, b, i, i),
            "archive_read_verdict" => call!($lane, $wire, $results, archive_read_verdict, b, i, b, b, i, b, b, i),
            "archive_import_verdict" => call!($lane, $wire, $results, archive_import_verdict, a),
            "archive_source_verdict" => call!($lane, $wire, $results, archive_source_verdict, i),
            "suggest_add_verdict" => call!($lane, $wire, $results, suggest_add_verdict, a),
            "run_verdict" => call!($lane, $wire, $results, run_verdict, i, a),
            "session_verdict" => call!($lane, $wire, $results, session_verdict, i),
            "import_start_verdict" => call!($lane, $wire, $results, import_start_verdict, i, i, i, i, i, i),
            "import_decide_verdict" => call!($lane, $wire, $results, import_decide_verdict, i, i, i),
            "import_confirm_verdict" => call!($lane, $wire, $results, import_confirm_verdict, i, i),
            "import_summary_decide_verdict" => call!($lane, $wire, $results, import_summary_decide_verdict, i, i, i),
            "migrate_scan_start_verdict" => call!($lane, $wire, $results, migrate_scan_start_verdict),
            "migrate_scan_read_verdict" => call!($lane, $wire, $results, migrate_scan_read_verdict, i, b, i),
            "migrate_scan_continue_verdict" => call!($lane, $wire, $results, migrate_scan_continue_verdict, i),
            "migrate_scan_cancel_verdict" => call!($lane, $wire, $results, migrate_scan_cancel_verdict, i),
            "migrate_scan_main_verdict" => call!($lane, $wire, $results, migrate_scan_main_verdict, i, b, i),
            "migrate_work_threads_verdict" => call!($lane, $wire, $results, migrate_work_threads_verdict, i, i, b, b, i),
            "migrate_work_checkup_verdict" => call!($lane, $wire, $results, migrate_work_checkup_verdict, i, i),
            "migrate_work_rule_verdict" => call!($lane, $wire, $results, migrate_work_rule_verdict, i, i, i, b, b, i),
            "migrate_mcp_scan_verdict" => call!($lane, $wire, $results, migrate_mcp_scan_verdict, i, i),
            "migrate_mcp_import_verdict" => call!($lane, $wire, $results, migrate_mcp_import_verdict, i, i, b),
            "migrate_rules_scan_verdict" => call!($lane, $wire, $results, migrate_rules_scan_verdict, i, i),
            "migrate_rules_preview_verdict" => call!($lane, $wire, $results, migrate_rules_preview_verdict, i, i, i),
            "migrate_rules_apply_verdict" => call!($lane, $wire, $results, migrate_rules_apply_verdict, i, i, a, b, a, b),
            "migrate_memory_scan_verdict" => call!($lane, $wire, $results, migrate_memory_scan_verdict, i, i, b, b, i),
            "migrate_memory_paste_verdict" => call!($lane, $wire, $results, migrate_memory_paste_verdict, i, i, b, b, i),
            "migrate_memory_apply_verdict" => call!($lane, $wire, $results, migrate_memory_apply_verdict, i, a),
            "migrate_archive_sources_verdict" => call!($lane, $wire, $results, migrate_archive_sources_verdict, b, b, i),
            "migrate_archive_conversations_verdict" => call!($lane, $wire, $results, migrate_archive_conversations_verdict, b, b, i, i),
            "migrate_archive_read_verdict" => call!($lane, $wire, $results, migrate_archive_read_verdict, b, i, b, b, i, b, b, i),
            "migrate_archive_import_verdict" => call!($lane, $wire, $results, migrate_archive_import_verdict, a),
            "migrate_archive_resume_verdict" => call!($lane, $wire, $results, migrate_archive_resume_verdict, i),
            "migrate_archive_delete_verdict" => call!($lane, $wire, $results, migrate_archive_delete_verdict, i),
            "migrate_archive_stop_verdict" => call!($lane, $wire, $results, migrate_archive_stop_verdict),
            "migrate_work_run_verdict" => call!($lane, $wire, $results, migrate_work_run_verdict, i, a),
            "migrate_first_work_verdict" => call!($lane, $wire, $results, migrate_first_work_verdict, i, i),
            "migrate_suggest_add_verdict" => call!($lane, $wire, $results, migrate_suggest_add_verdict, a),
            "migrate_run_read_verdict" => call!($lane, $wire, $results, migrate_run_read_verdict, i, b, i),
            "migrate_run_cancel_verdict" => call!($lane, $wire, $results, migrate_run_cancel_verdict, i),
            "migrate_undo_preview_verdict" => call!($lane, $wire, $results, migrate_undo_preview_verdict, i, b, i),
            "migrate_undo_run_verdict" => call!($lane, $wire, $results, migrate_undo_run_verdict, i),
            "migrate_history_verdict" => call!($lane, $wire, $results, migrate_history_verdict, b, i),
            "import_summary_preview_verdict" => call!($lane, $wire, $results, import_summary_preview_verdict, i),
            "import_summary_start_verdict" => call!($lane, $wire, $results, import_summary_start_verdict, i, i, i, i, i, i),
            "import_card_folder_verdict" => call!($lane, $wire, $results, import_card_folder_verdict, i),
            "thread_list_ok" => call!($lane, $wire, $results, thread_list_ok, a, a),
            _ => panic!("unrecognized operation {}", $op),
        }
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    fn measure(run: impl Fn(usize) -> bool) -> (f64, usize) {
        let start = Instant::now();
        let mut accepted = 0;
        for i in 0..1_000_000 {
            accepted += black_box(run(i)) as usize;
        }
        (start.elapsed().as_secs_f64(), accepted)
    }

    fn compare(name: &str, rounds: usize, hand: impl Fn(usize) -> bool, pruv: impl Fn(usize) -> bool) {
        let mut ratios = Vec::with_capacity(rounds);
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (measure(&hand), measure(&pruv))
            } else {
                let p = measure(&pruv);
                (measure(&hand), p)
            };
            assert_eq!(h.1, p.1);
            ratios.push(p.0 / h.0);
        }
        ratios.sort_by(f64::total_cmp);
        let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
        println!("{name}: {median:.3}x Pruv/hand");
    }


    for (name, count) in [("thread list M", 50), ("thread list L", 100)] {
        let sources = vec![128; count];
        let mut invalid = vec![256; count];
        invalid[count - 1] = 257;
        let valid = vec![256; count];
        let threads = [&valid[..], &invalid[..]];
        compare(name, rounds,
            |i| hand::thread_list_ok(black_box(&sources), black_box(threads[i % 2])),
            |i| pruv::thread_list_ok(black_box(&sources), black_box(threads[i % 2])));
    }
    let keys = [1200; 30];
    let engines = [1, 2];
    compare("rules apply M", rounds,
        |i| hand::migrate_rules_apply_verdict(black_box(64 + (i % 2) as i64), 32, black_box(&keys), true, black_box(&engines), true) == 2,
        |i| pruv::migrate_rules_apply_verdict(black_box(64 + (i % 2) as i64), 32, black_box(&keys), true, black_box(&engines), true) == 2);
    compare("scan continue tiny", rounds,
        |i| hand::migrate_scan_continue_verdict(black_box(64 + (i % 2) as i64)) == 1,
        |i| pruv::migrate_scan_continue_verdict(black_box(64 + (i % 2) as i64)) == 1);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let input = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(input.parse().unwrap());
        return;
    }
    for line in std::fs::read_to_string(input).unwrap().lines() {
        let mut results = Vec::new();
        for instruction in line.split(';') {
            let mut wire = Wire(instruction.split_whitespace());
            let op = wire.0.next().unwrap();
            let result = match lane.as_str() {
                "hand" => decide!(hand, op, wire, &results),
                #[cfg(not(hand_only))]
                "pruv" => decide!(pruv, op, wire, &results),
                _ => panic!("unrecognized lane"),
            };
            assert!(wire.0.next().is_none(), "extra fields for {op}");
            results.push(result);
        }
        println!("{results:?}");
    }
}
