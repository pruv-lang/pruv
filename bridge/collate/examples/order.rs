//! Emit [stable input indices, signs] for variant then base, plain then numeric within each.
use std::io::{self, BufReader, BufWriter, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fixed = std::env::args().nth(1).as_deref() == Some("fixed");
    let input: Vec<String> = serde_json::from_reader(BufReader::new(io::stdin().lock()))?;
    let mut out = BufWriter::new(io::stdout().lock());
    let modes: [fn(&str, &str) -> i64; 4] = [
        pruv_collate::root,
        pruv_collate::root_numeric,
        pruv_collate::root_base,
        pruv_collate::root_numeric_base,
    ];
    for compare in modes {
        let cmp = |i: usize, j: usize| compare(&input[i], &input[j]);
        let mut order: Vec<_> = (0..input.len()).collect();
        order.sort_by(|&i, &j| cmp(i, j).cmp(&0));
        let mut signs = String::new();
        let mut push = |i, j| {
            signs.push(match cmp(i, j) {
                -1 => '0',
                0 => '1',
                1 => '2',
                n => panic!("invalid comparison {n}"),
            });
        };
        if fixed {
            for i in 0..input.len() {
                for j in 0..input.len() {
                    push(i, j);
                }
            }
        } else {
            for pair in order.windows(2) {
                push(pair[0], pair[1]);
                push(pair[1], pair[0]);
            }
        }
        serde_json::to_writer(&mut out, &(order, signs))?;
        writeln!(out)?;
    }
    out.flush()?;
    Ok(())
}
