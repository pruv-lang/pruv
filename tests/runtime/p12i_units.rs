fn main() {
    assert_eq!(sol::measure(&[0, 0xD800, 7, 0xFFFF]), (4, 120838));
}
