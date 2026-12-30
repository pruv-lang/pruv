use std::sync::Arc;
use std::time::{Duration, Instant};

fn flag() -> Arc<pruv_fs::Cancel> {
    Arc::new(pruv_fs::new_cancel(-1))
}

fn main() {
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    // the "hold" child prints "ready" and stays silent for two minutes
    let run = |stop: &pruv_fs::Cancel, limit: i64| {
        let t = Instant::now();
        let s = sol::session(stop, &file, "hold", "", "", b"ready", b"x\r", limit);
        assert!(s.gone, "the child is gone when the call returns");
        (s.end, s.answered, t.elapsed())
    };

    let (end, answered, took) = run(&flag(), 10000);
    assert_eq!((end, answered), (1, true), "time limit");
    assert!(took >= Duration::from_millis(10000) && took < Duration::from_secs(30), "limit after {took:?}");

    let stop = flag();
    let other = stop.clone();
    let h = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        other.cancel();
    });
    let (end, answered, took) = run(&stop, 60000);
    assert_eq!((end, answered), (2, true), "stopped while silent");
    assert!(took < Duration::from_secs(30), "stopped after {took:?}");
    h.join().unwrap();

    let set = flag();
    set.cancel();
    let (end, _, took) = run(&set, 60000);
    assert_eq!(end, 2, "stopped before the call");
    assert!(took < Duration::from_secs(30), "stopped after {took:?}");

    println!("terminal limits");
}
