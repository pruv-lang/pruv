#[path = "hand/projgroupin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn field(&mut self) -> (i64, String) {
        let tag = self.int();
        let word = self.0.next().unwrap();
        let bytes = if word == "-" { Vec::new() } else {
            (0..word.len()).step_by(2)
                .map(|i| u8::from_str_radix(&word[i..i+2], 16).unwrap()).collect()
        };
        (tag, String::from_utf8(bytes).unwrap())
    }
    fn array(&mut self) -> (bool, Vec<(i64, String)>) {
        let shape = self.int();
        let count = self.int();
        (shape >= 0, (0..count).map(|_| self.field()).collect())
    }
}

macro_rules! lane {
    ($lane:ident, $port:ident) => {
        mod $lane {
            use super::{Wire, $port as port};

            fn id((tag, value): (i64, String)) -> bool {
                tag == 2 && port::id_ok(&value)
            }
            pub fn name(raw: &str) -> (i64, i64, i64) {
                let lo = port::trim_lo(raw);
                let hi = port::trim_hi(raw, lo);
                let trimmed = &raw[usize::try_from(lo).unwrap()..usize::try_from(hi).unwrap()];
                (port::name_code(raw, trimmed), lo, hi)
            }
            fn rule(w: &mut Wire, object: bool) -> (bool, Vec<i64>, i64, Vec<String>) {
                let (states_shape, states) = w.array();
                let (activity_tag, activity) = w.field();
                let (ids_shape, group_ids) = w.array();
                let states: Vec<_> = states.into_iter().map(|(tag, value)| {
                    if tag == 2 { port::state_code(&value) } else { 0 }
                }).collect();
                let activity = port::activity_code(&activity);
                let ids_ok = group_ids.iter().all(|(tag, value)| {
                    *tag == 2 && port::group_id_code(value) >= 0
                });
                let ok = port::rule_verdict(object,
                    states_shape && states.iter().all(|&code| code != 0),
                    activity_tag == 0 || (activity_tag == 2 && activity != 0),
                    ids_shape && ids_ok);
                (ok, states, activity, group_ids.into_iter().map(|(_, value)| value).collect())
            }
            pub fn eval(w: &mut Wire) -> Vec<i64> {
                let kind = w.int();
                let (name_tag, raw) = w.field();
                let (name_code, lo, hi) = if name_tag == 2 { name(&raw) } else { (0, 0, 0) };
                if kind == 8 { return vec![name_code, lo, hi, i64::from(port::has_control(&raw))]; }

                let project = w.field();
                let project_present = project.0 != 0;
                let project_ok = id(project);
                let group = w.field();
                let group_null = group.0 == 1;
                let group_ok = id(group);
                let group_code = if group_null { 1 } else if group_ok { 2 } else { 0 };
                let group_key = w.int() == 1;
                let filter_ok = id(w.field());
                let move_code = w.int();
                let rule_present = w.int() == 1;
                let object = w.int() == 1;
                let (rule_ok, states, activity, ids) = rule(w, object);
                let code = match kind {
                    1 => port::create_group_verdict(name_code, !project_present || project_ok),
                    2 => port::update_group_verdict(group_ok, name_tag != 0, name_code, move_code),
                    3 => port::delete_group_verdict(group_ok),
                    4 => port::set_group_verdict(project_ok, group_key, group_code),
                    5 => port::create_filter_verdict(name_code, rule_ok),
                    6 => port::update_filter_verdict(filter_ok, name_tag != 0, name_code, rule_present, rule_ok),
                    7 => port::delete_filter_verdict(filter_ok),
                    _ => 0,
                };
                let mut out = vec![code];
                if code != 1 { return out; }
                if matches!(kind, 1 | 2 | 5 | 6) && name_tag == 2 { out.extend([lo, hi]); }
                match kind {
                    1 => out.push(i64::from(project_present)),
                    2 => out.push(move_code),
                    4 => out.push(group_code),
                    5 | 6 if rule_present => {
                        let codes = port::dedupe_states(&states);
                        let indices = port::dedupe_ids(&ids);
                        out.push(if codes.len() == 0 { -1 } else { codes.len().try_into().unwrap() });
                        out.extend_from_slice(codes.as_slice());
                        out.push(activity);
                        out.push(if indices.len() == 0 { -1 } else { indices.len().try_into().unwrap() });
                        out.extend_from_slice(indices.as_slice());
                    }
                    _ => {}
                }
                out
            }
            pub fn ids(ids: &Vec<String>) { std::hint::black_box(port::dedupe_ids(ids)); }
            pub fn tiny(key: bool) -> i64 { port::set_group_verdict(true, key, 1) }
        }
    };
}

lane!(baseline, hand);
#[cfg(not(hand_only))]
lane!(compiled, pruv);

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    fn measure<T>(mut run: impl FnMut(usize) -> T, n: usize, rounds: usize) -> f64 {
        (0..rounds).map(|_| {
            let start = Instant::now();
            for i in 0..n { black_box(run(i)); }
            start.elapsed().as_secs_f64()
        }).fold(f64::INFINITY, f64::min)
    }
    fn report<T>(label: &str, n: usize, rounds: usize,
                 hand: impl FnMut(usize) -> T, pruv: impl FnMut(usize) -> T) {
        let hand = measure(hand, n, rounds);
        let pruv = measure(pruv, n, rounds);
        println!("{label:20} {:.2}x Pruv/hand", pruv / hand);
    }

    let long = "前".repeat(32768);
    report("name_code L", 500, rounds,
        |_| baseline::name(black_box(&long)), |_| compiled::name(black_box(&long)));
    for (label, size, repeats) in [("dedupe_ids M", 256, 2000), ("dedupe_ids L", 8192, 80)] {
        let ids: Vec<_> = (0..size).map(|i| format!("00000000-0000-0000-0000-{:012x}", i % (size / 2))).collect();
        report(label, repeats, rounds,
            |_| baseline::ids(black_box(&ids)), |_| compiled::ids(black_box(&ids)));
    }
    report("set_group tiny", 1000000, rounds,
        |i| baseline::tiny(black_box(i % 2 == 0)), |i| compiled::tiny(black_box(i % 2 == 0)));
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
        let mut wire = Wire(line.split_whitespace());
        let out = match args[1].as_str() {
            "hand" => baseline::eval(&mut wire),
            #[cfg(not(hand_only))]
            "pruv" => compiled::eval(&mut wire),
            _ => panic!("Unknown lane"),
        };
        assert!(wire.0.next().is_none(), "Unread fixture fields");
        println!("{out:?}");
    }
}
