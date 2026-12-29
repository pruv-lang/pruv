use std::time::{Duration, Instant};

const SPAWNED: i64 = 1;
const EXITED: i64 = 2;
const TIMED_OUT: i64 = 4;
const CANCELLED: i64 = 8;
const CODE_0: i64 = 16;

fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    let flag = pruv_fs::new_cancel(-1);

    // Four children of two seconds each: one after another they take eight.
    let start = Instant::now();
    let got = sol::together(&flag, &child);
    let took = start.elapsed();
    assert!(got.iter().all(|&g| g == SPAWNED | EXITED | CODE_0), "{got:?}");
    assert!(took < Duration::from_secs(7), "four workers took {took:?}");

    // A child that inherited another child's stdout would hold it past that call's deadline.
    for round in 0..3 {
        let got = sol::apart(&flag, &child);
        for (i, &g) in got.iter().enumerate() {
            if i % 16 == 0 {
                assert_eq!(g & (SPAWNED | TIMED_OUT), SPAWNED | TIMED_OUT, "round {round} item {i}: {g}");
            } else {
                // "x\n" is two bytes
                assert_eq!(g, 512 | SPAWNED | EXITED | CODE_0, "round {round} item {i}");
            }
        }
    }

    // Cancel once four children run at the same time: it ends all four, and the rest spawn nothing.
    let stop = std::sync::Arc::new(pruv_fs::new_cancel(-1));
    let other = stop.clone();
    let canceller = std::thread::spawn(move || {
        let limit = Instant::now() + Duration::from_secs(60);
        let running = || (0..8).filter(|i| std::path::Path::new(&format!("mark{i}")).exists()).count();
        while running() < 4 && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(5));
        }
        let seen = running();
        other.cancel();
        (seen, Instant::now())
    });
    let got = sol::stopped(&stop, &child, "mark");
    let (seen, cancelled_at) = canceller.join().unwrap();
    let took = cancelled_at.elapsed();
    assert_eq!(seen, 4, "children running at the cancel");
    assert!(took < Duration::from_secs(30), "the group ended {took:?} after the cancel");
    let spawned = got.iter().filter(|&&g| g & SPAWNED != 0).count();
    assert_eq!(spawned, 4, "{got:?}");
    for &g in got.iter() {
        assert_eq!(g & (CANCELLED | TIMED_OUT | CODE_0), CANCELLED, "{got:?}");
    }
    println!("par proc ok");
}
