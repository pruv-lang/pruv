fn main() {
    use sol::Part::{Count, Empty};
    for n in [0, 1, 1 << 31, u32::MAX] {
        assert!(matches!(sol::make(n, true), Count(m) if m == n));
        assert_eq!(sol::read(Count(n)), n);
        assert!(matches!(sol::wrap(Some(Count(n))), Some(Count(m)) if m == n));
    }
    assert!(matches!(sol::make(1, false), Empty));
    assert_eq!(sol::read(Empty), 0);
    assert!(matches!(sol::wrap(Some(Empty)), Some(Empty)));
    assert!(sol::wrap(None).is_none());
}
