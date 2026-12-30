use std::sync::Arc;
use std::time::{Duration, Instant};

fn flag() -> Arc<pruv_fs::Cancel> {
    Arc::new(pruv_fs::new_cancel(-1))
}

fn main() {
    let set = flag();
    set.cancel();
    assert_eq!(sol::stopped(&set, false), 1, "set before the call");
    assert_eq!(sol::two(&set), 3, "two slots of one flag");
    assert_eq!(sol::quiet(&flag()), 0, "a flag that is not set");
    for listen in [false, true] {
        let stop = flag();
        let other = stop.clone();
        let t = Instant::now();
        let h = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            other.cancel();
        });
        assert_eq!(sol::stopped(&stop, listen), 1, "set while waiting, listener {listen}");
        let took = t.elapsed();
        assert!(took >= Duration::from_millis(300) && took < Duration::from_secs(10), "woken after {took:?}");
        h.join().unwrap();
    }
    println!("stopped");
}
