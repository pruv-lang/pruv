#[path = "hand/skillqueuein.rs"]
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

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn strings(&mut self) -> Vec<String> {
        let count = self.int();
        (0..count).map(|_| self.string()).collect()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "skill-id-ok" => {
                let s = $wire.string();
                println!("{}", $lane::skill_id_ok(&s));
            },
            "custom-skill-id-ok" => {
                let s = $wire.string();
                println!("{}", $lane::custom_skill_id_ok(&s));
            },
            "translate-target-keep" => {
                let target_object = $wire.flag();
                let target_engine = $wire.flag();
                let model_type = $wire.int();
                let model = $wire.string();
                let effort_type = $wire.int();
                let effort = $wire.string();
                let account_type = $wire.int();
                let account = $wire.string();
                println!("{}", $lane::translate_target_keep(target_object, target_engine, model_type, &model, effort_type, &effort, account_type, &account));
            },
            "fingerprint-keep" => {
                let is_string = $wire.flag();
                let fingerprint = $wire.string();
                println!("{}", $lane::fingerprint_keep(is_string, &fingerprint));
            },
            "engines-list-ok" => {
                let is_array = $wire.flag();
                let slots = $wire.int();
                let engines = $wire.strings();
                println!("{}", $lane::engines_list_ok(is_array, slots, &engines));
            },
            "turn-limit-ok" => {
                let is_int = $wire.flag();
                let value = $wire.int();
                println!("{}", $lane::turn_limit_ok(is_int, value));
            },
            "through-ok" => {
                let through = $wire.string();
                let finite_date = $wire.flag();
                println!("{}", $lane::through_ok(&through, finite_date));
            },
            "skills-list" => {
                let is_object = $wire.flag();
                let language = $wire.int();
                let project_type = $wire.int();
                let project_id = $wire.string();
                let refresh = $wire.int();
                println!("{}", $lane::skills_list_verdict(is_object, language, project_type, &project_id, refresh));
            },
            "skill-translate-plan" => {
                let list_id = $wire.string();
                let language = $wire.int();
                let stop = $wire.int();
                println!("{}", $lane::skill_translate_plan_verdict(&list_id, language, stop));
            },
            "skill-translate-run" => {
                let list_id = $wire.string();
                let language = $wire.int();
                let stop = $wire.int();
                let target_object = $wire.flag();
                let target_engine = $wire.flag();
                let model_type = $wire.int();
                let model = $wire.string();
                let effort_type = $wire.int();
                let effort = $wire.string();
                let account_type = $wire.int();
                let account = $wire.string();
                let fingerprint_string = $wire.flag();
                let fingerprint = $wire.string();
                println!("{}", $lane::skill_translate_run_verdict(&list_id, language, stop, target_object, target_engine, model_type, &model, effort_type, &effort, account_type, &account, fingerprint_string, &fingerprint));
            },
            "lair-custom-skills-list" => {
                let is_object = $wire.flag();
                let project_type = $wire.int();
                let project_id = $wire.string();
                let include_global = $wire.int();
                println!("{}", $lane::lair_custom_skills_list_verdict(is_object, project_type, &project_id, include_global));
            },
            "lair-custom-skill-register" => {
                let scope = $wire.int();
                let project_type = $wire.int();
                let project_id = $wire.string();
                let folder_type = $wire.flag();
                let folder = $wire.string();
                let is_array = $wire.flag();
                let slots = $wire.int();
                let engines = $wire.strings();
                println!("{}", $lane::lair_custom_skill_register_verdict(scope, project_type, &project_id, folder_type, &folder, is_array, slots, &engines));
            },
            "lair-custom-skill-set-enabled" => {
                let project_type = $wire.int();
                let project_id = $wire.string();
                let skill_id = $wire.string();
                let enabled_type = $wire.flag();
                println!("{}", $lane::lair_custom_skill_set_enabled_verdict(project_type, &project_id, &skill_id, enabled_type));
            },
            "lair-custom-skill-delete" => {
                let project_type = $wire.int();
                let project_id = $wire.string();
                let skill_id = $wire.string();
                println!("{}", $lane::lair_custom_skill_delete_verdict(project_type, &project_id, &skill_id));
            },
            "skills-off-list" => {
                println!("{}", $lane::skills_off_list_verdict());
            },
            "skills-off-restore" => {
                let engine_ok = $wire.flag();
                let key = $wire.string();
                println!("{}", $lane::skills_off_restore_verdict(engine_ok, &key));
            },
            "skill-read" => {
                let list_id = $wire.string();
                let skill_id = $wire.string();
                println!("{}", $lane::skill_read_verdict(&list_id, &skill_id));
            },
            "skill-set-off" => {
                let list_id = $wire.string();
                let skill_id = $wire.string();
                let engine_ok = $wire.flag();
                let off_type = $wire.flag();
                let language = $wire.int();
                println!("{}", $lane::skill_set_off_verdict(&list_id, &skill_id, engine_ok, off_type, language));
            },
            "snapshot" => {
                let is_object = $wire.flag();
                let session_type = $wire.int();
                let session_id = $wire.string();
                let turn_present = $wire.flag();
                let is_int = $wire.flag();
                let value = $wire.int();
                let record_scope = $wire.flag();
                println!("{}", $lane::snapshot_verdict(is_object, session_type, &session_id, turn_present, is_int, value, record_scope));
            },
            "queue-edit" => {
                let session_id = $wire.string();
                let item_id = $wire.string();
                let text_type = $wire.flag();
                let text = $wire.string();
                println!("{}", $lane::queue_edit_verdict(&session_id, &item_id, text_type, &text));
            },
            "queue-cancel" => {
                let session_id = $wire.string();
                let item_id = $wire.string();
                println!("{}", $lane::queue_cancel_verdict(&session_id, &item_id));
            },
            "queue-send" => {
                let session_id = $wire.string();
                let item_id = $wire.string();
                println!("{}", $lane::queue_send_verdict(&session_id, &item_id));
            },
            "queue-resume" => {
                let session_id = $wire.string();
                println!("{}", $lane::queue_resume_verdict(&session_id));
            },
            "queue-clear" => {
                let session_id = $wire.string();
                println!("{}", $lane::queue_clear_verdict(&session_id));
            },
            "delete-session" => {
                let session_id = $wire.string();
                println!("{}", $lane::delete_session_verdict(&session_id));
            },
            "undo-delete-session" => {
                let session_id = $wire.string();
                println!("{}", $lane::undo_delete_session_verdict(&session_id));
            },
            "mark-seen" => {
                let session_id = $wire.string();
                let through = $wire.string();
                let finite_date = $wire.flag();
                println!("{}", $lane::mark_seen_verdict(&session_id, &through, finite_date));
            },
            "mark-all-seen" => {
                println!("{}", $lane::mark_all_seen_verdict());
            },
            "end-temporary" => {
                let session_id = $wire.string();
                let stop = $wire.int();
                println!("{}", $lane::end_temporary_verdict(&session_id, stop));
            },
            _ => panic!("unrecognized operation"),
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    fn measure(run: impl Fn(usize) -> i64) -> (f64, i64) {
        let start = Instant::now();
        let mut accepted = 0;
        for i in 0..1_000_000 {
            accepted += black_box(run(i));
        }
        (start.elapsed().as_secs_f64(), accepted)
    }

    fn compare(name: &str, rounds: usize, hand: impl Fn(usize) -> i64, pruv: impl Fn(usize) -> i64) {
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

    let model = "한😀".repeat(66);
    let fingerprint = "é".repeat(800);
    let engines = vec!["claude".to_owned(), "codex".to_owned()];
    macro_rules! translate {
        ($lane:ident, $i:ident) => {
            $lane::skill_translate_run_verdict(
                black_box("skill_123"), black_box(1), black_box(($i % 3) as i64),
                black_box(true), black_box(true), black_box(1), black_box(&model),
                black_box(0), black_box(""), black_box(0), black_box(""),
                black_box(true), black_box(&fingerprint))
        };
    }
    compare("translate-run verdict M", rounds, |i| translate!(hand, i), |i| translate!(pruv, i));
    compare("custom engines list M", rounds,
        |i| hand::engines_list_ok(black_box(true), black_box(2 + (i % 2) as i64), black_box(&engines)) as i64,
        |i| pruv::engines_list_ok(black_box(true), black_box(2 + (i % 2) as i64), black_box(&engines)) as i64);
    compare("tiny end-temporary verdict", rounds,
        |i| hand::end_temporary_verdict(black_box("abcdef00-1234-abcd-5678-0123456789ab"), black_box((i % 3) as i64)),
        |i| pruv::end_temporary_verdict(black_box("abcdef00-1234-abcd-5678-0123456789ab"), black_box((i % 3) as i64)));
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
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        match lane.as_str() {
            "hand" => decide!(hand, op, wire),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, op, wire),
            _ => panic!("unrecognized lane"),
        }
        assert!(wire.0.next().is_none(), "extra fields for {op}");
    }
}
