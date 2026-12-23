fn main() {
    if let Some(mode) = std::env::args().nth(1) {
        match mode.as_str() {
            "long" => { sol::f(0, &Some(sol::Icons { file: "é".repeat(50), at: 0 })); }
            "negative" => { sol::f(0, &Some(sol::Icons { file: String::new(), at: -1 })); }
            "prefix" => { sol::url("blocked", ""); }
            "suffix" => { sol::url("http://abc", "ab"); }
            "longer" => { sol::url("a", "aa"); }
            _ => unreachable!(),
        }
        return;
    }
    for mode in ["long", "negative", "prefix", "suffix", "longer"] {
        let out = std::process::Command::new(std::env::current_exe().unwrap()).arg(mode).output().unwrap();
        assert_eq!(out.status.code(), Some(101), "{mode}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("requires violated"), "{mode}");
    }
    let i = Some(sol::Icons { file: "abc".to_string(), at: 1 });
    assert!(sol::url("http://é", "é"));
    assert!(!sol::url("h", ""));
    assert!(!sol::url("", ""));
    println!("{} {} {} {}", sol::f(4, &i), sol::f(5, &None), sol::g(2, &i, Some(sol::D { y: 1 })), sol::g(3, &None, Some(sol::D { y: 0 })));
}
