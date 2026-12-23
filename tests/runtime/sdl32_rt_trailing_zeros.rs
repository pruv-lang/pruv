fn main() {
    use std::hint::black_box;

    macro_rules! check_width {
        ($ty:ty, $count:ident) => {
            assert_eq!(sol::$count(black_box(0)), i64::from(<$ty>::BITS));
            for bit in 0..<$ty>::BITS {
                let value = (1 as $ty) << bit;
                assert_eq!(
                    sol::$count(black_box(value)),
                    i64::from(bit),
                    "{} bit {bit}",
                    stringify!($ty)
                );
            }
            assert_eq!(sol::$count(black_box(3)), 0);
        };
    }

    check_width!(u8, count_u8);
    check_width!(u16, count_u16);
    check_width!(u32, count_u32);
    check_width!(u64, count_u64);
    check_width!(usize, count_usize);
    check_width!(i8, count_i8);
    check_width!(i16, count_i16);
    check_width!(i32, count_i32);
    check_width!(i64, count_i64);
    check_width!(isize, count_isize);
    assert_eq!(sol::count_literal_zero(), 64);
    println!("trailing zeros ok");
}
