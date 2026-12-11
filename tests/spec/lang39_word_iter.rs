fn main() {
    for words in [vec![], vec![String::new()], vec!["é".into(), "".into(), "🦀".into()]] {
        for needle in ["", "é", "🦀", "other"] {
            assert_eq!(sol::has_word(&words, needle), words.iter().any(|s| s == needle));
        }
        let last = words.last().map_or(-1, |word| word.len() as i64);
        assert_eq!(sol::last_width(&words), last);
    }
    println!("ok");
}
