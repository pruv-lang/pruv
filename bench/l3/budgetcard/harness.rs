#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() != 0 }
    fn text(&mut self) -> String {
        let hex = self.0.next().unwrap().strip_prefix('x').unwrap().as_bytes();
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn list<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        let len = self.number();
        (0..len).map(|_| read(self)).collect()
    }
}

fn show(values: impl IntoIterator<Item = i64>) -> String {
    values.into_iter().map(|value| value.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let entry = input.0.next().unwrap();
        let output = match entry {
            "size_at" => {
                let i = input.number();
                let result = $module::size_at(i);
                result.to_string()
            },
            "default_budget" => {
                let result = $module::default_budget();
                show([result.time, result.delegations, result.commands, result.reviews, result.checks])
            },
            "card_folds_max" => {
                let result = $module::card_folds_max();
                result.to_string()
            },
            "extended_limits" => {
                let limits = $module::Limits { time: input.number(), delegations: input.number(), commands: input.number(), reviews: input.number(), checks: input.number() };
                let has_unit = input.flag();
                let unit = $module::Limits { time: input.number(), delegations: input.number(), commands: input.number(), reviews: input.number(), checks: input.number() };
                let n = input.number();
                let result = $module::extended_limits(limits, has_unit, unit, n);
                show([result.time, result.delegations, result.commands, result.reviews, result.checks])
            },
            "extend_items_plan" => {
                let reason = input.number();
                let limits = $module::Limits { time: input.number(), delegations: input.number(), commands: input.number(), reviews: input.number(), checks: input.number() };
                let has_unit = input.flag();
                let unit = $module::Limits { time: input.number(), delegations: input.number(), commands: input.number(), reviews: input.number(), checks: input.number() };
                let result = $module::extend_items_plan(reason, limits, has_unit, unit);
                show(result.as_slice().iter().flat_map(|item| [item.size, item.lead, item.value]))
            },
            "planned_count" => {
                let statuses = input.list(Input::number);
                let result = $module::planned_count(&statuses);
                result.to_string()
            },
            "incomplete_of" => {
                let has_card = input.flag();
                let has_targets = input.flag();
                let unknown = input.number();
                let statuses = input.list(Input::number);
                let result = $module::incomplete_of(has_card, has_targets, unknown, &statuses);
                i64::from(result).to_string()
            },
            "visible_parts" => {
                let has_budget = input.flag();
                let state = input.number();
                let has_card = input.flag();
                let has_auto = input.flag();
                let auto_stopped = input.flag();
                let result = $module::visible_parts(has_budget, state, has_card, has_auto, auto_stopped);
                result.to_string()
            },
            "collapsed_of" => {
                let chosen = input.number();
                let halted = input.flag();
                let detail = input.number();
                let incomplete = input.flag();
                let result = $module::collapsed_of(chosen, halted, detail, incomplete);
                i64::from(result).to_string()
            },
            "toggle_card_plan" => {
                let keys = input.list(Input::text);
                let flags = input.list(Input::flag);
                let key = input.text();
                let halted = input.flag();
                let detail = input.number();
                let incomplete = input.flag();
                let result = $module::toggle_card_plan(&keys, &flags, &key, halted, detail, incomplete);
                show([result.found, i64::from(result.next), result.evict])
            },
            "verify_state_code" => {
                let status = input.number();
                let result = $module::verify_state_code(status);
                result.to_string()
            },
            "card_sections" => {
                let collapsed = input.flag();
                let done_len = input.number();
                let verify_len = input.number();
                let has_targets = input.flag();
                let note_len = input.number();
                let conflicts_len = input.number();
                let incomplete = input.flag();
                let result = $module::card_sections(collapsed, done_len, verify_len, has_targets, note_len, conflicts_len, incomplete);
                show([i64::from(result.incomplete), i64::from(result.collapsed), i64::from(result.body), i64::from(result.done), i64::from(result.verify), i64::from(result.targets), i64::from(result.note), i64::from(result.conflicts)])
            },
            "detail_gate" => {
                let has_card = input.flag();
                let has_turn_budget = input.flag();
                let turn_id = input.text();
                let budget_id = input.text();
                let has_budget = input.flag();
                let state = input.number();
                let has_auto = input.flag();
                let auto_stopped = input.flag();
                let result = $module::detail_gate(has_card, has_turn_budget, &turn_id, &budget_id, has_budget, state, has_auto, auto_stopped);
                i64::from(result).to_string()
            },
            "go_next" => {
                let has_last = input.flag();
                let last = input.number();
                let n = input.number();
                let result = $module::go_next(has_last, last, n);
                result.to_string()
            },
            "owner_pick" => {
                let delegations = input.list(Input::text);
                let sessions = input.list(Input::text);
                let target = input.text();
                let result = $module::owner_pick(&delegations, &sessions, &target);
                result.to_string()
            },
            "go_action" => {
                let owner = input.text();
                let has_pane_session = input.flag();
                let pane_id = input.text();
                let owner_exists = input.flag();
                let result = $module::go_action(&owner, has_pane_session, &pane_id, owner_exists);
                result.to_string()
            },
            "clock_needed" => {
                let terminal = input.flag();
                let showing_new = input.flag();
                let has_session = input.flag();
                let active_since_len = input.number();
                let result = $module::clock_needed(terminal, showing_new, has_session, active_since_len);
                i64::from(result).to_string()
            },
            "clear_needed" => {
                let has_key = input.flag();
                let hidden = input.flag();
                let result = $module::clear_needed(has_key, hidden);
                i64::from(result).to_string()
            },
            "menu_disabled" => {
                let input_open = input.flag();
                let block_reason_len = input.number();
                let result = $module::menu_disabled(input_open, block_reason_len);
                i64::from(result).to_string()
            },
            "render_gate" => {
                let terminal = input.flag();
                let showing_new = input.flag();
                let has_session = input.flag();
                let has_budget = input.flag();
                let state = input.number();
                let has_card = input.flag();
                let has_auto = input.flag();
                let auto_stopped = input.flag();
                let result = $module::render_gate(terminal, showing_new, has_session, has_budget, state, has_card, has_auto, auto_stopped);
                show([i64::from(result.clear), i64::from(result.usage), i64::from(result.bar), i64::from(result.card)])
            },
            "redraw_code" => {
                let hidden = input.flag();
                let same_object = input.flag();
                let fold_equal = input.flag();
                let key_equal = input.flag();
                let result = $module::redraw_code(hidden, same_object, fold_equal, key_equal);
                result.to_string()
            },
            "menu_groups_plan" => {
                let has_state = input.flag();
                let halted = input.flag();
                let has_card = input.flag();
                let collapsed = input.flag();
                let result = $module::menu_groups_plan(has_state, halted, has_card, collapsed);
                show(result.as_slice().iter().copied())
            },
            "bar_plan" => {
                let halted = input.flag();
                let reason = input.number();
                let stopped = input.number();
                let busy = input.flag();
                let input_open = input.flag();
                let block_reason_len = input.number();
                let limits = $module::Limits { time: input.number(), delegations: input.number(), commands: input.number(), reviews: input.number(), checks: input.number() };
                let has_unit = input.flag();
                let unit = $module::Limits { time: input.number(), delegations: input.number(), commands: input.number(), reviews: input.number(), checks: input.number() };
                let result = $module::bar_plan(halted, reason, stopped, busy, input_open, block_reason_len, limits, has_unit, unit);
                show([i64::from(result.full), i64::from(result.title), i64::from(result.stopped_link), i64::from(result.after), result.after_value, i64::from(result.overrun), i64::from(result.actions), i64::from(result.disabled), i64::from(result.blocked_title)])
            },
            _ => panic!("Unknown entry: {entry}"),
        };
        assert!(input.0.next().is_none(), "Extra case fields");
        output
    }};
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    let keys: Vec<_> = (0..200).map(|i| format!("session-{i}")).collect();
    let flags: Vec<_> = (0..200).map(|i| i % 2 == 0).collect();
    let missing = String::from("other-session");

    macro_rules! sample {
        ($module:ident, $cell:expr, $calls:expr) => {{
            let start = Instant::now();
            let mut checksum = 0;
            for i in 0..$calls {
                let i = black_box(i);
                let value = match $cell {
                    "visible_parts M" => $module::visible_parts(true, i % 3, i % 2 == 0, true, i % 7 == 0),
                    "toggle_card_plan L" => {
                        let key = if i % 5 == 0 { &missing } else { &keys[i as usize % keys.len()] };
                        let result = $module::toggle_card_plan(black_box(&keys), black_box(&flags),
                            black_box(key.as_str()), false, i % 3, i % 7 == 0);
                        result.found + result.evict + i64::from(result.next)
                    }
                    _ => {
                        let groups = $module::menu_groups_plan(true, i % 2 == 0, i % 5 != 0, i % 3 == 0);
                        groups.as_slice().iter().sum()
                    }
                };
                checksum += black_box(value);
            }
            (start.elapsed().as_nanos() as f64 / $calls as f64, checksum)
        }};
    }
    for (cell, calls) in [("visible_parts M", 5_000_000), ("toggle_card_plan L", 100_000),
                           ("menu_groups_plan M", 2_000_000)] {
        let mut hand_times = Vec::new();
        let mut pruv_times = Vec::new();
        for round in 0..rounds {
            let (hand, pruv) = if round % 2 == 0 {
                (sample!(hand, cell, calls), sample!(sol, cell, calls))
            } else {
                let pruv = sample!(sol, cell, calls);
                (sample!(hand, cell, calls), pruv)
            };
            assert_eq!(hand.1, pruv.1);
            hand_times.push(hand.0);
            pruv_times.push(pruv.0);
        }
        hand_times.sort_by(f64::total_cmp);
        pruv_times.sort_by(f64::total_cmp);
        let (hand, pruv) = (hand_times[rounds / 2], pruv_times[rounds / 2]);
        println!("{cell}: hand {hand:.2} ns/call, Pruv {pruv:.2} ns/call, {:.2}x", pruv / hand);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = run_case!(hand, line);
        #[cfg(pruv)]
        println!("{hand}|{}", run_case!(sol, line));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
