fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    assert_eq!(sol::spawn_error("", b"quick"), 1);
    assert_eq!(sol::spawn_error(&child, b"a\0b"), 1);
    assert_eq!(sol::spawn_error(&child, b"quick"), 0);
    start_errors(&child);
    // A Windows command line is UTF-16, so an argument must be UTF-8.
    assert_eq!(sol::spawn_error(&child, &[255]), if cfg!(windows) { 1 } else { 0 });
}

// R-6l-13: 3 is a program that is not there, 2 every other failed start.
fn start_errors(child: &str) {
    let dir = std::env::current_dir().unwrap().join("start-errors");
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let at = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let (here, empty) = (dir.to_str().unwrap(), empty.to_str().unwrap());
    // A file that is no program, under a name each system would look up.
    let noexec = if cfg!(windows) { "pruv-noexec.exe" } else { "pruv-noexec" };
    std::fs::write(at(noexec), "not a program\n").unwrap();
    let gone = at("gone");

    // No such program: a bare name, through the parent's PATH and through the
    // child's own, and a path.
    assert_eq!(sol::spawn_at("pruv-missing-command", "", ""), 3);
    assert_eq!(sol::spawn_at("pruv-missing-command", "", empty), 3);
    assert_eq!(sol::spawn_at("pruv-missing-command", here, ""), 3);
    assert_eq!(sol::spawn_at(&at("missing"), "", ""), 3);
    assert_eq!(sol::spawn_at(&at("gone/missing"), "", ""), 3);
    assert_eq!(sol::spawn_at(&format!("{}/missing", at(noexec)), "", ""), 3);
    // A missing working folder, or a file given as one, whatever the program.
    assert_eq!(sol::spawn_at(child, &gone, ""), 2);
    assert_eq!(sol::spawn_at(child, &at(noexec), ""), 2);
    assert_eq!(sol::spawn_at("pruv-missing-command", &gone, ""), 2);
    // There, but it cannot run.
    assert_eq!(sol::spawn_at(&at(noexec), "", ""), 2);
    assert_eq!(sol::spawn_at(here, "", ""), 2);
    // The same file as a bare name, found through the child's PATH.
    assert_eq!(sol::spawn_at("pruv-noexec", "", here), 2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |name: &str, mode| {
            std::fs::set_permissions(at(name), std::fs::Permissions::from_mode(mode)).unwrap()
        };
        // Relative to the working folder, by path and by an empty PATH entry.
        assert_eq!(sol::spawn_at("./pruv-noexec", here, ""), 2);
        assert_eq!(sol::spawn_at("./pruv-missing-command", here, ""), 3);
        assert_eq!(sol::spawn_at("pruv-noexec", here, ":"), 2);
        // The file is there; its interpreter is not.
        std::fs::write(at("pruv-shebang"), "#!/pruv/missing/interpreter\n").unwrap();
        mode("pruv-shebang", 0o755);
        assert_eq!(sol::spawn_at(&at("pruv-shebang"), "", ""), 2);
        assert_eq!(sol::spawn_at("pruv-shebang", "", here), 2);
        // A folder that cannot be looked into may hold the program. Root can.
        std::fs::create_dir_all(at("closed")).unwrap();
        mode("closed", 0o000);
        if std::fs::metadata(at("closed/x")).unwrap_err().kind() == std::io::ErrorKind::PermissionDenied {
            assert_eq!(sol::spawn_at(&at("closed/x"), "", ""), 2);
            assert_eq!(sol::spawn_at("pruv-missing-command", "", &at("closed")), 2);
        }
        mode("closed", 0o755);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
