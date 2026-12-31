fn wide(f: fn(&[u8], i64, bool) -> Option<i64>, a: &[u8], at: i64) -> Option<u64> {
    let (high, low) = (f(a, at, true), f(a, at, false));
    assert_eq!(high.is_some(), low.is_some());
    high.map(|h| (h as u64) << 32 | low.unwrap() as u64)
}

fn main() {
    const MIN: i64 = i64::MIN;
    const MAX: i64 = i64::MAX;
    assert_eq!(sol::end(0, 0, 0), Some(0));
    assert_eq!(sol::end(3, 5, 8), Some(8));
    assert_eq!(sol::end(3, 6, 8), None);
    assert_eq!(sol::end(9, 0, 8), None);
    assert_eq!(sol::end(-1, 0, 8), None);
    assert_eq!(sol::end(0, -1, 8), None);
    assert_eq!(sol::end(0, MAX, MAX), Some(MAX));
    assert_eq!(sol::end(1, MAX, MAX), None);
    assert_eq!(sol::end(MAX, 1, MAX), None);
    assert_eq!(sol::end(MIN, MIN, MIN), None);
    assert_eq!(sol::end(0, 0, MIN), None);

    // High bytes everywhere so that a signed or wrongly ordered composition differs.
    let a: Vec<u8> = vec![0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89];
    assert_eq!(sol::u16le(&a, 0), Some(0x8281));
    assert_eq!(sol::u16le(&a, 7), Some(0x8988));
    assert_eq!(sol::u16be(&a, 0), Some(0x8182));
    assert_eq!(sol::u16be(&a, 7), Some(0x8889));
    assert_eq!(sol::u32le(&a, 0), Some(0x8483_8281));
    assert_eq!(sol::u32le(&a, 5), Some(0x8988_8786));
    assert_eq!(sol::u32be(&a, 0), Some(0x8182_8384));
    assert_eq!(sol::u32be(&a, 5), Some(0x8687_8889));
    assert_eq!(wide(sol::u64le, &a, 0), Some(0x8887_8685_8483_8281));
    assert_eq!(wide(sol::u64le, &a, 1), Some(0x8988_8786_8584_8382));
    assert_eq!(wide(sol::u64be, &a, 0), Some(0x8182_8384_8586_8788));
    assert_eq!(wide(sol::u64be, &a, 1), Some(0x8283_8485_8687_8889));
    assert_eq!(wide(sol::u64le, &[0xff; 8], 0), Some(u64::MAX));
    assert_eq!(wide(sol::u64be, &[0xff; 8], 0), Some(u64::MAX));
    for at in [MIN, -1, 8, 9, MAX] {
        assert_eq!(sol::u16le(&a, at), None);
        assert_eq!(sol::u16be(&a, at), None);
    }
    for at in [MIN, -1, 6, 9, MAX] {
        assert_eq!(sol::u32le(&a, at), None);
        assert_eq!(sol::u32be(&a, at), None);
    }
    for at in [MIN, -1, 2, 9, MAX] {
        assert_eq!(wide(sol::u64le, &a, at), None);
        assert_eq!(wide(sol::u64be, &a, at), None);
    }
    assert_eq!(sol::u16le(&[1], 0), None);
    assert_eq!(sol::u32be(&[], 0), None);
    assert_eq!(wide(sol::u64le, &[0; 7], 0), None);

    let mut dst: Vec<u8> = vec![1, 2, 3, 4, 5];
    sol::cpy(&mut dst, 1, &[9, 8, 7], 2);
    assert_eq!(dst, vec![1, 9, 8, 4, 5]);
    sol::cpy(&mut dst, 3, &[6, 5], 2);
    assert_eq!(dst, vec![1, 9, 8, 6, 5]);
    sol::cpy(&mut dst, 5, &[], 0);
    sol::cpy(&mut dst, 0, &[0], 0);
    assert_eq!(dst, vec![1, 9, 8, 6, 5]);
    let mut empty: Vec<u8> = vec![];
    sol::cpy(&mut empty, 0, &[], 0);
    assert!(empty.is_empty());

    assert_eq!(sol::times(3, -4), Some(-12));
    assert_eq!(sol::times(MIN, 1), Some(MIN));
    assert_eq!(sol::times(MAX, -1), Some(-MAX));
    assert_eq!(sol::times(MIN, 0), Some(0));
    assert_eq!(sol::times(MIN, -1), None);
    assert_eq!(sol::times(-1, MIN), None);
    assert_eq!(sol::times(MAX, 2), None);
    assert_eq!(sol::times(1 << 31, 1 << 31), Some(1 << 62));
    assert_eq!(sol::times(1 << 32, 1 << 31), None);
    assert_eq!(sol::times(-(1 << 32), 1 << 31), Some(MIN));

    assert_eq!(sol::s64(0, &[]), Some(0));
    assert_eq!(sol::s64(MIN, &[]), Some(MIN));
    assert_eq!(sol::s64(MAX, &[]), Some(MAX));
    assert_eq!(sol::s64(MAX - 3, &[1, 2]), Some(MAX));
    assert_eq!(sol::s64(MAX, &[1]), None);
    assert_eq!(sol::s64(MIN, &[-1]), None);
    assert_eq!(sol::s64(MIN, &[MAX, 1]), Some(0));
    // The final total fits, but an intermediate sum does not.
    assert_eq!(sol::s64(MAX, &[1, -1]), None);
    assert_eq!(sol::s64(0, &[MIN, -1, 1]), None);
    assert_eq!(sol::s64(0, &[1, 2, 3, 4, 5, 6, 7, 8, 9]), Some(45));
    assert_eq!(sol::s64(MAX - 5, &[1, 1, 1, 1, 1, 1]), None);

    assert_eq!(sol::s8(0, &[]), Some(0));
    assert_eq!(sol::s8(MIN, &[255]), Some(MIN + 255));
    assert_eq!(sol::s8(MAX - 255, &[255]), Some(MAX));
    assert_eq!(sol::s8(MAX - 255, &[255, 0]), Some(MAX));
    assert_eq!(sol::s8(MAX - 255, &[255, 1]), None);
    assert_eq!(sol::s8(MAX, &[0, 0, 0, 0, 0]), Some(MAX));
    assert_eq!(sol::s8(-10, &[200; 1000]), Some(199_990));
}
