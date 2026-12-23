fn main() {
    let mut child = std::process::Command::new(std::env::var("PRUV_PROC_CHILD").unwrap())
        .args(["nap", "5000"]).spawn().unwrap();
    let pid = i64::from(child.id());
    assert_eq!(sol::raw(pid, false, 0), 0);
    assert_eq!(sol::raw(pid, false, 125), 3);
    assert_eq!(sol::raw(0, true, 0), 3);
    assert_eq!(sol::raw(-1, false, 0), 3);
    assert_eq!(sol::raw(i64::MAX, false, 0), 3);
    let present = sol::alive(pid);
    let sent = sol::stop(pid);
    if !sent { let _ = child.kill(); }
    child.wait().unwrap();
    assert!(present && sent && !sol::alive(pid));
    #[cfg(unix)]
    {
        assert_eq!(sol::raw(pid, false, 0), 1);
        // A rejected group must not reuse the previous ESRCH.
        assert_eq!(sol::raw(1, true, 0), 3);
        assert_eq!(sol::raw(i64::from(std::process::id()), false, 0), 0);
        assert_eq!(sol::raw(pid, false, 0), 1);
    }
    #[cfg(target_os = "macos")]
    {
        // Darwin reports EPERM for a group containing only an unreaped zombie.
        use std::os::unix::process::CommandExt;
        let mut zombie = std::process::Command::new("/usr/bin/true").process_group(0).spawn().unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let result = loop {
            let code = sol::raw(zombie.id().into(), true, 0);
            if code == 2 || std::time::Instant::now() >= until { break code; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let group = i64::from(zombie.id());
        let denied = sol::raw(group, true, 0);
        zombie.wait().unwrap();
        assert_eq!(result, 2);
        // The same group changes from EPERM to ESRCH on reap.
        assert_eq!(denied, 2);
        assert_eq!(sol::raw(group, true, 0), 1);
    }
}
