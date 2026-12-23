fn main() {
    assert_eq!(sol::narrow(), 1);
    assert_eq!(sol::fill(0, &[]), [99; 5]);
    assert_eq!(sol::fill(4, &[0, 1, 8, -1]), [0, 1, 2, 3, 99]);
    assert_eq!(sol::first(), Err(5));
}
