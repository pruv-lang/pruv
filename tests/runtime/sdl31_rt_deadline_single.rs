fn main() {
    // early return: the 20 ms timer fires long before the 5 s deadline
    let t = std::time::Instant::now();
    assert_eq!(sol::wait_once(std::hint::black_box(5000), true), 1);
    assert!(t.elapsed() < std::time::Duration::from_millis(4000));
    // no event: the single call waits until the reading reaches d
    let t = std::time::Instant::now();
    assert_eq!(sol::wait_once(std::hint::black_box(60), false), 2);
    assert!(t.elapsed() >= std::time::Duration::from_millis(60));
    assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst), 0);
    println!("deadline single ok");
}
