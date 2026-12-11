fn main() {
    if let Some(case) = std::env::args().nth(1) {
        match case.as_str() {
            "domain" => { sol::check_domain(-1); }
            "negative" => { sol::narrow(-0.5); }
            "high" => { sol::narrow(256.0); }
            "nan" => { sol::narrow(f64::NAN); }
            _ => unreachable!(),
        }
        return;
    }
    assert!(sol::wide_domain(u64::MAX));
    for case in ["domain", "negative", "high", "nan"] {
        let child = std::process::Command::new(std::env::current_exe().unwrap()).arg(case).output().unwrap();
        assert!(!child.status.success());
        let error = String::from_utf8_lossy(&child.stderr);
        let expected = if case == "domain" { "requires undefined" } else { "cast out of range" };
        assert!(error.contains(expected), "{error}");
    }
}
