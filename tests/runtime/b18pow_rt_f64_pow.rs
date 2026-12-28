fn main() {
    use std::hint::black_box as hide;
    for n in 0..2000 {
        assert!(sol::same(hide(10), hide(n)), "base 10, n {n}");
        assert!(sol::exponents(hide(2), hide(n)), "exponents, n {n}");
    }
    for n in -2000..2000 {
        assert!(sol::base8(hide(8), hide(n)), "base 8, n {n}");
    }
    assert!(sol::constants(hide(3)), "constants");
    assert!(sol::nans(hide(0x7FF0_0000_0000_0001), hide(0x7FF8_0000_0000_0000)), "nans");
    println!("f64 pow ok");
}
