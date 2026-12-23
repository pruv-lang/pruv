fn main() {
    assert!(sol::first(sol::Kind::A));
    assert!(!sol::first(sol::Kind::B));
    assert_eq!(sol::words("🌍"), ["🌍"]);
    assert!(sol::valid("ñ"));
    assert!(sol::require_kind(&Some("".into()), sol::Kind::B));
    assert!(sol::require_kind(&Some("x".into()), sol::Kind::A));
    assert!(sol::example("\""));
    let rows = vec![sol::Row { name: "ok".into() }];
    let text = sol::Msg::Text("value".into());
    assert!(sol::checked(sol::Kind::B, &None, &sol::Msg::Empty, &rows));
    assert!(sol::checked(sol::Kind::A, &Some("s".into()), &text, &rows));
    assert_eq!(sol::shifted(), 134);
    let entries = vec![sol::Entry { keep: false }, sol::Entry { keep: true }];
    assert!(sol::inspect(&entries, &vec![1], &vec![2, 3, 3]));
    sol::require_kind(&Some("".into()), sol::Kind::A);
}
