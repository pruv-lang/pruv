fn main() {
    for token in [&[][..], &[65], &[65, 65], &[61, 61], &[65, 61, 0xffff, 61]] {
        let position = token.iter().position(|&n| n == 61);
        assert_eq!(sol::find_equal(token), position.map_or(-1, |n| n as i64));
        assert_eq!(sol::only_a(token), token.iter().all(|&n| n == 65));
    }
    for words in [vec![], vec![String::new(), "東京".into(), "🦀".into()]] {
        for needle in ["", "🦀", "missing"] {
            assert_eq!(sol::has_word(&words, needle), words.iter().any(|s| s == needle));
        }
    }
    for bits in [&[][..], &[false], &[true], &[true, true, false], &[false, true]] {
        assert_eq!(sol::every_bit(bits), bits.iter().all(|&x| x));
        assert_eq!(sol::some_bit(bits), bits.iter().any(|&x| x));
    }
    println!("ok");
}
