fn main() {
    assert_eq!(sol::check(), 43);
    assert_eq!(sol::page(&[]), 0);
    assert_eq!(sol::page(&[7, usize::MAX][1..]), usize::MAX);
}
