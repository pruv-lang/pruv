fn main() {
    for (b, u, w, d, i) in [(0, 0, 0, 0, 0), (255, 65535, u32::MAX, i32::MIN, usize::MAX),
                            (128, 32768, 1 << 31, i32::MAX, 1 << 63)] {
        let s = sol::Sample { byte: b, unit: u, wide: w, delta: d, index: i };
        assert_eq!(sol::read_sample(Some(s)), Some(s));
        assert_eq!(sol::sample_result(b, u, w, d, i, true), Ok(s));
        assert_eq!(sol::sample_result(b, u, w, d, i, false), Err(-7));
        for a in [None, Some(i)] {
            for b in [None, Some(1)] {
                assert_eq!(sol::choose(a, b), a.or(b));
            }
        }
        assert_eq!(sol::span(i, 1, 2), sol::Span { first: i, middle: 1, last: 2 });
    }
    assert_eq!(sol::read_sample(None), None);
    assert_eq!(sol::frame_size(i64::MIN, i64::MAX), sol::Size { width: i64::MIN, height: i64::MAX });
}
