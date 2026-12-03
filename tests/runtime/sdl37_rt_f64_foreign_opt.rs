fn main() {
    assert_eq!(sol::sign(f64::from_bits(0x8000_0000_0000_0000)), -1);
    assert_eq!(sol::sign(2.5), 1);
    assert_eq!(sol::sign(f64::from_bits(0x7ff8_0000_0000_4321)), 0);
    assert_eq!(sol::fin(f64::INFINITY, true), 2);
    assert_eq!(sol::fin(f64::INFINITY, false), 1);
    assert_eq!(sol::fin(f64::NAN, true), 3);
    assert_eq!(sol::low(f64::from_bits(0x4000_0000_0000_0042)), 0x42);
    assert_eq!(sol::low(f64::NAN), -7);
    assert_eq!(sol::pos(-1.5), 2);
    assert_eq!(sol::pos(3.0), 1);
    assert_eq!(sol::pos(f64::NAN), -7);
    println!("foreign option ok");
}
