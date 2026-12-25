fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    #[cfg(unix)]
    {
        assert_eq!(sol::spawn_error("", b"quick"), 1);
        assert_eq!(sol::spawn_error(&child, b"a\0b"), 1);
        assert_eq!(sol::spawn_error("pruv-missing-command", b""), 2);
        assert_eq!(sol::spawn_error(&child, b"quick"), 0);
        assert_eq!(sol::spawn_error(&child, &[255]), 0);
    }
    #[cfg(windows)]
    assert_eq!(sol::spawn_error(&child, b"quick"), 2);
}
