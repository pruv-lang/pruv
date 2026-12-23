fn main() {
    use std::hint::black_box as bb;
    let big: usize = bb(1usize << 32);
    assert_eq!((sol::min_big(bb(7)), sol::min_big(big - 1), sol::min_big(big + 1)), (7, big - 1, big));
    assert!(sol::max_cmp(bb(big - 1)) && !sol::max_cmp(bb(5)));
    assert_eq!((sol::min_sum(bb(0)), sol::min_sum(bb(3))), (0, 1));
    assert_eq!((sol::ceil_big(bb(0)), sol::ceil_big(bb(5)), sol::ceil_big(big), sol::ceil_big(big + 1)), (0, 1, 1, 2));
    assert!(sol::product(big - 1) && !sol::product(big) && sol::product_sum(bb(0)));
    assert!(sol::shifted(big) && !sol::shifted(bb(1usize << 40)));
    assert!(sol::nested_cast() && sol::cast_sum(bb(0)) && !sol::cast_sum(bb(1)));
    assert_eq!(sol::field_below(sol::R { x: bb(i32::MAX as isize) }), i32::MAX as isize);
    assert_eq!(sol::field_above(sol::R { x: bb(i32::MIN as isize) }), i32::MIN as isize);
    assert_eq!(sol::bits(bb(0)), 0);
    assert_eq!((sol::tuple(big, true), sol::tuple(big + 1, true), sol::tuple(big, false), sol::tuple(big - 1, true)), (1, 3, 2, 2));
    assert_eq!((sol::tuple_value(big, true), sol::tuple_value(big - 1, true)), (1, 2));
    assert_eq!((sol::tuple_option(Some(big), true), sol::tuple_option(Some(big - 1), true), sol::tuple_option(None, true)), (1, 2, 2));
    assert_eq!((sol::tuple_signed(i32::MIN as isize - 1, true), sol::tuple_signed(i32::MIN as isize, true)), (1, 2));
    assert_eq!((sol::tuple_local(big, true), sol::tuple_local(big - 1, true)), (1, 2));
    assert_eq!((sol::top(big), sol::top(big + 1), sol::top(big + 4), sol::top(big + 5), sol::top(big - 1)), (1, 3, 3, 2, 2));
    assert_eq!((sol::top_value(i32::MIN as isize - 1), sol::top_value(i32::MIN as isize)), (1, 2));
    assert_eq!((sol::tz_zero(), sol::tz(bb(0)), sol::tz(big), sol::tz_signed(bb(0)), sol::tz_signed(bb(-8))), (64, 64, 32, 64, 3));
    assert_eq!((sol::tz_big(bb(0)), sol::tz_big(bb(1))), (32, 0));
    assert_eq!((sol::tz_shift(), sol::tz_ishift(), sol::cast_chain(bb(1u64 << 32)), sol::cast_store(bb(1u64 << 32))), (63, 63, 1 << 32, 1 << 32));
    assert!(sol::product_div(big - 1) && !sol::product_div(big) && sol::product_rem(big - 1) && !sol::product_rem(big));
    assert!(sol::nested_pos() && sol::cap_cast() && sol::ufield(sol::U { x: bb(big - 1) }) == big - 1);
    assert_eq!(sol::ufield_above(sol::U { x: bb(big + 1) }), big + 1);
    assert_eq!((sol::tz_rshift(), sol::rshift_lit(bb(big)), sol::rshift_by(bb(big), bb(32)), sol::const_half()), (64, 0, 1, 1073741824));
    assert!(sol::fixed_chain(bb(2147483648)) == 2147483648 && sol::min_product(bb(big - 1)) && !sol::min_product(bb(big)));
    for (n, at, b, lo, hi, want) in [
        (10i64, 3i64, 0i64, 4i64, 4i64, 4i64), (10, 3, 7, 3, 10, 3), (10, 9, 7, 0, 10, 9), (10, 3, 0, 4, 10, 10),
        (10, 9, 7, 0, 9, 9), (10, 5, 255, 0, 10, 5), (10, 5, 255, 6, 10, 10), (1, 0, 255, 0, 1, 0),
    ] {
        assert_eq!(sol::find(bb(n), at, b, lo, hi), want, "{n} {at} {b} {lo} {hi}");
    }
    println!("wasm32 sizes ok");
}
