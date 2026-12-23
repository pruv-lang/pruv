fn main() {
    for s in [" ", "X", "é"] {
        assert_eq!(sol::first(s), s.as_bytes()[0] == b' ');
    }
    let b = [0u8, 128, 254];
    for (i, x) in b.iter().enumerate() {
        assert_eq!(sol::advance(&b, i as i64), x + 1);
    }
}
