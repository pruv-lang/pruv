fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    assert_eq!(sol::spawn_error("", b"quick"), 1);
    assert_eq!(sol::spawn_error(&child, b"a\0b"), 1);
    assert_eq!(sol::spawn_error("pruv-missing-command", b""), 2);
    assert_eq!(sol::spawn_error(&child, b"quick"), 0);
    // A Windows command line is UTF-16, so an argument must be UTF-8.
    assert_eq!(sol::spawn_error(&child, &[255]), if cfg!(windows) { 1 } else { 0 });
}
