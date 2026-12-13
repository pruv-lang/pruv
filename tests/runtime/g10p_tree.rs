fn main() {
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    let pid = i64::from(std::process::id());
    assert!(!sol::marker(0, ""));
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
        let ticks = stat.rsplit_once(')').unwrap().1.split_whitespace().nth(19).unwrap();
        assert!(sol::marker(pid, ticks));
    }
    #[cfg(not(target_os = "linux"))]
    assert!(sol::marker(pid, ""));
    for group in [false, true] {
        for force in [false, true] {
            assert!(sol::control(&file, group, force));
        }
    }
    assert!(sol::close_exited(&file));
    assert!(sol::close_exited(""));
    assert!(!sol::control("", true, true));
}
