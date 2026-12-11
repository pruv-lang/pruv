#![allow(dead_code)]

#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;
mod perf;

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str {
        self.0.next().expect("fixture token")
    }
    fn optional(&mut self) -> Option<String> {
        let word = self.word();
        (word != "-").then(|| {
            assert!(word.starts_with('x'));
            let bytes = (1..word.len()).step_by(2)
                .map(|index| u8::from_str_radix(&word[index..index + 2], 16).unwrap())
                .collect();
            String::from_utf8(bytes).unwrap()
        })
    }
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let count: usize = self.word().parse().unwrap();
        (0..count).map(|_| read(self)).collect()
    }
}

fn f64_of(bits: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(bits, 16).unwrap())
}

fn known(room: f64, chars: f64) -> String {
    format!("K {:016x} {:016x}", room.to_bits(), chars.to_bits())
}

macro_rules! lane {
    ($name:ident, $api:ident) => {
        mod $name {
            use super::*;
            use crate::$api::*;

            struct Fixture {
                temporary: bool,
                slot: String,
                bindings: Vec<Binding>,
                prior: Vec<Turn>,
            }

            fn fixture(input: &mut Input) -> Fixture {
                let temporary = input.word() == "1";
                let slot = input.optional().unwrap();
                let bindings = input.list(|row| Binding {
                    slot: row.optional().unwrap(),
                    thread_id: row.optional(),
                });
                let prior = input.list(|row| {
                    let max = row.word();
                    let context = (max != "-").then(|| Context {
                        max: f64_of(max),
                        tokens: f64_of(row.word()),
                    });
                    let execution = row.optional().map(|engine| Execution {
                        engine,
                        account: row.optional(),
                    });
                    Turn { context, execution }
                });
                assert!(input.0.next().is_none(), "trailing fixture tokens");
                for turn in &prior {
                    if let Some(exec) = &turn.execution {
                        // The proof assumes these bounds at the host entry.
                        assert!((exec.engine.len() as u64) < (1_u64 << 39));
                        assert!(exec.account.as_ref().map_or(true, |id| (id.len() as u64) <= (1_u64 << 39)));
                    }
                }
                Fixture { temporary, slot, bindings, prior }
            }

            pub fn run(line: &str) -> String {
                let Fixture { temporary, slot, bindings, prior } = fixture(&mut Input(line.split_whitespace()));
                let result = source_budget(temporary, &bindings, &slot, &prior);
                let note = match result.note {
                    Note::Unknown => "U - -".into(),
                    Note::Known(room, chars) => known(room, chars),
                };
                let wire = match result.wire {
                    Wire::Unknown => "U - -".into(),
                    Wire::Known(room, chars) => known(room, chars),
                };
                format!("{:016x} {} {note} {wire}", result.chars.to_bits(), u8::from(result.known))
            }

            pub fn measure(line: &str, calls: usize) {
                let Fixture { temporary, slot, bindings, prior } = fixture(&mut Input(line.split_whitespace()));
                perf::measure(calls, || {
                    let result = std::hint::black_box(source_budget(
                        std::hint::black_box(temporary),
                        std::hint::black_box(&bindings),
                        std::hint::black_box(&slot),
                        std::hint::black_box(&prior),
                    ));
                    result.chars.to_bits() ^ u64::from(result.known)
                });
            }
        }
    };
}
lane!(reference, hand);
#[cfg(not(hand_only))]
lane!(compiled, sol);

fn main() {
    let mut args = std::env::args_os().skip(1);
    let data = std::fs::read_to_string(args.next().unwrap()).unwrap();
    if let Some(calls) = args.next() {
        let calls = calls.to_str().unwrap().parse().unwrap();
        let fixture = data.lines().next().unwrap();
        #[cfg(hand_only)]
        reference::measure(fixture, calls);
        #[cfg(not(hand_only))]
        compiled::measure(fixture, calls);
        return;
    }
    for line in data.lines() {
        #[cfg(hand_only)]
        let answer = reference::run(line);
        #[cfg(not(hand_only))]
        let answer = compiled::run(line);
        println!("{answer}");
    }
}
