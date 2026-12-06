#[path = "hand/schedulein.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn string(&mut self) -> String {
        let word = self.word();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

macro_rules! lane {
    ($module:ident, $solver:ident) => {
        mod $module {
            use super::{Wire, $solver as port};

            fn id(w: &mut Wire, reference: bool) -> (i64, bool) {
                let state = w.int();
                let s = w.string();
                let valid = if reference { port::schedule_ref_ok(&s) } else { port::id_ok(&s) };
                (state, state == 2 && valid)
            }

            fn short(w: &mut Wire, field: i64, nonempty: bool) -> (i64, bool) {
                let state = w.int();
                let s = w.string();
                (state, state == 2 && port::text_ok(field, &s, nonempty))
            }

            fn optional(pair: (i64, bool)) -> bool { port::optional_ok(pair.0, pair.1) }

            fn chain(w: &mut Wire, nullable: bool) -> (i64, bool) {
                let state = w.int();
                let object = port::chain_verdict(state == 2, w.flag(), w.flag(), w.flag());
                (state, port::optional_ok(state, object) || (nullable && port::nullable_ok(state, object)))
            }

            fn settings(w: &mut Wire, out: &mut Vec<i64>) -> bool {
                let state = w.int();
                let command = short(w, 2, false);
                let numbers = [w.int(), w.int(), w.int(), w.int()];
                let deliver = w.int();
                let session = short(w, 3, false);
                let prefix = short(w, 4, false);
                let (chain, chain_ok) = chain(w, true);
                let deliver_ok = port::deliver_verdict(deliver == 2, session.1, optional(prefix));
                let object = port::settings_verdict(state == 2, optional(command),
                    port::optional_ok(numbers[0], true), port::optional_ok(numbers[1], true),
                    port::optional_ok(numbers[2], true), port::optional_ok(numbers[3], true),
                    port::optional_ok(deliver, deliver_ok) || port::nullable_ok(deliver, deliver_ok),
                    chain_ok);
                out.push(port::settings_keep(state));
                if state == 2 {
                    out.push(port::keep(command.0));
                    out.extend(numbers.map(port::keep));
                    out.push(port::settings_keep(deliver));
                    if deliver == 2 { out.push(port::keep(prefix.0)); }
                    out.push(port::settings_keep(chain));
                }
                port::nullable_ok(state, object)
            }

            fn wait_answer(w: &mut Wire, reference: bool) -> bool {
                let event = id(w, false).1;
                let record = w.flag();
                let count = w.int();
                let mut entries = true;
                for _ in 0..count {
                    let key = short(w, 6, false).1;
                    let value = short(w, 7, false).1;
                    entries &= port::wait_field_verdict(key, value);
                }
                port::wait_answer_verdict(reference, event, record, count, entries)
            }

            fn export(w: &mut Wire) -> bool {
                let array = w.flag();
                let n = w.int();
                let mut strings = true;
                let ids: Vec<_> = (0..n).map(|_| {
                    strings &= w.int() == 2;
                    w.string()
                }).collect();
                port::export_verdict(array, strings, &port::id_rows_new(ids))
            }

            fn import_item(w: &mut Wire, out: &mut Vec<i64>) -> bool {
                let object = w.flag();
                let reference = short(w, 8, true).1;
                let name = short(w, 8, false).1;
                let definition = w.flag();
                let action = w.int();
                let command = short(w, 2, false).1;
                let (idle, retry, delay, daily) = (w.flag(), w.flag(), w.flag(), w.flag());
                let deliver = w.int();
                let prefix = short(w, 4, false);
                let (chain, chain_ok) = chain(w, false);
                let deliver_ok = port::export_deliver_verdict(deliver == 2, optional(prefix));
                let action_ok = port::export_action_verdict(action == 2, command, idle, retry,
                    delay, daily, port::optional_ok(deliver, deliver_ok), chain_ok);
                let needs_array = w.flag();
                let count = w.int();
                let mut entries = true;
                for _ in 0..count {
                    entries &= port::need_verdict(w.flag(), short(w, 6, false).1, short(w, 8, false).1);
                }
                out.push(port::keep(action));
                if action == 2 {
                    out.push(port::keep(deliver));
                    if deliver == 2 { out.push(port::keep(prefix.0)); }
                    out.push(port::keep(chain));
                }
                port::export_item_verdict(object, reference, name, definition,
                    port::optional_ok(action, action_ok), port::needs_verdict(needs_array, count, entries))
            }

            fn import(w: &mut Wire, out: &mut Vec<i64>, issue: &mut i64) -> bool {
                let header = port::bundle_header_verdict(
                    w.flag(), &w.string(), w.flag(), w.int(), short(w, 9, false).1);
                let array = w.flag();
                let count = w.int();
                let mut first = None;
                for index in 0..count {
                    if !import_item(w, out) && first.is_none() { first = Some(index); }
                }
                if let Some(index) = first {
                    *issue = port::import_item_index(header && array, true, index);
                }
                port::import_verdict(header, array, count, first.is_none())
            }

            pub fn decide(op: &str, w: &mut Wire) -> Vec<i64> {
                let mut out = vec![1];
                let mut issue = 0;
                let ok = match op {
                    "schedule-save" => {
                        let request = id(w, false).1;
                        let id = id(w, false);
                        let form = w.int();
                        let command = w.int();
                        out.extend([port::keep(id.0), port::keep(form), port::keep(command)]);
                        port::schedule_save_verdict(request, optional(id),
                            port::optional_ok(form, true), port::optional_ok(command, true), w.flag())
                    }
                    "schedule-link" => port::schedule_link_verdict(id(w, false).1, w.flag()),
                    "schedule-precheck-get" => port::schedule_precheck_verdict(id(w, false).1),
                    "schedule-local-log" => {
                        let id = id(w, false).1;
                        let state = w.int();
                        let integer = w.flag();
                        let value = w.int();
                        out.push(port::keep(state));
                        port::schedule_log_verdict(id, port::offset_ok(state != 0, integer, value))
                    }
                    "schedule-action" => {
                        let reference = id(w, true).1;
                        let action = port::action_code(&w.string());
                        let request = id(w, false);
                        let event = short(w, 1, true);
                        out.extend([action, port::keep(request.0), port::keep(event.0)]);
                        port::schedule_action_verdict(reference, action, optional(request), optional(event))
                    }
                    "schedule-list" => port::schedule_list_verdict(),
                    "schedule-finish" => {
                        let id = id(w, false).1;
                        let note = w.int();
                        out.push(port::keep(note));
                        port::schedule_finish_verdict(id, port::optional_ok(note, true))
                    }
                    "task" => {
                        let kind = w.int();
                        let reference = id(w, true).1;
                        let details = match kind {
                            2 => settings(w, &mut out),
                            6 => port::dry_run_get_verdict(reference, id(w, false).1),
                            7 => {
                                let event = id(w, false);
                                out.push(port::keep(event.0));
                                port::retry_verdict(reference, optional(event))
                            }
                            10 => port::shot_get_verdict(reference, short(w, 5, false).1),
                            11 => wait_answer(w, reference),
                            12 => export(w),
                            13 => import(w, &mut out, &mut issue),
                            _ => true,
                        };
                        port::task_verdict(kind, reference, details)
                    }
                    "issue" => return vec![port::import_item_index(w.flag(), w.flag(), w.int())],
                    _ => panic!("unknown operation {op}"),
                };
                if ok { out } else { vec![0, issue] }
            }

            #[cfg(not(hand_only))]
            pub fn perf_rows(ids: &Vec<String>) -> port::IdRows {
                port::id_rows_new(ids.clone())
            }

            #[cfg(not(hand_only))]
            pub fn perf_build(ids: &Vec<String>) -> bool {
                port::export_verdict(true, true, &port::id_rows_new(ids.clone()))
            }

            #[cfg(not(hand_only))]
            pub fn perf_cell(cell: usize, rows: &port::IdRows, command: &str) -> bool {
                match cell {
                    0 | 1 => port::export_verdict(true, true, rows),
                    2 => port::settings_verdict(true, port::text_ok(2, command, false),
                        true, true, true, true, true, true),
                    3 => port::offset_ok(true, true, 0),
                    _ => unreachable!(),
                }
            }

        }
    }
}

