fn main() {
    let max = usize::MAX;
    for (a, b) in [(0, 0), (max, max), (max, 0), (max, max - 1)] {
        assert_eq!(sol::relay(a, b), a - b);
    }
    assert_eq!(sol::remaining(&[], 0), 0);
    assert_eq!(sol::remaining(&[1, 2], 2), 0);
    assert_eq!(sol::signed(-42, -42), -42);
    assert_eq!(sol::signed(-1, i64::MAX), -1);
    assert_eq!(sol::fits(max - 1, 0), max);
    for (x, y) in [(max, 0), (max, 1), (max, max), (1, max)] {
        assert_eq!(sol::past_limit(x, y), x);
    }
    assert_eq!(sol::carry(max, 1), max);
    assert_eq!(sol::carry(max, max), max);
    assert_eq!(sol::borrow_right(0, 1), 1);
    assert_eq!(sol::difference(0, 1), 1);
    assert_eq!(sol::wide(i64::MAX, 1), i64::MAX);
    assert_eq!(sol::small(i8::MIN, u32::MAX, i64::MIN), i64::MIN);
    assert!(sol::endpoints(sol::SignedFields { tiny: i8::MIN, big: i64::MIN }));
    assert!(!sol::endpoints(sol::SignedFields { tiny: i8::MAX, big: i64::MAX }));
    println!("accepted");
    sol::offset(0, max);
}
