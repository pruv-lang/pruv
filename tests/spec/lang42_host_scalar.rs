fn main() {
    assert!(sol::mixed(-3));
    for (a, b) in [(i64::MIN, i64::MAX), (0, 0), (19, -7)] {
        let (mut left, mut right) = (a, b);
        std::mem::swap(&mut left, &mut right);
        assert_eq!(sol::swap_scalar(a, b), (left, right));
    }
}
