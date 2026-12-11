fn main() {
    for text in ["", "\n", "\r", "\r\n", "\n\n", "🦀\r\n\ré\n", "a\r\r\nb\r", "\na\0b"] {
        assert_eq!(sol::count_lines(text), text.lines().count());
        for (i, line) in text.lines().enumerate() {
            assert!(sol::line_is(text, i as i64, line));
            assert!(!sol::line_is(text, i as i64, "missing"));
        }
        assert!(!sol::line_is(text, text.lines().count() as i64, ""));
    }
}
