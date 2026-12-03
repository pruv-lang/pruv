fn main() {
    for bits in [1.5f64.to_bits(), (-0.0f64).to_bits(), 0x7ff8_0000_0000_4321] {
        let x = f64::from_bits(bits);
        assert_eq!(sol::sample(x, true).to_bits(), bits);
        assert_eq!(sol::check_value(x, true).to_bits(), bits);
    }
    assert_eq!(sol::sample(0.0, false), 12.5);
    assert_eq!(sol::check_value(0.0, false), 12.5);
    println!("ok");
}
