fn main() {
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    for group in [false, true] {
        for force in [false, true] {
            assert!(sol::control(&file, group, force));
        }
    }
    assert!(sol::close_exited(&file));
    assert!(sol::close_exited(""));
    assert!(!sol::control("", true, true));
}
