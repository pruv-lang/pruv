#[path = "hand/delegatein.rs"]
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

macro_rules! lane {
    ($name:ident, $port:ident, $byte:ty, $index:ty) => {
        mod $name {
            use super::{Wire, $port as port};

            pub fn decide(op: &str, w: &mut Wire<'_>) -> String {
                match op {
                    "digit" => port::digit(w.int() as $byte).to_string(),
                    "lower-hex" => port::lower_hex(w.int() as $byte).to_string(),
                    "id-byte" => port::id_byte(w.int() as $index, w.int() as $byte).to_string(),
                    "id" => port::id_ok(&w.string()).to_string(),
                    "utf16" => port::utf16_fits(&w.string(), w.int()).to_string(),
                    "task" => port::task_ok(&w.string()).to_string(),
                    "folder" => port::folder_ok(&w.string()).to_string(),
                    "version" => port::version_ok(&w.string()).to_string(),
                    "decision" => port::decision_code(&w.string()).to_string(),
                    "role" => port::role_code(&w.string()).to_string(),
                    "action" => port::change_action_code(&w.string()).to_string(),
                    "optional" => port::optional_ok(w.int(), w.flag()).to_string(),
                    "keep" => port::keep(w.int()).to_string(),
                    "skip" => port::skip_ok(w.int()).to_string(),
                    "apply-code" => port::apply_code(w.int()).to_string(),
                    "1" => port::stop_verdict(&w.string(), &w.string()).to_string(),
                    "2" => port::approval_verdict(&w.string(), &w.string(), &w.string(),
                        port::decision_code(&w.string())).to_string(),
                    "3" => port::retry_verdict(&w.string(), &w.string()).to_string(),
                    "4" => port::release_verdict(&w.string(), &w.string()).to_string(),
                    "5" => port::direct_verdict(&w.string(), &w.string(), w.flag(), &w.string(),
                        w.int(), port::role_code(&w.string()), w.int(), w.int(), &w.string(),
                        w.int(), w.int(), w.int()).to_string(),
                    "6" => port::view_verdict(&w.string(), &w.string(), port::change_action_code(&w.string()),
                        &w.string(), w.int()).to_string(),
                    "7" => port::change_verdict(&w.string(), &w.string(), port::change_action_code(&w.string()),
                        &w.string(), &w.string(), w.int()).to_string(),
                    "8" => port::steer_verdict(&w.string(), &w.string(), &w.string()).to_string(),
                    "0" => "0".to_owned(),
                    _ => panic!("unknown operation {op}"),
                }
            }

            #[cfg(not(hand_only))]
            pub fn perf_cell(cell: usize, s: &str) -> bool {
                match cell {
                    0 => port::task_ok(s),
                    1 => port::role_code(s) == 9,
                    // LMAPJE-P1 tiny-call shape. Action undo takes only the reference checks.
                    2 => port::change_verdict(s, s, 2, "", "", 0) == 3,
                    _ => unreachable!(),
                }
            }
        }
    }
}

lane!(hand_lane, hand, u8, usize);
#[cfg(not(hand_only))]
lane!(pruv_lane, pruv, i64, i64);

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    let task = "한".repeat(20_000);
    let cells = [
        ("task_ok L", task.as_str(), 2_000),
        ("role_code", "translate", 200_000),
        ("tiny change verdict", "abcdef00-1234-abcd-5678-0123456789ab", 200_000),
    ];
    let lanes: [fn(usize, &str) -> bool; 2] = [hand_lane::perf_cell, pruv_lane::perf_cell];
    for (cell, (name, input, iterations)) in cells.into_iter().enumerate() {
        let mut elapsed = [0.0; 2];
        for round in 0..rounds {
            for lane in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                for _ in 0..iterations {
                    assert!(black_box(lanes[lane](black_box(cell), black_box(input))));
                }
                elapsed[lane] += start.elapsed().as_secs_f64();
            }
        }
        println!("{name}: {:.2}x Pruv/hand (smoke)", elapsed[1] / elapsed[0]);
    }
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
        println!("{out}");
    }
}
