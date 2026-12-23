fn main() {
    if let Some(case) = std::env::args().nth(1) {
        if case == "shift" { sol::shift_bad(); } else { sol::domain(255); }
        return;
    }
    assert!(sol::domain(1));
    for (case, expected) in [("shift", "shift count outside"), ("domain", "requires undefined")] {
        let output = std::process::Command::new(std::env::current_exe().unwrap()).arg(case).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected), "{:?}", output.stderr);
    }
}
