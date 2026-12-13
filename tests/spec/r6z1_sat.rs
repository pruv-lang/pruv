fn main() {
    for x in [
        f64::NAN, f64::NEG_INFINITY, f64::INFINITY, -0.0, 0.0, -0.5, 0.5,
        f64::from_bits(1), -f64::from_bits(1), -1.0, 255.0, 255.75, 256.0,
        -17.75, 17.75, -129.0, 128.0, -32769.0, 32768.0, 65536.0,
        i32::MIN as f64 - 1.0, i32::MAX as f64 + 1.0, u32::MAX as f64 + 1.0,
        -9223372036854777856.0, -9223372036854775808.0, 9223372036854774784.0,
        9223372036854775808.0, 18446744073709549568.0, 18446744073709551616.0,
    ] {
        let x = std::hint::black_box(x);
        assert!(sol::check_casts(x, x as i32, x as u64));
        assert_eq!(sol::byte(x), x as u8, "x={x:?}");
        assert_eq!(sol::sat_i32(x), x as i32, "x={x:?}");
        assert_eq!(sol::sat_u64(x), x as u64, "x={x:?}");
        assert_eq!(sol::sat_i64(x), x as i64, "x={x:?}");
        assert_eq!(sol::sat_i8(x), x as i8, "x={x:?}");
        assert_eq!(sol::sat_u16(x), x as u16, "x={x:?}");
        assert_eq!(sol::sat_i16(x), x as i16, "x={x:?}");
        assert_eq!(sol::sat_u32(x), x as u32, "x={x:?}");
        assert_eq!(sol::sat_usize(x), x as usize, "x={x:?}");
        assert_eq!(sol::sat_isize(x), x as isize, "x={x:?}");
    }
    println!("ok");
}
