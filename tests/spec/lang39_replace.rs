fn main() {
    for (text, pat, to) in [
        ("", "", "_"), ("a🦀é", "", "|"), ("abaababa", "aba", "X"),
        ("aaaaa", "aa", ""), ("東京🦀東京", "東京", "é"), ("abc", "z", "longer"),
        ("a\0b\0", "\0", "🦀"), ("done", "", ""),
    ] {
        assert_eq!(sol::replaced(text, pat, to).as_str(), text.replace(pat, to));
    }
    for text in ["", "a\r\nb\r\n", "\n\r🦀\r\n"] {
        assert_eq!(sol::normalized(text).as_str(), text.replace("\r\n", "\n"));
    }
    for text in ["", "a🦀é🦀", "bbb", "a\0b", "𐀀東東"] {
        for (k, pat) in ['a', '🦀', 'é', '東', '\0', 'x'].into_iter().enumerate() {
            assert_eq!(sol::last_char(text, k), text.rfind(pat));
            assert_eq!(sol::count_char(text, k), text.matches(pat).count());
            assert_eq!(sol::replace_char(text, k, "🗻").as_str(), text.replace(pat, "🗻"));
        }
        for i in (0..=text.len() + 1).chain([usize::MAX]) {
            assert_eq!(sol::boundary_at(text, i), text.is_char_boundary(i));
        }
    }
    assert!(sol::empty_buffer(32).as_str().is_empty());
    for n in [0, 1, 64] { assert_eq!(sol::reserved_length(n), 1); }
    assert_eq!(sol::table_entry(0), "");
    assert_eq!(sol::table_entry(1), "東京");
    assert!(!sol::can_change(0));
    assert!(sol::can_change(1));
    println!("ok");
}
