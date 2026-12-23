fn main() {
    assert!(sol::static_match());
    let cases = ["", "a", "ab", "abc", "ac", "é", "è", "e\u{301}", "🦀", "|;~,&{}", "a\0"];
    for a in cases {
        assert_eq!(sol::classify(a), match a { "" => 0, "a" => 1, "ab" => 2, "é" => 3, _ => 4 });
        assert_eq!(sol::special(a), a == "|;~,&{}");
        if !a.is_empty() { assert_eq!(sol::guarded(a), a.as_bytes()[0] as i64); }
        for b in cases {
            assert_eq!(sol::equal(a, b), a == b);
            assert_eq!(sol::different(a, b), a != b);
            assert_eq!(sol::mixed(a, b), a == b);
        }
    }
}
