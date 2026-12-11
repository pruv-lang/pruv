fn check<'a>(pieces: impl Iterator<Item = &'a str>, probe: impl Fn(i64, &str) -> bool) {
    let mut next = 0;
    for (i, piece) in pieces.enumerate() {
        assert!(probe(i as i64, piece));
        assert!(!probe(i as i64, "\0missing"));
        next = i as i64 + 1;
    }
    assert!(!probe(next, ""));
}

fn main() {
    for text in ["", "/a\\/b/", "🦀é🦀", "aaaaa", "\n\nq\n"] {
        let delimiters = ['🦀', '/'];
        let first = text.split(&delimiters).find(|p| !p.is_empty());
        for expected in ["", "é", "a", "aaaaa", "\n\nq\n", "missing"] {
            assert_eq!(sol::first_nonempty_is(text, expected), first == Some(expected));
        }
        for sep in ["", "🦀", "aa", "not-present"] {
            check(text.split(sep), |i, p| sol::piece_text(text, sep, i, p));
        }
        check(text.split(&['🦀', 'é'][..]), |i, p| sol::piece_unicode(text, i, p));
        check(text.split(&[] as &[char]), |i, p| sol::piece_empty_set(text, i, p));
        check(text.split('🦀'), |i, p| sol::piece_crab(text, i, p));
        check(text.split('\n'), |i, p| sol::piece_lf(text, i, p));
        check(text.split(['/', '\\']), |i, p| sol::piece_path(text, i, p));
    }
    println!("ok");
}
