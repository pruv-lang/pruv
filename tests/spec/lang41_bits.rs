fn main() {
    for x in 0_u16..128 {
        assert_eq!(sol::base32_shift(x), x << 5);
    }
    for x in [0, 0xff, 0x8123, u16::MAX] {
        for amount in 0..16 {
            assert_eq!(sol::low_byte(x, amount), (x >> amount) & 255);
        }
    }

    macro_rules! check {
        ($ty:ty, $fun:ident) => {
            for x in [<$ty>::MIN, <$ty>::MAX, 0, 1, 0xa5_u8 as $ty] {
                for mask in [0, 0x5a, <$ty>::MAX] {
                    for amount in [0, 1, i64::from(<$ty>::BITS) - 1] {
                        assert_eq!(sol::$fun(x, mask, amount), ((x << amount) | (x >> amount)) ^ (x & mask));
                    }
                }
            }
        };
    }
    check!(u8, bits_u8);
    check!(u16, bits_u16);
    check!(u32, bits_u32);
    check!(usize, bits_usize);
    check!(i8, bits_i8);
    check!(i16, bits_i16);
    check!(i32, bits_i32);
    check!(isize, bits_isize);
}
