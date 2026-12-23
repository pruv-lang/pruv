fn main() {
    for text in ["", "aaa", "\0🦀é\0", "🦀🦀"] {
        for pat in ["", "a", "aa", "aaaa", "\0", "🦀", "é\0", "🦀é"] {
            assert_eq!(sol::contains_text(text, pat), text.contains(pat));
        }
        assert_eq!(sol::contains_crab(text), text.contains('🦀'));
    }
    assert!(sol::contains_text("xbababababab", "ababababab"));
    let mut text = "a".repeat(65_536);
    let pattern = format!("{}b", "a".repeat(32_767));
    assert!(!sol::contains_text(&text, &pattern));
    text.push('b');
    assert!(sol::contains_text(&text, &pattern));
    println!("ok");
}
