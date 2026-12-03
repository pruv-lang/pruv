fn main() {
    for (ms, timer, want) in [(60, false, 0), (120, true, 1)] {
        let t = std::time::Instant::now();
        assert_eq!(sol::wait_deadline(std::hint::black_box(ms), timer), want);
        // ev_now_ms is a whole-millisecond reading, so the loop may end up to 1 ms before `ms` of real time
        assert!(t.elapsed() >= std::time::Duration::from_millis(ms as u64 - 1));
    }
    assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst), 0);
    println!("deadline loop ok");
}
