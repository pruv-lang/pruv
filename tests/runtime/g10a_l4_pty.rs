fn main() {
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    for pause in [false, true] {
        assert_eq!(sol::held(&file, pause), 5, "exit event while the outputs are held, pause {pause}");
    }
    assert_eq!(sol::counted(&file, "exit", "3", 500), 103, "exited before the watch");
    assert_eq!(sol::counted(&file, "exit", "3", 0), 103, "exits about the watch");
    assert_eq!(sol::counted(&file, "close_out", "", 0), 103, "exits after its stdout ended");
    assert_eq!(sol::removed(&file), 0, "watched child removed");
    assert!(sol::resize_pipes(&file));
    assert_eq!(sol::stream_refused(&file), 1);

    let line: &[u8] = if cfg!(windows) { b"abc\r" } else { b"abc\n" };
    for how in 0..3 {
        assert_eq!(sol::terminal(&file, line, how), 22, "terminal, write {how}");
    }
    assert_eq!(sol::terminal_wait(&file, "terminal", "", line), 22, "terminal waited");
    // more output than a terminal holds, and nothing reads it before the wait
    assert_eq!(sol::terminal_wait(&file, "ascii", "100000", b""), 0, "full terminal waited");
    let n = sol::terminal_output(&file, "100000");
    assert!(if cfg!(windows) { n > 0 } else { n >= 200000 }, "terminal output: {n}");
    assert_eq!(sol::terminal_dropped(&file), 11, "terminal removed and closed");
    assert_eq!(sol::failed_exit(&file, b"x"), 1, "exit event of a failed slot");
    assert!(sol::terminal_polled(&file), "terminal read without a wait");
    // Windows adds console control sequences to the 20 bytes of each child
    // XOFF: only macOS lets the child end with its output stopped
    let xoff: &[u8] = if cfg!(target_os = "macos") { b"\x13" } else { b"" };
    let late = sol::terminal_late(&file, xoff);
    assert!(if cfg!(windows) { late > 0 } else { late == 40 }, "terminal read late: {late}");
    if cfg!(unix) {
        let t = std::time::Instant::now();
        let n = sol::terminal_orphan(&file);
        assert!(n >= 10 && t.elapsed().as_secs() < 8, "terminal end with a grandchild: {n} {:?}", t.elapsed());
    }
    println!("async runtime ok");
}
