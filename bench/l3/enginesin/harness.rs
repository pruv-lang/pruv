#[path = "hand/enginesin.rs"]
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

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "engine-pick" => {
                let x0 = $wire.string();
                println!("{}", $lane::engine_pick_ok(&x0));
            },
            "engine-list" => {
                let n = $wire.int();
                let x0: Vec<String> = (0..n).map(|_| $wire.string()).collect();
                println!("{}", $lane::engine_list_ok(&x0));
            },
            "batch-id" => {
                let x0 = $wire.string();
                println!("{}", $lane::batch_id_ok(&x0));
            },
            "thread-id" => {
                let x0 = $wire.string();
                println!("{}", $lane::thread_id_ok(&x0));
            },
            "check-engine" => {
                let x0 = $wire.int();
                let x1 = $wire.string();
                println!("{}", $lane::check_engine_verdict(x0, &x1));
            },
            "engine-path" => {
                let x0 = $wire.string();
                let x1 = $wire.int();
                let x2 = $wire.string();
                println!("{}", $lane::engine_path_verdict(&x0, x1, &x2));
            },
            "engine-install" => {
                let x0 = $wire.string();
                println!("{}", $lane::engine_install_verdict(&x0));
            },
            "engine-install-cancel" => {
                let x0 = $wire.string();
                let x1 = $wire.string();
                println!("{}", $lane::engine_install_cancel_verdict(&x0, &x1));
            },
            "engine-update" => {
                let x0 = $wire.string();
                println!("{}", $lane::engine_update_verdict(&x0));
            },
            "engine-update-cancel" => {
                let x0 = $wire.string();
                let x1 = $wire.string();
                println!("{}", $lane::engine_update_cancel_verdict(&x0, &x1));
            },
            "engine-update-all" => {
                let x0 = $wire.int();
                let n = $wire.int();
                let x1: Vec<String> = (0..n).map(|_| $wire.string()).collect();
                println!("{}", $lane::engine_update_all_verdict(x0, &x1));
            },
            "engine-update-all-cancel" => {
                let x0 = $wire.string();
                println!("{}", $lane::engine_update_all_cancel_verdict(&x0));
            },
            "engine-auto-update-state" => {
                println!("{}", $lane::engine_auto_update_state_verdict());
            },
            "engine-import-sources" => {
                println!("{}", $lane::engine_import_sources_verdict());
            },
            "engine-import-list" => {
                let x0 = $wire.string();
                let x1 = $wire.string();
                let x2 = $wire.flag();
                println!("{}", $lane::engine_import_list_verdict(&x0, &x1, x2));
            },
            "engine-import-open" => {
                let x0 = $wire.string();
                let x1 = $wire.string();
                let x2 = $wire.flag();
                let x3 = $wire.string();
                let x4 = $wire.flag();
                let x5 = $wire.int();
                println!("{}", $lane::engine_import_open_verdict(&x0, &x1, x2, &x3, x4, x5));
            },
            "sync-probe" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_probe_verdict(x0));
            },
            "sync-create" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_create_verdict(x0));
            },
            "sync-join" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_join_verdict(x0));
            },
            "sync-rejoin" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_rejoin_verdict(x0));
            },
            "sync-unlock" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_unlock_verdict(x0));
            },
            "sync-update" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_update_verdict(x0));
            },
            "sync-passphrase" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_passphrase_verdict(x0));
            },
            "sync-now" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_now_verdict(x0));
            },
            "sync-remove-device" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_remove_device_verdict(x0));
            },
            "sync-leave" => {
                let x0 = $wire.int();
                println!("{}", $lane::sync_leave_verdict(x0));
            },
            "session-take-over" => {
                let x0 = $wire.string();
                let x1 = $wire.string();
                let x2 = $wire.string();
                let x3 = $wire.flag();
                println!("{}", $lane::session_take_over_verdict(&x0, &x1, &x2, x3));
            },
            "system-resources" => {
                let x0 = $wire.int();
                println!("{}", $lane::system_resources_verdict(x0));
            },
            "system-resources-cleanup" => {
                println!("{}", $lane::system_resources_cleanup_verdict());
            },
            "local-model-unload" => {
                let x0 = $wire.flag();
                let x1 = $wire.string();
                let x2 = $wire.int();
                let x3 = $wire.string();
                println!("{}", $lane::local_model_unload_verdict(x0, &x1, x2, &x3));
            },
            _ => panic!("unrecognized operation"),
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    fn measure(run: &impl Fn(usize) -> bool) -> (f64, usize) {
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
        println!("{name}: {median:.3}x Pruv/hand (smoke)");
    }

    let good = ["kiro", "qwen", "gemini", "copilot", "cursor"].map(String::from).to_vec();
    let mut bad = good.clone();
    bad[4] = "invalid".into();
    let lists = [good, bad];
    compare("engine_update_all_verdict M", rounds,
        |i| hand::engine_update_all_verdict(black_box(1), black_box(&lists[i % 2])) != 0,
        |i| pruv::engine_update_all_verdict(black_box(1), black_box(&lists[i % 2])) != 0);
    let threads = ["a".repeat(200), "a".repeat(199) + "!"];
    compare("thread_id_ok L", rounds,
        |i| hand::thread_id_ok(black_box(threads[i % 2].as_str())),
        |i| pruv::thread_id_ok(black_box(threads[i % 2].as_str())));
    compare("system_resources_verdict tiny", rounds,
        |i| hand::system_resources_verdict(black_box((i % 3) as i64)) != 0,
        |i| pruv::system_resources_verdict(black_box((i % 3) as i64)) != 0);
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
