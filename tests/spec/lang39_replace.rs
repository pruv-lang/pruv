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
    println!("ok");
}