lane!(hand_lane, hand);
#[cfg(not(hand_only))]
lane!(pruv_lane, pruv);

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    let id = "abcdef00-1234-abcd-5678-0123456789ab";
    let command = "한".repeat(900);
    let names = ["export ids M", "export ids L", "settings verdict M", "tiny offset verdict"];
    for (cell, name) in names.iter().enumerate() {
        let ids = vec![id.to_owned(); if cell == 0 { 32 } else { 100 }];
        // The validated record is built once at the boundary, outside the timed calls.
        let (hand_rows, pruv_rows) = (hand_lane::perf_rows(&ids), pruv_lane::perf_rows(&ids));
        let mut elapsed = [0.0; 2];
        for round in 0..rounds {
            for lane in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                for _ in 0..20_000 {
                    let ok = if lane == 0 {
                        hand_lane::perf_cell(black_box(cell), black_box(&hand_rows), black_box(&command))
                    } else {
                        pruv_lane::perf_cell(black_box(cell), black_box(&pruv_rows), black_box(&command))
                    };
                    assert!(black_box(ok));
                }
                elapsed[lane] += start.elapsed().as_secs_f64();
            }
        }
        println!("{name}: {:.2}x Pruv/hand (smoke)", elapsed[1] / elapsed[0]);
    }
    // One-time cost of building the record from owned ids (clone + build + check).
    let ids = vec![id.to_owned(); 100];
    let mut elapsed = [0.0; 2];
    for round in 0..rounds {
        for lane in [round % 2, 1 - round % 2] {
            let start = Instant::now();
            for _ in 0..20_000 {
                let ok = if lane == 0 { hand_lane::perf_build(black_box(&ids)) } else { pruv_lane::perf_build(black_box(&ids)) };
                assert!(black_box(ok));
            }
            elapsed[lane] += start.elapsed().as_secs_f64();
        }
    }
    println!("export ids L build: {:.2}x Pruv/hand (smoke)", elapsed[1] / elapsed[0]);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let mut w = Wire(line.split_whitespace());
        let op = w.0.next().unwrap();
        let out = match args[1].as_str() {
            "hand" => hand_lane::decide(op, &mut w),
            #[cfg(not(hand_only))]
            "pruv" => pruv_lane::decide(op, &mut w),
            _ => panic!("unknown lane"),
        };
        assert!(w.0.next().is_none(), "trailing wire data for {op}");
        println!("{out:?}");
    }
}
