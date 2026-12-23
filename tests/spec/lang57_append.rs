fn main() {
    assert_eq!(sol::render(&Vec::new(), &Vec::new()).as_str(), "M\nE.");
    let missing = vec![
        sol::Miss { item: "item".into(), reason: "왜".into() },
        sol::Miss { item: "x".repeat(100001), reason: String::new() },
        sol::Miss { item: "other".into(), reason: String::new() },
        sol::Miss { item: "skip".into(), reason: "x".repeat(100001) },
    ];
    let evidence = vec!["ok".into(), "x".repeat(100001), "🦀".into()];
    assert_eq!(sol::render(&missing, &evidence).as_str(), "M\n1) item — 왜\n3) other\nE\n- ok\n- 🦀.");
    for n in [0, 1, 9, 11, 123, 1000] {
        let expected = 1 + (0..n).map(|i| 3 + i.to_string().len()).sum::<usize>();
        assert_eq!(sol::numbered(n), expected as i64);
    }
    for (s, x, y) in [(" 한🦀", i64::MIN, usize::MAX), (" ", 0, 0), ("", i64::MAX, 7)] {
        let mut out = String::with_capacity(128);
        out.push_str("old");
        assert_eq!(sol::token(&mut out, s, x, y), 1);
        assert_eq!(out, format!("old{}🦀{x}/{y}/0042!", s.strip_prefix(' ').unwrap_or("")));
    }
    let mut lower = String::with_capacity(32);
    sol::lower(&mut lower, "Mixed CASE");
    assert_eq!(lower, "mixed case");
    let mut prefixed = String::with_capacity(32);
    prefixed.push_str("prefix: ");
    sol::lower(&mut prefixed, "Mixed CASE");
    assert_eq!(prefixed, "prefix: mixed case");
    println!("ok");
}
