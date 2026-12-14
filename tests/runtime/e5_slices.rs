fn main() {
    assert_eq!(sol::check(), 43);
    assert_eq!(sol::page(&[]), 0);
    assert_eq!(sol::page(&[7, usize::MAX][1..]), usize::MAX);
    assert_eq!(sol::span(vec![]), 0);
    assert_eq!(sol::span(vec![0, usize::MAX, 3]), 3);
    assert_eq!(sol::count(&[]), 0);
    assert_eq!(sol::count(&[usize::MAX, 7]), 2);
    assert!(sol::metered());
}
