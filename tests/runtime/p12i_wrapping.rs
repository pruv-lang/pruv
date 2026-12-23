fn main() {
    for a in [u8::MIN, u8::MAX] {
        for b in [1, 2, u8::MAX] {
            assert_eq!(sol::add_u8(a, b), a.wrapping_add(b));
            assert_eq!(sol::sub_u8(a, b), a.wrapping_sub(b));
            assert_eq!(sol::mul_u8(a, b), a.wrapping_mul(b));
        }
    }
    for a in [i16::MIN, i16::MAX] {
        for b in [1, 2, i16::MAX] {
            assert_eq!(sol::add_i16(a, b), a.wrapping_add(b));
            assert_eq!(sol::sub_i16(a, b), a.wrapping_sub(b));
            assert_eq!(sol::mul_i16(a, b), a.wrapping_mul(b));
        }
    }
    for a in [u32::MIN, u32::MAX] {
        for b in [1, 2, u32::MAX] {
            assert_eq!(sol::add_u32(a, b), a.wrapping_add(b));
            assert_eq!(sol::sub_u32(a, b), a.wrapping_sub(b));
            assert_eq!(sol::mul_u32(a, b), a.wrapping_mul(b));
        }
    }
    for a in [i64::MIN, i64::MAX] {
        for b in [1, 2, i64::MAX] {
            assert_eq!(sol::add_i64(a, b), a.wrapping_add(b));
            assert_eq!(sol::sub_i64(a, b), a.wrapping_sub(b));
            assert_eq!(sol::mul_i64(a, b), a.wrapping_mul(b));
        }
    }
}
