use std::time::{Duration, Instant};

fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();

    // Four children of two seconds each, on any number of CPUs: one after another they take eight.
    let start = Instant::now();
    let got = sol::naps(&child);
    let took = start.elapsed();
    assert!(got.iter().all(|&code| code == 0), "{got:?}");
    assert!(took < Duration::from_secs(7), "four workers took {took:?}");

    let got = sol::waited(&child);
    assert!(got.iter().enumerate().all(|(i, &code)| code == i as i64), "{got:?}");
    println!("par wait ok");
}
