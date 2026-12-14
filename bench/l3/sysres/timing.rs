// Same synthetic strings as the oracle. No JSON, host effects or allocation in the timed region.
fn timed(inputs: &[&str], parse: impl Fn(&str) -> Option<(f64, f64)>) -> f64 {
    use std::hint::black_box;
    let start = std::time::Instant::now();
    for _ in 0..40000 {
        for s in inputs {
            let _ = black_box(parse(black_box(*s)));
        }
    }
    start.elapsed().as_secs_f64() * 1e9 / (40000 * inputs.len()) as f64
}
fn timing(inputs: &[&str]) {
    let hand = || {
        timed(inputs, |s| {
            process::hand::parse_proc_stat(s).map(|v| (v.start, v.ticks))
        })
    };
    let generated = || {
        timed(inputs, |s| {
            process::generated::parse_proc_stat(s).map(|v| (v.start, v.ticks))
        })
    };
    hand();
    generated();
    let mut pairs = Vec::new();
    for i in 0..12 {
        if i % 2 == 0 {
            pairs.push((hand(), generated()));
        } else {
            let p = generated();
            pairs.push((hand(), p));
        }
    }
    println!("{}", serde_json::to_string(&pairs).unwrap());
}
