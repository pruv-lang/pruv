fn main() {
    assert_eq!(sol::negative_half(), -1);
    assert_eq!(sol::ref_count(), 0);
    assert_eq!(sol::ref_sum(&[100, 12]), 112);
    assert_eq!(sol::compact_sum(), 200);
    assert_eq!(sol::infinite_fill(1), f64::INFINITY);
    sol::unreachable_store(&mut [], 0);
    for xs in [&[][..], &[0], &[2, 3, 5], &[9007199254740991]] {
        assert_eq!(sol::stray_bytes(xs), xs.iter().sum());
    }
    assert_eq!(sol::slice_count(&[false, true]), 2);
    for n in [0, 1, 1023, 1024, 1025, u64::MAX] {
        for d in [1, 2, 1024, u64::MAX] { assert_eq!(sol::ceil(n, d), n.div_ceil(d)); }
    }
    for a in [i64::MIN, -7, 0, 7, i64::MAX] {
        for b in [i64::MIN, -2, -1, 1, 2, i64::MAX] {
            if let Some(q) = a.checked_div(b) {
                assert_eq!(sol::quotient(a, b), q);
                assert_eq!(sol::remainder(a, b), a % b);
            }
        }
    }
    for s in ["", "a", "aé🦀", "🦀東京", "aaa"] {
        assert_eq!(sol::units(s), s.encode_utf16().count());
        for p in ["", "a", "é", "🦀", "東京", "aaa", "longer"] {
            assert_eq!(sol::prefix(s, p), s.starts_with(p));
            assert_eq!(sol::suffix(s, p), s.ends_with(p));
        }
    }
    let mut bytes = [1, 2, 3, 4];
    sol::blit(&mut bytes, &[8, 7, 6], 1, 1);
    assert_eq!(bytes, [1, 7, 6, 4]);
    assert_eq!(sol::bitmap(3), [0, 0, 255]);
    for x in [-99.5_f64, -1.5, -0.5, -0.0, 0.4, 0.5, 99.5] {
        assert_eq!(sol::rounded(x), x.round() as i64);
    }
}
