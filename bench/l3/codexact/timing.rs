// Measure typed streams only. Neither decoding nor rendering is in the timed region.
fn compare<H, G>(
    inputs: &[String],
    hand: fn(&str) -> H,
    generated: fn(&str) -> G,
    run_hand: fn(&H),
    run_generated: fn(&G),
) {
    use std::time::Instant;
    let h: Vec<_> = inputs.iter().map(|line| hand(line)).collect();
    let g: Vec<_> = inputs.iter().map(|line| generated(line)).collect();
    const ROUNDS: u128 = 10;
    fn sample<T>(batch: &[T], run: fn(&T)) -> u128 {
        let now = Instant::now();
        for _ in 0..ROUNDS {
            for input in batch {
                run(std::hint::black_box(input));
            }
        }
        now.elapsed().as_nanos() / ROUNDS
    }
    let mut a = [0; 9];
    let mut b = [0; 9];
    sample(&h, run_hand);
    sample(&g, run_generated);
    for i in 0..9 {
        if i % 2 == 0 {
            a[i] = sample(&h, run_hand);
            b[i] = sample(&g, run_generated);
        } else {
            b[i] = sample(&g, run_generated);
            a[i] = sample(&h, run_hand);
        }
    }
    a.sort_unstable();
    b.sort_unstable();
    eprintln!(
        "ns/batch (9 alternating pairs, 10 rounds) hand={} pruv={}",
        a[4], b[4]
    );
}

fn main() {
    let lines: Vec<_> = std::io::stdin()
        .lock()
        .lines()
        .map(Result::unwrap)
        .collect();
    if std::env::args().nth(1).as_deref() == Some("--timing") {
        compare(
            &lines,
            reference::decode,
            compiled::decode,
            reference::measure,
            compiled::measure,
        );
        return;
    }
    for line in lines {
        println!("{}\t{}", reference::run(&line), compiled::run(&line));
    }
}
